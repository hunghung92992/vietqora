-- VIETQORA v3.0-RS — M35: Tủ Hồ sơ Cơ sở Xét nghiệm Khẳng định HIV (Chiến lược III).
-- M00-M34 are immutable. All 6 tables enforce ENABLE+FORCE RLS, Zero-PII CHECKs,
-- composite tenant FKs, and REVOKE DELETE from vietqora_api.

-- 1) Tủ hồ sơ HIV theo năm (OPEN / LOCKED SHA-256)
create table public.hiv_cabinets (
  id                            uuid primary key default gen_random_uuid(),
  tenant_id                     uuid not null references public.tenants(id) on delete restrict,
  fiscal_year                   integer not null check (fiscal_year between 2020 and 2100),
  status                        varchar(16) not null default 'OPEN' check (status in ('OPEN', 'LOCKED')),
  passed_items                  integer not null default 0 check (passed_items >= 0),
  total_items                   integer not null default 0 check (total_items >= 0),
  integrity_hash                char(64) check (integrity_hash is null or integrity_hash ~ '^[0-9a-f]{64}$'),
  pinned_evidence_snapshot_json jsonb not null default '[]'::jsonb,
  locked_by                     uuid references public.users(id) on delete restrict,
  locked_at                     timestamptz,
  created_at                    timestamptz not null default now(),
  updated_at                    timestamptz not null default now(),
  unique (tenant_id, id),
  unique (tenant_id, fiscal_year)
);

-- 2) Đánh giá từng mục kiểm tra trong 8 Ngăn hồ sơ HIV
create table public.hiv_evaluations (
  id          uuid primary key default gen_random_uuid(),
  tenant_id   uuid not null references public.tenants(id) on delete restrict,
  cabinet_id  uuid not null,
  drawer_no   smallint not null check (drawer_no between 1 and 8),
  item_code   varchar(24) not null,
  status      varchar(8) check (status is null or status in ('D', 'K', 'KAD')),
  comment     text not null default ''
    check (comment !~* E'(^|\\r?\\n)[[:space:]]*(P|PID)\\|')
    check (comment !~ E'(^|[^0-9])[0-9]{10,}([^0-9]|$)'),
  updated_by  uuid references public.users(id) on delete restrict,
  created_at  timestamptz not null default now(),
  updated_at  timestamptz not null default now(),
  unique (tenant_id, id),
  unique (tenant_id, cabinet_id, item_code),
  foreign key (tenant_id, cabinet_id) references public.hiv_cabinets(tenant_id, id) on delete restrict
);

-- 3) Minh chứng hồ sơ HIV (Đa năm / Theo năm, liên kết đa mục, 6 định dạng media, Zero-PII)
create table public.hiv_evidence_items (
  id                 uuid primary key default gen_random_uuid(),
  tenant_id          uuid not null references public.tenants(id) on delete restrict,
  cabinet_id         uuid,
  drawer_no          smallint not null check (drawer_no between 1 and 8),
  item_code          varchar(24) not null,
  related_item_codes text[] not null default '{}'::text[],
  evidence_scope     varchar(16) not null check (evidence_scope in ('MULTI_YEAR', 'ANNUAL')),
  valid_from_year    integer not null check (valid_from_year between 2020 and 2100),
  valid_to_year      integer check (valid_to_year is null or valid_to_year >= valid_from_year),
  status             varchar(16) not null default 'ACTIVE'
    check (status in ('ACTIVE', 'SUPERSEDED', 'ARCHIVED')),
  source_kind        varchar(16) not null check (source_kind in ('EVIDENCE_FILE', 'LIVE_LINK')),
  evidence_file_id   uuid,
  live_link_json     jsonb not null default '{}'::jsonb,
  file_name_snapshot text not null
    check (file_name_snapshot !~* E'(^|\\r?\\n)[[:space:]]*(P|PID)\\|')
    check (file_name_snapshot !~ E'(^|[^0-9])[0-9]{10,}([^0-9]|$)'),
  description        text not null default ''
    check (description !~* E'(^|\\r?\\n)[[:space:]]*(P|PID)\\|')
    check (description !~ E'(^|[^0-9])[0-9]{10,}([^0-9]|$)'),
  sha256             char(64) not null check (sha256 ~ '^[0-9a-f]{64}$'),
  created_by         uuid references public.users(id) on delete restrict,
  created_at         timestamptz not null default now(),
  updated_at         timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, cabinet_id) references public.hiv_cabinets(tenant_id, id) on delete restrict,
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id) on delete restrict
);

-- 4) Phác đồ Chiến lược III (SP1 Sàng lọc + SP2 Khẳng định 1 + SP3 Khẳng định 2)
create table public.hiv_strategy_panels (
  id             uuid primary key default gen_random_uuid(),
  tenant_id      uuid not null references public.tenants(id) on delete restrict,
  panel_code     varchar(48) not null,
  effective_from date not null,
  effective_to   date check (effective_to is null or effective_to >= effective_from),
  status         varchar(16) not null default 'ACTIVE' check (status in ('ACTIVE', 'RETIRED')),
  sp1_name       text not null,
  sp1_principle  text not null,
  sp1_reg_no     varchar(80) not null default '',
  sp2_name       text not null,
  sp2_principle  text not null,
  sp2_reg_no     varchar(80) not null default '',
  sp3_name       text not null,
  sp3_principle  text not null,
  sp3_reg_no     varchar(80) not null default '',
  algorithm_note text not null default ''
    check (algorithm_note !~* E'(^|\\r?\\n)[[:space:]]*(P|PID)\\|')
    check (algorithm_note !~ E'(^|[^0-9])[0-9]{10,}([^0-9]|$)'),
  created_by     uuid references public.users(id) on delete restrict,
  created_at     timestamptz not null default now(),
  updated_at     timestamptz not null default now(),
  unique (tenant_id, id),
  unique (tenant_id, panel_code)
);

