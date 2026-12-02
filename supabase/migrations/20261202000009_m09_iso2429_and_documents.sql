-- =============================================================================
-- VIETQORA v3.0-RS — M09: Tủ Hồ sơ 2429-BYT & Quản lý SOP (4 bảng)
-- =============================================================================
-- Bảng (MOD-004 & /documents):
--   34. iso2429_cabinets            (khóa cứng LOCKED theo năm tài chính)
--   35. iso2429_evaluations         (12 ngăn chương; khóa theo tủ cha)
--   36. sop_documents               (Obsolete Lock; VIEWER chỉ thấy ACTIVE)
--   37. document_acknowledgements   (cho phép VIEWER tự INSERT cho chính mình)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 34) iso2429_cabinets (Tủ hồ sơ 2429-BYT theo năm tài chính)
-- -----------------------------------------------------------------------------
create table public.iso2429_cabinets (
  id                uuid          primary key default gen_random_uuid(),
  tenant_id         uuid          not null references public.tenants (id) on delete restrict,
  fiscal_year       int           not null,
  lab_info_json     jsonb         not null default '{}'::jsonb,
  total_score       numeric(6,2),
  applied_max_score numeric(6,2),
  achieved_level    smallint,
  status            varchar(16)   not null default 'OPEN',
  integrity_hash    char(64),
  locked_by         uuid          references public.users (id) on delete restrict,
  locked_at         timestamptz,
  created_at        timestamptz   not null default now(),
  updated_at        timestamptz   not null default now(),
  constraint iso2429_cabinets_tenant_id_id_key unique (tenant_id, id),
  constraint iso2429_cabinets_tenant_year_key unique (tenant_id, fiscal_year),
  constraint iso2429_cabinets_year_check
    check (fiscal_year between 2020 and 2100),
  constraint iso2429_cabinets_level_check
    check (achieved_level is null or achieved_level between 0 and 5),
  constraint iso2429_cabinets_status_check
    check (status in ('OPEN', 'LOCKED')),
  constraint iso2429_cabinets_hash_check
    check (integrity_hash is null or integrity_hash ~ '^[0-9a-f]{64}$')
);

select app.enable_tenant_rls('public.iso2429_cabinets'::regclass);

create or replace function app.iso2429_cabinets_guard_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.status = 'LOCKED' then
    if tg_op = 'UPDATE'
       and new.status <> 'LOCKED'
       and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Tu ho so 2429-BYT da khoa bat bien (LOCKED), khong the %', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger iso2429_cabinets_guard_locked
  before update or delete on public.iso2429_cabinets
  for each row execute function app.iso2429_cabinets_guard_locked();

-- -----------------------------------------------------------------------------
-- 35) iso2429_evaluations (Đánh giá 169 tiêu chí / 12 ngăn chương 2429-BYT)
-- -----------------------------------------------------------------------------
create table public.iso2429_evaluations (
  id              uuid         primary key default gen_random_uuid(),
  tenant_id       uuid         not null references public.tenants (id) on delete restrict,
  cabinet_id      uuid         not null,
  chapter_no      smallint     not null,
  criterion_code  varchar(16)  not null,
  star_level      smallint     not null default 0,
  status          varchar(8),
  sub_items_json  jsonb        not null default '[]'::jsonb,
  score           numeric(4,2),
  comment         text,
  live_links_json jsonb        not null default '[]'::jsonb,
  created_at      timestamptz  not null default now(),
  updated_at      timestamptz  not null default now(),
  constraint iso2429_evaluations_tenant_id_id_key unique (tenant_id, id),
  constraint iso2429_evaluations_cabinet_criterion_key
    unique (tenant_id, cabinet_id, criterion_code),
  constraint iso2429_evaluations_chapter_check
    check (chapter_no between 1 and 12),
  constraint iso2429_evaluations_star_level_check
    check (star_level in (0, 1, 3)),
  constraint iso2429_evaluations_status_check
    check (status is null or status in ('D', 'MP', 'K', 'KAD')),
  constraint iso2429_evaluations_cabinet_fkey
    foreign key (tenant_id, cabinet_id) references public.iso2429_cabinets (tenant_id, id)
    on delete restrict
);

create index idx_iso2429_eval_cabinet_chapter
  on public.iso2429_evaluations (tenant_id, cabinet_id, chapter_no);

select app.enable_tenant_rls('public.iso2429_evaluations'::regclass);

create or replace function app.iso2429_evaluations_guard_cabinet_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_tenant_id  uuid := coalesce(new.tenant_id, old.tenant_id);
  v_cabinet_id uuid := coalesce(new.cabinet_id, old.cabinet_id);
