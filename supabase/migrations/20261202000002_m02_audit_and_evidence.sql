-- =============================================================================
-- VIETQORA v3.0-RS — M02: Audit Hash Chain & Evidence Vault (2 bảng)
-- =============================================================================
-- Bảng:
--   6. audit_logs      (BIGSERIAL, SHA-256 Hash Chain, bất biến 3 lớp)
--   7. evidence_files  (khóa prefix {tenant_id}/, chống Path Traversal, khóa cứng)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 6) audit_logs (MOD-018 — Append-Only + SHA-256 Hash Chain)
-- -----------------------------------------------------------------------------
create table public.audit_logs (
  id             bigserial   primary key,
  tenant_id      uuid        not null references public.tenants (id) on delete restrict,
  actor_id       uuid        not null references public.users (id) on delete restrict,
  actor_is_super boolean     not null default false,
  module_code    varchar(24) not null,
  action         varchar(64) not null,
  is_high_risk   boolean     not null default false,
  before_json    jsonb,
  after_json     jsonb,
  reason         text,
  ip_addr        inet,
  prev_hash      char(64)    not null,
  current_hash   char(64)    not null,
  created_at     timestamptz not null default now(),
  constraint audit_logs_prev_hash_hex_check
    check (prev_hash ~ '^[0-9a-f]{64}$'),
  constraint audit_logs_current_hash_hex_check
    check (current_hash ~ '^[0-9a-f]{64}$')
);

create index idx_audit_logs_tenant_id_desc
  on public.audit_logs (tenant_id, id desc);
create index idx_audit_logs_tenant_module_created
  on public.audit_logs (tenant_id, module_code, created_at desc);

-- Bất biến 3 lớp: RULE chặn tuyệt đối UPDATE/DELETE (kể cả superuser) + REVOKE + không có policy sửa/xóa
create rule audit_logs_no_update as
  on update to public.audit_logs do instead nothing;
create rule audit_logs_no_delete as
  on delete to public.audit_logs do instead nothing;

revoke all on public.audit_logs from anon, authenticated, public;
revoke update, delete on public.audit_logs from vietqora_api, anon, authenticated, public;
grant select, insert on public.audit_logs to vietqora_api;
grant usage, select on sequence public.audit_logs_id_seq to vietqora_api;
revoke all on sequence public.audit_logs_id_seq from anon, authenticated, public;

alter table public.audit_logs enable row level security;
alter table public.audit_logs force row level security;

create policy audit_logs_tenant_select on public.audit_logs
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id());

create policy audit_logs_tenant_insert on public.audit_logs
  for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id()
    and (app.tenant_is_active() or app.is_super())
    and not app.is_viewer()
  );

-- -----------------------------------------------------------------------------
-- 7) evidence_files (Kho bằng chứng S3 — quy trình 2 bước presign -> commit)
-- -----------------------------------------------------------------------------
create table public.evidence_files (
  id              uuid         primary key default gen_random_uuid(),
  tenant_id       uuid         not null references public.tenants (id) on delete restrict,
  owner_module    varchar(24)  not null,
  owner_id        uuid         not null,
  slot_code       varchar(64),
  file_name       text         not null,
  mime_type       varchar(128) not null,
  file_size_bytes bigint       not null,
  s3_key          text         not null unique,
  sha256          char(64)     not null,
  status          varchar(24)  not null default 'PENDING_UPLOAD',
  uploaded_by     uuid         not null references public.users (id) on delete restrict,
  is_locked       boolean      not null default false,
  uploaded_at     timestamptz  not null default now(),
  updated_at      timestamptz  not null default now(),
  constraint evidence_files_tenant_id_id_key unique (tenant_id, id),
  constraint evidence_files_size_check
    check (file_size_bytes >= 0),
  constraint evidence_files_status_check
    check (status in ('PENDING_UPLOAD', 'COMMITTED')),
  constraint evidence_files_sha256_hex_check
    check (sha256 ~ '^[0-9a-f]{64}$'),
  -- Khóa prefix cô lập {tenant_id}/ và chống Path Traversal (.., \, ký tự điều khiển, //)
  constraint evidence_files_s3_key_prefix_check
    check (
      s3_key like (tenant_id::text || '/%')
      and length(s3_key) > length(tenant_id::text) + 1
      and position('..' in s3_key) = 0
      and position('\' in s3_key) = 0
      and position('//' in s3_key) = 0
      and s3_key !~ '[[:cntrl:]]'
    )
);

create index idx_evidence_files_owner
  on public.evidence_files (tenant_id, owner_module, owner_id);

select app.enable_tenant_rls('public.evidence_files'::regclass);

-- Khóa bất biến tệp khi is_locked = true (hồ sơ cha đã chốt LOCKED)
-- và ngăn thay đổi thuộc tính toàn vẹn sau khi đã COMMITTED
create or replace function app.evidence_files_guard_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.is_locked then
    raise exception 'Tep bang chung da khoa bat bien (is_locked = true), khong the %', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'UPDATE' and old.status = 'COMMITTED' then
    if new.status is distinct from old.status
       or new.s3_key is distinct from old.s3_key
       or new.sha256 is distinct from old.sha256
       or new.file_size_bytes is distinct from old.file_size_bytes
       or new.mime_type is distinct from old.mime_type then
      raise exception 'Tep bang chung da COMMITTED, khong the sua doi thong so toan ven'
        using errcode = '42501';
    end if;
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger evidence_files_guard_locked
  before update or delete on public.evidence_files
  for each row execute function app.evidence_files_guard_locked();
