-- =============================================================================
-- VIETQORA — M10: Calendar, alerts, QMS 2429 & reports (4 bảng)
--   cal_events, system_alerts, qms_2429_assessments, rpt_saved_reports
-- =============================================================================

create table public.cal_events (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  source_type   varchar(24) not null default 'MANUAL',
  source_ref_id uuid,
  title         varchar(200) not null,
  start_at      timestamptz not null,
  end_at        timestamptz,
  due_date      date,
  priority      varchar(16) not null default 'MEDIUM',
  status        varchar(16) not null default 'UPCOMING',
  assignee_id   uuid references public.iam_users (id) on delete restrict,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint cal_events_source_type_check
    check (source_type in ('IQC', 'EQA', 'EQUIPMENT', 'CAPA', 'QMS_2429', 'MANUAL')),
  constraint cal_events_priority_check
    check (priority in ('LOW', 'MEDIUM', 'HIGH', 'CRITICAL')),
  constraint cal_events_status_check
    check (status in ('UPCOMING', 'OVERDUE', 'DONE', 'CANCELLED')),
  constraint cal_events_time_check
    check (end_at is null or end_at >= start_at),
  constraint cal_events_tenant_id_id_key unique (tenant_id, id)
);

create index cal_events_tenant_start_idx
  on public.cal_events (tenant_id, start_at, status);

select app.enable_tenant_rls('public.cal_events'::regclass);

-- ----------------------------- system_alerts --------------------------------
-- D-06: đúng 6 nguồn cảnh báo, khớp vietqora_shared::AlertSource.
create table public.system_alerts (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id        uuid,
  source_type   varchar(32) not null,
  source_ref_id uuid,
  severity      varchar(16) not null default 'WARNING',
  message       text        not null,
  status        varchar(16) not null default 'OPEN',
  acked_by      uuid references public.iam_users (id) on delete restrict,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  resolved_at_utc timestamptz,
  constraint system_alerts_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint system_alerts_source_type_check
    check (source_type in (
      'WESTGARD', 'LOT_EXPIRY', 'LOW_STOCK',
      'EQUIPMENT_MAINTENANCE', 'EQA_DUE', 'CAPA_2429_OVERDUE'
    )),
  constraint system_alerts_severity_check
    check (severity in ('INFO', 'WARNING', 'CRITICAL')),
  constraint system_alerts_status_check
    check (status in ('OPEN', 'ACK', 'RESOLVED')),
  constraint system_alerts_tenant_id_id_key unique (tenant_id, id)
);

create index system_alerts_tenant_status_idx
  on public.system_alerts (tenant_id, status, severity, created_at_utc desc);

select app.enable_tenant_rls('public.system_alerts'::regclass);

-- ------------------------ qms_2429_assessments ------------------------------
create table public.qms_2429_assessments (
  id                    uuid primary key default gen_random_uuid(),
  tenant_id             uuid        not null references public.saas_tenants (id) on delete restrict,
  assessment_name       varchar(150) not null,
  period_label          varchar(32),
  status                varchar(16) not null default 'DRAFT',
  criteria_scores_json  jsonb       not null,
  linked_evidences_json jsonb       not null default '[]'::jsonb,
  total_score           numeric(6, 2),
  mandatory_passed      boolean     not null default false,
  created_by            uuid references public.iam_users (id) on delete restrict,
  finalized_at          timestamptz,
  created_at_utc        timestamptz not null default now(),
  updated_at_utc        timestamptz not null default now(),
  constraint qms_2429_assessments_status_check
    check (status in ('DRAFT', 'FINALIZED')),
  constraint qms_2429_assessments_score_check
    check (total_score is null or (total_score >= 0 and total_score <= 268)),
  constraint qms_2429_assessments_tenant_id_id_key unique (tenant_id, id)
);

create index qms_2429_assessments_tenant_period_idx
  on public.qms_2429_assessments (tenant_id, period_label);

select app.enable_tenant_rls('public.qms_2429_assessments'::regclass);

create or replace function app.qms_guard_finalized()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op <> 'INSERT' and old.status = 'FINALIZED' then
    raise exception 'Bai danh gia 2429 da FINALIZED, khong the %', lower(tg_op)
      using errcode = '55000';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger qms_2429_assessments_guard_finalized
  before update or delete on public.qms_2429_assessments
  for each row execute function app.qms_guard_finalized();

-- --------------------------- rpt_saved_reports ------------------------------
create table public.rpt_saved_reports (
  id                uuid primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.saas_tenants (id) on delete restrict,
  report_type       varchar(32) not null,
  filter_params_json jsonb      not null default '{}'::jsonb,
  file_format       varchar(8)  not null,
  storage_obj_key   text,
  sha256_hash       char(64)    not null,
  created_by        uuid references public.iam_users (id) on delete restrict,
  created_at_utc    timestamptz not null default now(),
  updated_at_utc    timestamptz not null default now(),
  constraint rpt_saved_reports_type_check
    check (report_type in (
      'IQC_SUMMARY', 'EQA_SUMMARY', 'QMS_2429', 'CAPA_KPI', 'INVENTORY', 'EXECUTIVE_ALL'
    )),
  constraint rpt_saved_reports_format_check check (file_format in ('XLSX', 'PDF')),
  constraint rpt_saved_reports_hash_check check (char_length(sha256_hash) = 64),
  constraint rpt_saved_reports_tenant_id_id_key unique (tenant_id, id)
);

create index rpt_saved_reports_tenant_type_idx
  on public.rpt_saved_reports (tenant_id, report_type, created_at_utc desc);

select app.enable_tenant_rls('public.rpt_saved_reports'::regclass);