begin
  if exists (
    select 1
    from public.iso2429_cabinets c
    where c.tenant_id = v_tenant_id
      and c.id = v_cabinet_id
      and c.status = 'LOCKED'
  ) then
    raise exception 'Tu 2429-BYT cha da khoa (LOCKED), khong the % danh gia tieu chi', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger iso2429_evaluations_guard_cabinet_locked
  before insert or update or delete on public.iso2429_evaluations
  for each row execute function app.iso2429_evaluations_guard_cabinet_locked();

-- -----------------------------------------------------------------------------
-- 36) sop_documents (Quản lý SOP & Biểu mẫu — Obsolete Lock + 2 cấp bậc xem)
-- -----------------------------------------------------------------------------
create table public.sop_documents (
  id               uuid        primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.tenants (id) on delete restrict,
  doc_code         varchar(64) not null,
  title            text        not null,
  category         varchar(16) not null,
  version          varchar(16) not null,
  status           varchar(20) not null default 'DRAFT',
  effective_date   date,
  next_review_date date,
  iso2429_criteria text[]      not null default '{}'::text[],
  s3_key           text        not null,
  sha256           char(64)    not null,
  superseded_by_id uuid,
  approved_by      uuid        references public.users (id) on delete restrict,
  created_at       timestamptz not null default now(),
  updated_at       timestamptz not null default now(),
  constraint sop_documents_tenant_id_id_key unique (tenant_id, id),
  constraint sop_documents_tenant_code_ver_key unique (tenant_id, doc_code, version),
  constraint sop_documents_category_check
    check (category in ('SOP', 'FORM', 'POLICY', 'EXTERNAL')),
  constraint sop_documents_status_check
    check (status in ('DRAFT', 'PENDING', 'ACTIVE', 'OBSOLETE')),
  constraint sop_documents_sha256_check
    check (sha256 ~ '^[0-9a-f]{64}$'),
  constraint sop_documents_superseded_fkey
    foreign key (tenant_id, superseded_by_id) references public.sop_documents (tenant_id, id)
    on delete restrict
);

revoke all on public.sop_documents from anon, authenticated, public;
grant select, insert, update, delete on public.sop_documents to vietqora_api;
alter table public.sop_documents enable row level security;
alter table public.sop_documents force row level security;

-- VIEWER chỉ thấy bản đang có hiệu lực (ACTIVE) ngay từ tầng DB
create policy sop_documents_tenant_select on public.sop_documents
  for select to vietqora_api
  using (
    tenant_id = app.current_tenant_id()
    and (not app.is_viewer() or status = 'ACTIVE')
  );

create policy sop_documents_tenant_insert on public.sop_documents
  for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
  );

create policy sop_documents_tenant_update on public.sop_documents
  for update to vietqora_api
  using (tenant_id = app.current_tenant_id())
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
  );

create policy sop_documents_tenant_delete on public.sop_documents
  for delete to vietqora_api
  using (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and not app.is_viewer()
  );

select app.add_updated_at_trigger('public.sop_documents'::regclass);

-- Obsolete Lock: bản HẾT HIỆU LỰC bất biến
create or replace function app.sop_documents_obsolete_lock()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.status = 'OBSOLETE' then
    raise exception 'Tai lieu SOP o trang thai OBSOLETE (Obsolete Lock), khong the %', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger sop_documents_obsolete_lock
  before update or delete on public.sop_documents
  for each row execute function app.sop_documents_obsolete_lock();

-- -----------------------------------------------------------------------------
-- 37) document_acknowledgements (Xác nhận đã đọc — ngoại lệ cho phép VIEWER tự INSERT)
-- -----------------------------------------------------------------------------
create table public.document_acknowledgements (
  id              uuid        primary key default gen_random_uuid(),
  tenant_id       uuid        not null references public.tenants (id) on delete restrict,
  target_type     varchar(16) not null,
  target_id       uuid        not null,
  user_id         uuid        not null references public.users (id) on delete restrict,
  acknowledged_at timestamptz not null default now(),
  constraint document_acknowledgements_tenant_id_id_key unique (tenant_id, id),
  constraint document_acknowledgements_unique_ack
    unique (tenant_id, target_type, target_id, user_id),
  constraint document_acknowledgements_target_type_check
    check (target_type in ('SOP', 'REGULATION', 'ARTICLE'))
);

revoke all on public.document_acknowledgements from anon, authenticated, public;
grant select, insert on public.document_acknowledgements to vietqora_api;
alter table public.document_acknowledgements enable row level security;
alter table public.document_acknowledgements force row level security;

create policy document_acknowledgements_tenant_select on public.document_acknowledgements
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id());

-- Cho phép MỌI thành viên (bao gồm VIEWER) tự bấm [Xác nhận đã đọc] cho chính mình
create policy document_acknowledgements_self_insert on public.document_acknowledgements
  for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and user_id = app.current_user_id()
  );

create trigger document_acknowledgements_forbid_mutation
  before update or delete on public.document_acknowledgements
  for each row execute function app.forbid_mutation();