-- 5) Hộp lưu mẫu -20°C (HIVBM005 — lưới 7x10 theo Mã số PXN ẩn danh, Zero-PII)
create table public.hiv_storage_boxes (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid not null references public.tenants(id) on delete restrict,
  freezer_code  varchar(48) not null,
  rack_code     varchar(48) not null default '',
  box_code      varchar(48) not null,
  temperature_c numeric(5,1) not null default -20.0 check (temperature_c between -90.0 and 10.0),
  rows_count    smallint not null default 7 check (rows_count between 1 and 12),
  cols_count    smallint not null default 10 check (cols_count between 1 and 12),
  started_date  date not null default current_date,
  ended_date    date check (ended_date is null or ended_date >= started_date),
  status        varchar(16) not null default 'ACTIVE' check (status in ('ACTIVE', 'FULL', 'ARCHIVED')),
  slots_json    jsonb not null default '[]'::jsonb
    check (slots_json::text !~* E'(^|\\r?\\n)[[:space:]]*(P|PID)\\|')
    check (slots_json::text !~ E'(^|[^0-9])[0-9]{10,}([^0-9]|$)'),
  created_by    uuid references public.users(id) on delete restrict,
  created_at    timestamptz not null default now(),
  updated_at    timestamptz not null default now(),
  unique (tenant_id, id),
  unique (tenant_id, freezer_code, box_code)
);

-- 6) Nhật ký mẫu ẩn danh & Phiếu nội kiểm vạch C/T (HIVBM003/007/009/014 + IQC)
create table public.hiv_specimen_logs (
  id              uuid primary key default gen_random_uuid(),
  tenant_id       uuid not null references public.tenants(id) on delete restrict,
  log_type        varchar(24) not null
    check (log_type in ('SEND_RECEIVE', 'REJECT', 'DISCARD', 'IQC_CT')),
  log_date        date not null default current_date,
  anonymous_code  varchar(64) not null
    check (anonymous_code !~ E'[0-9]{10,}'),
  reagent_or_unit text not null default ''
    check (reagent_or_unit !~* E'(^|\\r?\\n)[[:space:]]*(P|PID)\\|')
    check (reagent_or_unit !~ E'(^|[^0-9])[0-9]{10,}([^0-9]|$)'),
  result_summary  text not null default ''
    check (result_summary !~* E'(^|\\r?\\n)[[:space:]]*(P|PID)\\|')
    check (result_summary !~ E'(^|[^0-9])[0-9]{10,}([^0-9]|$)'),
  note            text not null default ''
    check (note !~* E'(^|\\r?\\n)[[:space:]]*(P|PID)\\|')
    check (note !~ E'(^|[^0-9])[0-9]{10,}([^0-9]|$)'),
  created_by      uuid references public.users(id) on delete restrict,
  created_at      timestamptz not null default now(),
  unique (tenant_id, id)
);

-- Indexes
create index idx_hiv_eval_cabinet_drawer on public.hiv_evaluations (tenant_id, cabinet_id, drawer_no);
create index idx_hiv_evidence_tenant_drawer on public.hiv_evidence_items (tenant_id, drawer_no, item_code, status);
create index idx_hiv_strategy_tenant_status on public.hiv_strategy_panels (tenant_id, status, effective_from desc);
create index idx_hiv_boxes_tenant_status on public.hiv_storage_boxes (tenant_id, status, started_date desc);
create index idx_hiv_logs_tenant_type_date on public.hiv_specimen_logs (tenant_id, log_type, log_date desc);

-- Enable + Force RLS and least-privilege grants (NO DELETE for vietqora_api)
do $$
declare
  tbl text;
begin
  foreach tbl in array array[
    'hiv_cabinets',
    'hiv_evaluations',
    'hiv_evidence_items',
    'hiv_strategy_panels',
    'hiv_storage_boxes',
    'hiv_specimen_logs'
  ] loop
    execute format('select app.enable_tenant_rls(%L::regclass)', 'public.' || tbl);
    execute format('revoke delete on public.%I from vietqora_api, public, anon, authenticated', tbl);
    if tbl <> 'hiv_specimen_logs' then
      execute format('select app.add_updated_at_trigger(%L::regclass)', 'public.' || tbl);
    end if;
  end loop;
end $$;

-- Lock guards for LOCKED hiv_cabinets and their child evaluations
create or replace function app.m35_guard_hiv_cabinet_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.status = 'LOCKED' then
    if tg_op = 'UPDATE' and new.status <> 'LOCKED' and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Tủ hồ sơ HIV đã khóa bất biến (LOCKED), không thể %', tg_op
      using errcode = '42501';
  end if;
  return new;
end;
$$;
revoke all on function app.m35_guard_hiv_cabinet_locked() from public, anon, authenticated, vietqora_api;

create trigger hiv_cabinets_guard_locked
  before update on public.hiv_cabinets
  for each row execute function app.m35_guard_hiv_cabinet_locked();

create or replace function app.m35_guard_hiv_eval_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if exists (
    select 1 from public.hiv_cabinets c
     where c.tenant_id = new.tenant_id and c.id = new.cabinet_id and c.status = 'LOCKED'
  ) then
    raise exception 'Tủ hồ sơ HIV cha đã khóa (LOCKED), không thể cập nhật đánh giá'
      using errcode = '42501';
  end if;
  return new;
end;
$$;
revoke all on function app.m35_guard_hiv_eval_locked() from public, anon, authenticated, vietqora_api;

create trigger hiv_evaluations_guard_locked
  before insert or update on public.hiv_evaluations
  for each row execute function app.m35_guard_hiv_eval_locked();
