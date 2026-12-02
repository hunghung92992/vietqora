-- =============================================================================
-- VIETQORA v3.0-RS — M10: Lịch, Cảnh báo 6 Nguồn, Ca trực & BI (4 bảng)
-- =============================================================================
-- Bảng (MOD-015 & MOD-016):
--   38. alerts           (cảnh báo 6 nguồn, leo thang 3 tầng, khóa tắt tay)
--   39. calendar_events  (lịch công việc, lặp lại, ủy quyền nghỉ phép)
--   40. shift_handovers  (sổ bàn giao ca trực)
--   41. saved_reports    (báo cáo BI & Gói Xem xét Lãnh đạo — khóa khi locked_at)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 38) alerts (Trung tâm cảnh báo 6 nguồn + Deduplication + Escalation 3 tầng)
-- -----------------------------------------------------------------------------
create table public.alerts (
  id                 uuid        primary key default gen_random_uuid(),
  tenant_id          uuid        not null references public.tenants (id) on delete restrict,
  source_module      varchar(24) not null,
  severity           varchar(12) not null,
  is_non_dismissible boolean     not null default false,
  escalation_level   smallint    not null default 1,
  dedup_key          varchar(128),
  occurrence_count   int         not null default 1,
  payload_json       jsonb       not null default '{}'::jsonb,
  acknowledged_by    uuid        references public.users (id) on delete restrict,
  resolved_at        timestamptz,
  created_at         timestamptz not null default now(),
  updated_at         timestamptz not null default now(),
  constraint alerts_tenant_id_id_key unique (tenant_id, id),
  constraint alerts_source_module_check
    check (source_module in ('EQUIPMENT', 'INVENTORY', 'IQC', 'LIS', 'EQA', 'CAPA_VALIDATION')),
  constraint alerts_severity_check
    check (severity in ('INFO', 'WARNING', 'CRITICAL')),
  constraint alerts_escalation_check
    check (escalation_level between 1 and 3),
  constraint alerts_occurrence_count_check
    check (occurrence_count >= 1)
);

create index idx_alerts_tenant_open
  on public.alerts (tenant_id, severity, created_at desc)
  where resolved_at is null;

select app.enable_tenant_rls('public.alerts'::regclass);

-- Chặn tắt tay cảnh báo is_non_dismissible = true (Hard-Lock / quá hạn) nếu chưa có cờ hệ thống
create or replace function app.alerts_guard_non_dismissible()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.is_non_dismissible
     and old.resolved_at is null
     and new.resolved_at is not null
     and coalesce(current_setting('app.system_resolve_alert', true), '') <> 'true' then
    raise exception 'Canh bao bat buoc (is_non_dismissible = true) chi duoc tu dong dong khi xu ly xong tai nguon'
      using errcode = '42501';
  end if;
  return new;
end;
$$;

create trigger alerts_guard_non_dismissible
  before update on public.alerts
  for each row execute function app.alerts_guard_non_dismissible();

-- -----------------------------------------------------------------------------
-- 39) calendar_events (Lịch công việc, Kế hoạch chất lượng 12 tháng & Ủy quyền)
-- -----------------------------------------------------------------------------
create table public.calendar_events (
  id              uuid        primary key default gen_random_uuid(),
  tenant_id       uuid        not null references public.tenants (id) on delete restrict,
  title           text        not null,
  event_type      varchar(32) not null,
  source_module   varchar(24),
  source_ref_id   uuid,
  start_at        timestamptz not null,
  end_at          timestamptz,
  recurrence_rule text,
  assignee_id     uuid        references public.users (id) on delete restrict,
  delegated_to_id uuid        references public.users (id) on delete restrict,
  status          varchar(24) not null default 'OPEN',
  created_at      timestamptz not null default now(),
  updated_at      timestamptz not null default now(),
  constraint calendar_events_tenant_id_id_key unique (tenant_id, id),
  constraint calendar_events_time_check
    check (end_at is null or end_at >= start_at),
  constraint calendar_events_status_check
    check (status in ('OPEN', 'IN_PROGRESS', 'DONE', 'CANCELLED'))
);

create index idx_calendar_events_tenant_start
  on public.calendar_events (tenant_id, start_at asc);

select app.enable_tenant_rls('public.calendar_events'::regclass);

-- -----------------------------------------------------------------------------
-- 40) shift_handovers (Sổ Bàn giao Ca trực — gom máy Hard-Lock & tồn đọng)
-- -----------------------------------------------------------------------------
create table public.shift_handovers (
  id                       uuid        primary key default gen_random_uuid(),
  tenant_id                uuid        not null references public.tenants (id) on delete restrict,
  department               varchar(64) not null,
  shift_code               varchar(24) not null,
  handover_date            date        not null,
  from_user_id             uuid        not null references public.users (id) on delete restrict,
  to_user_id               uuid        references public.users (id) on delete restrict,
  hard_locked_snapshot_json jsonb      not null default '[]'::jsonb,
  pending_items_json       jsonb       not null default '[]'::jsonb,
  notes                    text,
  confirmed_at             timestamptz,
  created_at               timestamptz not null default now(),
  updated_at               timestamptz not null default now(),
  constraint shift_handovers_tenant_id_id_key unique (tenant_id, id)
);

create index idx_shift_handovers_tenant_date
  on public.shift_handovers (tenant_id, handover_date desc, department);

select app.enable_tenant_rls('public.shift_handovers'::regclass);

-- -----------------------------------------------------------------------------
-- 41) saved_reports (Kho Báo cáo BI & Gói Xem xét Lãnh đạo — khóa khi locked_at)
-- -----------------------------------------------------------------------------
create table public.saved_reports (
  id            uuid        primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.tenants (id) on delete restrict,
  report_type   varchar(48) not null,
  period_label  varchar(64) not null,
  params_json   jsonb       not null default '{}'::jsonb,
  schedule_cron varchar(64),
  channels_json jsonb       not null default '[]'::jsonb,
  s3_key        text,
  sha256        char(64),
  locked_at     timestamptz,
  created_by    uuid        not null references public.users (id) on delete restrict,
  created_at    timestamptz not null default now(),
  updated_at    timestamptz not null default now(),
  constraint saved_reports_tenant_id_id_key unique (tenant_id, id),
  constraint saved_reports_sha256_check
    check (sha256 is null or sha256 ~ '^[0-9a-f]{64}$')
);

select app.enable_tenant_rls('public.saved_reports'::regclass);

create or replace function app.saved_reports_guard_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.locked_at is not null then
    raise exception 'Bao cao BI da chot khoa (locked_at IS NOT NULL), khong the %', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger saved_reports_guard_locked
  before update or delete on public.saved_reports
  for each row execute function app.saved_reports_guard_locked();
