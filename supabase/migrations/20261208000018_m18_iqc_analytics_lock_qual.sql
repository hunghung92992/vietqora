-- =============================================================================
-- VIETQORA v3.0-RS — M18 (Gói 2A): Analytics, Chốt sổ tháng, Lịch & Hard-Lock,
-- Tách chiết mẫu nội kiểm (Aliquoting) & Đánh giá IQC Định tính (Vạch C/T)
-- =============================================================================
-- Tái sử dụng & mở rộng các bảng đã có từ M05/M17:
--   * public.iqc_month_locks
--   * public.iqc_sigma_snapshots
--   * public.iqc_schedules
-- Bổ sung 6 bảng mới chuẩn Multi-Tenant + ENABLE/FORCE RLS + Zero-PII:
--   49. public.iqc_hard_lock_events      (Lịch sử Hard-Lock bất biến append-only)
--   50. public.iqc_aliquot_batches       (Đợt tách chiết mẫu nội kiểm)
--   51. public.iqc_aliquot_comparisons   (Bảng đối chiếu kết quả mẫu ngoại kiểm)
--   52. public.iqc_aliquot_tubes         (Ống/cup lưu tự sinh [code]/D1..Dn, A1..An)
--   53. public.iqc_qualitative_records   (Phiếu đánh giá IQC Định tính Zero-PII)
--   54. public.iqc_qualitative_readings  (Chi tiết dòng đọc Vạch C/T & tổng quát)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 1) Mở rộng & siết bất biến trên iqc_month_locks và iqc_sigma_snapshots (M05/M17)
-- -----------------------------------------------------------------------------
alter table public.iqc_month_locks
  add column qa_checked_by         uuid references public.users (id) on delete restrict,
  add column qa_checked_at         timestamptz,
  add column summary_snapshot_json jsonb not null default '{}'::jsonb,
  add column lock_note             text,
  add constraint iqc_month_locks_summary_obj_check
    check (jsonb_typeof(summary_snapshot_json) = 'object'),
  add constraint iqc_month_locks_zero_pii_check
    check (
      coalesce(lock_note, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(reopen_reason, '') !~* E'(^|[\r\n])P\\||PID\\|'
    );

revoke delete on public.iqc_month_locks from vietqora_api;

create or replace function app.iqc_guard_month_lock_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  perform pg_advisory_xact_lock(
    hashtextextended('iqc:' || coalesce(new.tenant_id, old.tenant_id)::text, 0)
  );
  if tg_op = 'DELETE' then
    raise exception 'Khong duoc xoa cung lich su chot so thang IQC' using errcode = '42501';
  end if;
  if tg_op = 'UPDATE' and old.status = 'LOCKED' then
    if new.status <> 'LOCKED' and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Ky IQC da khoa, can quyen REOPEN_LOCKED_PERIOD de mo lai' using errcode = '42501';
  end if;
  return new;
end;
$$;

alter table public.iqc_sigma_snapshots
  add column n_excluded        int              not null default 0,
  add column tea_pct           double precision,
  add column sigma_reason      varchar(48),
  add column sigma_tier        varchar(24),
  add column recommended_rules text[]           not null default '{}'::text[],
  add column qa_checked_at     timestamptz,
  add constraint iqc_sigma_snapshots_n_excluded_check
    check (n_excluded >= 0),
  add constraint iqc_sigma_snapshots_tea_finite_check
    check (tea_pct is null or coalesce(tea_pct > 0 and tea_pct < 'Infinity'::float8, false)),
  add constraint iqc_sigma_snapshots_tier_check
    check (
      sigma_tier is null
      or sigma_tier in ('WORLD_CLASS', 'EXCELLENT', 'GOOD', 'MARGINAL', 'UNACCEPTABLE')
    ),
  add constraint iqc_sigma_snapshots_finite_check
    check (
      (mean_val  is null or coalesce(abs(mean_val)  < 'Infinity'::float8, false))
      and (sd_val    is null or coalesce(sd_val >= 0 and sd_val < 'Infinity'::float8, false))
      and (cv_pct    is null or coalesce(cv_pct >= 0 and cv_pct < 'Infinity'::float8, false))
      and (bias_pct  is null or coalesce(abs(bias_pct)  < 'Infinity'::float8, false))
      and (te_pct    is null or coalesce(te_pct >= 0 and te_pct < 'Infinity'::float8, false))
      and (sigma_val is null or coalesce(abs(sigma_val) < 'Infinity'::float8, false))
    );

revoke delete on public.iqc_sigma_snapshots from vietqora_api;

create or replace function app.iqc_guard_sigma_snapshot_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  perform pg_advisory_xact_lock(
    hashtextextended('iqc:' || coalesce(new.tenant_id, old.tenant_id)::text, 0)
  );
  if tg_op = 'DELETE' then
    raise exception 'Khong duoc xoa cung ban chup Six Sigma thang IQC' using errcode = '42501';
  end if;
  if tg_op = 'UPDATE' and old.approval_status = 'LOCKED' then
    if new.approval_status = 'OPEN'
       and app.has_flag('REOPEN_LOCKED_PERIOD')
       and not exists (
         select 1 from public.iqc_month_locks m
         join public.iqc_chains c on c.tenant_id = m.tenant_id
         join public.test_catalogs t on (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         join public.qc_lots l on (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         where (c.tenant_id, c.id) = (old.tenant_id, old.chain_id)
           and m.period_ym = old.period_ym
           and m.status = 'LOCKED'
           and m.department in (t.department, l.department)
       ) then
      return new;
    end if;
    raise exception 'Ban ghi Six Sigma thang da khoa, can quyen REOPEN_LOCKED_PERIOD de mo lai' using errcode = '42501';
  end if;
  return new;
end;
$$;

-- -----------------------------------------------------------------------------
-- 2) Mở rộng iqc_schedules (M05) & tạo iqc_hard_lock_events bất biến
-- -----------------------------------------------------------------------------
alter table public.iqc_schedules
  add column frequency            varchar(24) not null default 'DAILY',
  add column is_active            boolean     not null default true,
  add column auto_lock_on_reject  boolean     not null default true,
  add column auto_lock_on_overdue boolean     not null default false,
  add column hard_locked_at       timestamptz,
  add column hard_lock_reason     text,
  add column hard_lock_trigger    varchar(24),
  add column hard_lock_run_id     uuid,
  add column hard_locked_by       uuid        references public.users (id) on delete restrict,
  add column last_unlocked_at     timestamptz,
  add column last_unlocked_by     uuid        references public.users (id) on delete restrict,
  add column last_unlock_mode     varchar(24),
  add column last_unlock_reason   text,
  add column last_unlock_run_id   uuid,
  add column last_unlock_capa_id  uuid,
  add column notes                text,
  add constraint iqc_schedules_tenant_chain_key
    unique (tenant_id, chain_id),
  add constraint iqc_schedules_frequency_check
    check (frequency in ('PER_SHIFT', 'DAILY', 'WEEKLY', 'CUSTOM')),
  add constraint iqc_schedules_shift_rule_obj_check
    check (jsonb_typeof(shift_rule) = 'object'),
  add constraint iqc_schedules_hard_lock_trigger_check
    check (hard_lock_trigger is null or hard_lock_trigger in ('REJECT', 'OVERDUE', 'MANUAL')),
  add constraint iqc_schedules_last_unlock_mode_check
    check (last_unlock_mode is null or last_unlock_mode in ('PASS_RERUN', 'CAPA_LINKED', 'EMERGENCY')),
  add constraint iqc_schedules_hard_lock_state_check
    check (not hard_lock_active or (hard_locked_at is not null and is_active and hard_lock_enabled)),
  add constraint iqc_schedules_hard_lock_run_fkey
    foreign key (tenant_id, hard_lock_run_id) references public.iqc_runs (tenant_id, id)
    on delete restrict,
  add constraint iqc_schedules_last_unlock_run_fkey
    foreign key (tenant_id, last_unlock_run_id) references public.iqc_runs (tenant_id, id)
    on delete restrict,
  add constraint iqc_schedules_last_unlock_capa_fkey
    foreign key (tenant_id, last_unlock_capa_id) references public.capa_tickets (tenant_id, id)
    on delete restrict,
  add constraint iqc_schedules_zero_pii_check
    check (
      coalesce(hard_lock_reason, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(emergency_unlock_reason, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(last_unlock_reason, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(notes, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and shift_rule::text !~* E'(^|[\r\n])P\\||PID\\|'
    );

create index idx_iqc_schedules_tenant_active
  on public.iqc_schedules (tenant_id, is_active, hard_lock_active, equipment_id);

-- 49) iqc_hard_lock_events (Lịch sử sự kiện Hard-Lock bất biến — append-only)
create table public.iqc_hard_lock_events (
  id                uuid        primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.tenants (id) on delete restrict,
  schedule_id       uuid        not null,
  equipment_id      uuid        not null,
  chain_id          uuid        not null,
  event_type        varchar(24) not null,
  reason            text        not null,
  trigger_run_id    uuid,
  resolution_run_id uuid,
  capa_ticket_id    uuid,
  actor_id          uuid        not null references public.users (id) on delete restrict,
  created_at        timestamptz not null default now(),
  constraint iqc_hard_lock_events_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_hard_lock_events_type_check
    check (event_type in (
      'LOCKED_AUTO_REJECT',
      'LOCKED_AUTO_OVERDUE',
      'LOCKED_MANUAL',
      'UNLOCKED_PASS_RERUN',
      'UNLOCKED_CAPA',
      'UNLOCKED_EMERGENCY'
    )),
  constraint iqc_hard_lock_events_reason_check
    check (btrim(reason) <> '' and reason !~* E'(^|[\r\n])P\\||PID\\|'),
  constraint iqc_hard_lock_events_schedule_fkey
    foreign key (tenant_id, schedule_id) references public.iqc_schedules (tenant_id, id)
    on delete restrict,
  constraint iqc_hard_lock_events_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint iqc_hard_lock_events_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id)
    on delete restrict,
  constraint iqc_hard_lock_events_trigger_run_fkey
    foreign key (tenant_id, trigger_run_id) references public.iqc_runs (tenant_id, id)
    on delete restrict,
  constraint iqc_hard_lock_events_resolution_run_fkey
    foreign key (tenant_id, resolution_run_id) references public.iqc_runs (tenant_id, id)
    on delete restrict,
  constraint iqc_hard_lock_events_capa_fkey
    foreign key (tenant_id, capa_ticket_id) references public.capa_tickets (tenant_id, id)
    on delete restrict
);

create index idx_iqc_hard_lock_events_schedule
  on public.iqc_hard_lock_events (tenant_id, schedule_id, created_at desc);

create index idx_iqc_hard_lock_events_tenant_created
  on public.iqc_hard_lock_events (tenant_id, created_at desc);

select app.enable_tenant_rls('public.iqc_hard_lock_events'::regclass, true);

create trigger iqc_hard_lock_events_immutable
  before update or delete on public.iqc_hard_lock_events
  for each row execute function app.forbid_mutation();

create or replace function app.iqc_schedules_guard_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_chain_equipment uuid;
begin
  if tg_op = 'DELETE' then
    if old.hard_lock_active then
      raise exception 'Khong duoc xoa lich IQC dang bat Hard-Lock' using errcode = '42501';
    end if;
    if exists (
      select 1 from public.iqc_hard_lock_events e
      where (e.tenant_id, e.schedule_id) = (old.tenant_id, old.id)
    ) then
      raise exception 'Khong duoc xoa cung lich IQC da co lich su Hard-Lock' using errcode = '42501';
    end if;
    return old;
  end if;

  if tg_op = 'UPDATE' then
    if new.tenant_id is distinct from old.tenant_id
       or new.chain_id is distinct from old.chain_id
       or new.equipment_id is distinct from old.equipment_id then
      raise exception 'Khong duoc doi chuoi hoac thiet bi cua lich IQC' using errcode = '42501';
    end if;
    if new.hard_lock_active and not new.is_active then
      raise exception 'Khong duoc tat lich IQC khi dang Hard-Lock' using errcode = 'P0001';
    end if;
  end if;

  select c.equipment_id into v_chain_equipment
  from public.iqc_chains c
  where (c.tenant_id, c.id) = (new.tenant_id, new.chain_id);

  if v_chain_equipment is null or v_chain_equipment <> new.equipment_id then
    raise exception 'Thiet bi cua lich IQC khong khop chuoi IQC' using errcode = '23514';
  end if;

  return new;
end;
$$;

create trigger iqc_schedules_guard_write
  before insert or update or delete on public.iqc_schedules
  for each row execute function app.iqc_schedules_guard_write();

-- -----------------------------------------------------------------------------
-- 3) Nhóm bảng mới 1: Tách chiết mẫu nội kiểm (Aliquoting — 3 bảng động)
-- -----------------------------------------------------------------------------

-- 50) iqc_aliquot_batches (Đợt tách chiết từ mẫu ngoại kiểm / mẫu chuẩn)
create table public.iqc_aliquot_batches (
  id                    uuid           primary key default gen_random_uuid(),
  tenant_id             uuid           not null references public.tenants (id) on delete restrict,
  batch_code            varchar(64)    not null,
  source_type           varchar(24)    not null default 'EQA_SAMPLE',
  eqa_provider          text           not null,
  eqa_round_code        varchar(64)    not null,
  eqa_result_date       date,
  retest_reagent_name   text           not null,
  retest_reagent_lot    varchar(64),
  retest_reagent_expiry date,
  aliquot_date          date           not null,
  expiry_date           date,
  performed_by          uuid           not null references public.users (id) on delete restrict,
  equipment_id          uuid,
  test_id               uuid,
  department            varchar(64)    not null default 'GENERAL',
  centrifuge_rpm        int,
  centrifuge_minutes    numeric(6,2),
  aliquot_volume_ul     numeric(10,2),
  storage_temp_c        numeric(5,2),
  process_notes         text,
  extra_params_json     jsonb          not null default '{}'::jsonb,
  status                varchar(24)    not null default 'ACTIVE',
  created_at            timestamptz    not null default now(),
  updated_at            timestamptz    not null default now(),
  constraint iqc_aliquot_batches_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_aliquot_batches_tenant_code_key unique (tenant_id, batch_code),
  constraint iqc_aliquot_batches_source_type_check
    check (source_type in ('EQA_SAMPLE', 'REFERENCE_MATERIAL', 'IN_HOUSE_POOL')),
  constraint iqc_aliquot_batches_status_check
    check (status in ('ACTIVE', 'COMPLETED', 'ARCHIVED')),
  constraint iqc_aliquot_batches_non_empty_check
    check (
      btrim(batch_code) = batch_code and batch_code <> '' and batch_code !~ '[[:cntrl:]]'
      and btrim(department) = department and department <> '' and department !~ '[[:cntrl:]]'
      and btrim(eqa_provider) <> ''
      and btrim(eqa_round_code) <> ''
      and btrim(retest_reagent_name) <> ''
    ),
  constraint iqc_aliquot_batches_process_params_check
    check (
      (centrifuge_rpm is null or (centrifuge_rpm >= 0 and centrifuge_rpm <= 100000))
      and (centrifuge_minutes is null or (centrifuge_minutes >= 0 and centrifuge_minutes <= 1440))
      and (aliquot_volume_ul is null or (aliquot_volume_ul > 0 and aliquot_volume_ul <= 1000000))
      and (storage_temp_c is null or (storage_temp_c >= -196 and storage_temp_c <= 60))
      and jsonb_typeof(extra_params_json) = 'object'
    ),
  constraint iqc_aliquot_batches_dates_check
    check (expiry_date is null or expiry_date >= aliquot_date),
  constraint iqc_aliquot_batches_zero_pii_check
    check (
      batch_code !~* E'(^|[\r\n])P\\||PID\\|'
      and department !~* E'(^|[\r\n])P\\||PID\\|'
      and eqa_provider !~* E'(^|[\r\n])P\\||PID\\|'
      and eqa_round_code !~* E'(^|[\r\n])P\\||PID\\|'
      and retest_reagent_name !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(retest_reagent_lot, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(process_notes, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and extra_params_json::text !~* E'(^|[\r\n])P\\||PID\\|'
    ),
  constraint iqc_aliquot_batches_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint iqc_aliquot_batches_test_fkey
    foreign key (tenant_id, test_id) references public.test_catalogs (tenant_id, id)
    on delete restrict
);

create index idx_iqc_aliquot_batches_tenant_date
  on public.iqc_aliquot_batches (tenant_id, aliquot_date desc, created_at desc);

select app.enable_tenant_rls('public.iqc_aliquot_batches'::regclass);
revoke delete on public.iqc_aliquot_batches from vietqora_api;

-- 51) iqc_aliquot_comparisons (Bảng đối chiếu kết quả từng mẫu ngoại kiểm)
create table public.iqc_aliquot_comparisons (
  id                  uuid        primary key default gen_random_uuid(),
  tenant_id           uuid        not null references public.tenants (id) on delete restrict,
  batch_id            uuid        not null,
  eqa_sample_code     varchar(64) not null,
  sample_role         varchar(16) not null default 'POSITIVE',
  provider_result     text        not null,
  retest_result       text        not null,
  is_concordant       boolean     not null default true,
  positive_tube_count int         not null default 0,
  negative_tube_count int         not null default 0,
  notes               text,
  created_at          timestamptz not null default now(),
  updated_at          timestamptz not null default now(),
  constraint iqc_aliquot_comparisons_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_aliquot_comparisons_batch_sample_key unique (tenant_id, batch_id, eqa_sample_code),
  constraint iqc_aliquot_comparisons_code_check
    check (
      btrim(eqa_sample_code) = eqa_sample_code
      and eqa_sample_code <> ''
      and eqa_sample_code !~ '[[:cntrl:]|/\\]'
    ),
  constraint iqc_aliquot_comparisons_role_check
    check (sample_role in ('POSITIVE', 'NEGATIVE', 'MIXED')),
  constraint iqc_aliquot_comparisons_counts_check
    check (
      positive_tube_count >= 0 and positive_tube_count <= 500
      and negative_tube_count >= 0 and negative_tube_count <= 500
    ),
  constraint iqc_aliquot_comparisons_results_check
    check (
      btrim(provider_result) <> ''
      and btrim(retest_result) <> ''
      and provider_result !~* E'(^|[\r\n])P\\||PID\\|'
      and retest_result !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(notes, '') !~* E'(^|[\r\n])P\\||PID\\|'
    ),
  constraint iqc_aliquot_comparisons_batch_fkey
    foreign key (tenant_id, batch_id) references public.iqc_aliquot_batches (tenant_id, id)
    on delete restrict
);

create index idx_iqc_aliquot_comparisons_batch
  on public.iqc_aliquot_comparisons (tenant_id, batch_id, created_at asc);

select app.enable_tenant_rls('public.iqc_aliquot_comparisons'::regclass);
revoke delete on public.iqc_aliquot_comparisons from vietqora_api;

-- 52) iqc_aliquot_tubes (Ống/cup lưu tự sinh [eqa_sample_code]/D1..Dn & A1..An)
create table public.iqc_aliquot_tubes (
  id                     uuid           primary key default gen_random_uuid(),
  tenant_id              uuid           not null references public.tenants (id) on delete restrict,
  batch_id               uuid           not null,
  comparison_id          uuid,
  eqa_sample_code        varchar(64)    not null,
  control_type           varchar(16)    not null,
  seq_no                 int            not null,
  tube_code              varchar(96)    not null,
  volume_ul              numeric(10,2),
  storage_location       text,
  expiry_date            date,
  status                 varchar(16)    not null default 'AVAILABLE',
  used_at                timestamptz,
  used_by                uuid           references public.users (id) on delete restrict,
  used_in_qual_record_id uuid,
  status_note            text,
  created_at             timestamptz    not null default now(),
  updated_at             timestamptz    not null default now(),
  constraint iqc_aliquot_tubes_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_aliquot_tubes_tenant_code_key unique (tenant_id, tube_code),
  constraint iqc_aliquot_tubes_batch_seq_key
    unique (tenant_id, batch_id, eqa_sample_code, control_type, seq_no),
  constraint iqc_aliquot_tubes_control_type_check
    check (control_type in ('POSITIVE', 'NEGATIVE')),
  constraint iqc_aliquot_tubes_seq_no_check
    check (seq_no >= 1 and seq_no <= 10000),
  constraint iqc_aliquot_tubes_code_format_check
    check (
      btrim(eqa_sample_code) = eqa_sample_code
      and eqa_sample_code <> ''
      and eqa_sample_code !~ '[[:cntrl:]|/\\]'
      and tube_code = eqa_sample_code
          || '/'
          || (case when control_type = 'POSITIVE' then 'D' else 'A' end)
          || seq_no::text
    ),
  constraint iqc_aliquot_tubes_volume_check
    check (volume_ul is null or (volume_ul > 0 and volume_ul <= 1000000)),
  constraint iqc_aliquot_tubes_status_check
    check (status in ('AVAILABLE', 'USED', 'DISCARDED', 'EXPIRED')),
  constraint iqc_aliquot_tubes_used_state_check
    check (status <> 'USED' or used_at is not null),
  constraint iqc_aliquot_tubes_zero_pii_check
    check (
      coalesce(storage_location, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(status_note, '') !~* E'(^|[\r\n])P\\||PID\\|'
    ),
  constraint iqc_aliquot_tubes_batch_fkey
    foreign key (tenant_id, batch_id) references public.iqc_aliquot_batches (tenant_id, id)
    on delete restrict,
  constraint iqc_aliquot_tubes_comparison_fkey
    foreign key (tenant_id, comparison_id) references public.iqc_aliquot_comparisons (tenant_id, id)
    on delete restrict
);

create index idx_iqc_aliquot_tubes_status
  on public.iqc_aliquot_tubes (tenant_id, status, control_type, expiry_date);

create index idx_iqc_aliquot_tubes_batch
  on public.iqc_aliquot_tubes (tenant_id, batch_id, control_type, seq_no);

select app.enable_tenant_rls('public.iqc_aliquot_tubes'::regclass);
revoke delete on public.iqc_aliquot_tubes from vietqora_api;

create or replace function app.iqc_aliquot_tubes_guard_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op = 'DELETE' then
    raise exception 'Khong duoc xoa cung ong mau tach chiet IQC' using errcode = '42501';
  end if;

  if tg_op = 'UPDATE' then
    if new.id is distinct from old.id
       or new.tenant_id is distinct from old.tenant_id
       or new.batch_id is distinct from old.batch_id
       or new.comparison_id is distinct from old.comparison_id
       or new.eqa_sample_code is distinct from old.eqa_sample_code
       or new.control_type is distinct from old.control_type
       or new.seq_no is distinct from old.seq_no
       or new.tube_code is distinct from old.tube_code
       or new.created_at is distinct from old.created_at then
      raise exception 'Khong duoc sua dinh danh ong mau tach chiet bat bien' using errcode = '42501';
    end if;

    if old.status = 'USED' then
      if new.status is distinct from old.status
         or new.used_at is distinct from old.used_at
         or new.used_by is distinct from old.used_by
         or new.used_in_qual_record_id is distinct from old.used_in_qual_record_id then
        raise exception 'Ong mau tach chiet da su dung (USED), khong the hoan trang thai hoac doi lien ket'
          using errcode = '42501';
      end if;
    elsif old.status in ('DISCARDED', 'EXPIRED') and new.status in ('AVAILABLE', 'USED') then
      raise exception 'Ong mau da huy hoac het han, khong the chuyen sang %', new.status
        using errcode = '42501';
    end if;
  end if;

  return new;
end;
$$;

create trigger iqc_aliquot_tubes_guard_write
  before update or delete on public.iqc_aliquot_tubes
  for each row execute function app.iqc_aliquot_tubes_guard_write();

-- -----------------------------------------------------------------------------
-- 4) Nhóm bảng mới 2: Đánh giá IQC Định tính (Vạch C/T & tổng quát — Zero-PII)
-- -----------------------------------------------------------------------------

-- 53) iqc_qualitative_records (Phiếu đánh giá IQC Định tính — tuyệt đối 0 cột PII)
create table public.iqc_qualitative_records (
  id                       uuid        primary key default gen_random_uuid(),
  tenant_id                uuid        not null references public.tenants (id) on delete restrict,
  record_code              varchar(64) not null,
  performed_date           date        not null,
  performed_at             timestamptz not null default now(),
  department               varchar(64) not null default 'GENERAL',
  equipment_id             uuid,
  test_id                  uuid,
  qc_lot_id                uuid,
  reagent_name             text        not null,
  reagent_lot              varchar(64) not null,
  reagent_expiry_date      date        not null,
  control_source           text        not null,
  negative_control_code    varchar(96),
  negative_aliquot_tube_id uuid,
  positive_control_code    varchar(96),
  positive_aliquot_tube_id uuid,
  conclusion               varchar(16) not null,
  approval_status          varchar(16) not null default 'DRAFT',
  performed_by             uuid        not null references public.users (id) on delete restrict,
  reviewed_by              uuid        references public.users (id) on delete restrict,
  reviewed_at              timestamptz,
  review_note              text,
  notes                    text,
  capa_ticket_id           uuid,
  created_at               timestamptz not null default now(),
  updated_at               timestamptz not null default now(),
  constraint iqc_qual_records_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_qual_records_tenant_code_key unique (tenant_id, record_code),
  constraint iqc_qual_records_non_empty_check
    check (
      btrim(record_code) = record_code and record_code <> '' and record_code !~ '[[:cntrl:]]'
      and btrim(department) = department and department <> '' and department !~ '[[:cntrl:]]'
      and btrim(reagent_name) <> ''
      and btrim(reagent_lot) <> ''
      and btrim(control_source) <> ''
    ),
  constraint iqc_qual_records_distinct_tubes_check
    check (
      negative_aliquot_tube_id is null
      or positive_aliquot_tube_id is null
      or negative_aliquot_tube_id <> positive_aliquot_tube_id
    ),
  constraint iqc_qual_records_conclusion_check
    check (conclusion in ('PASS', 'FAIL')),
  constraint iqc_qual_records_approval_status_check
    check (approval_status in ('DRAFT', 'APPROVED')),
  constraint iqc_qual_records_approved_meta_check
    check (approval_status <> 'APPROVED' or (reviewed_by is not null and reviewed_at is not null)),
  constraint iqc_qual_records_zero_pii_check
    check (
      record_code !~* E'(^|[\r\n])P\\||PID\\|'
      and department !~* E'(^|[\r\n])P\\||PID\\|'
      and reagent_name !~* E'(^|[\r\n])P\\||PID\\|'
      and reagent_lot !~* E'(^|[\r\n])P\\||PID\\|'
      and control_source !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(negative_control_code, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(positive_control_code, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(review_note, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(notes, '') !~* E'(^|[\r\n])P\\||PID\\|'
    ),
  constraint iqc_qual_records_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint iqc_qual_records_test_fkey
    foreign key (tenant_id, test_id) references public.test_catalogs (tenant_id, id)
    on delete restrict,
  constraint iqc_qual_records_qc_lot_fkey
    foreign key (tenant_id, qc_lot_id) references public.qc_lots (tenant_id, id)
    on delete restrict,
  constraint iqc_qual_records_neg_tube_fkey
    foreign key (tenant_id, negative_aliquot_tube_id) references public.iqc_aliquot_tubes (tenant_id, id)
    on delete restrict,
  constraint iqc_qual_records_pos_tube_fkey
    foreign key (tenant_id, positive_aliquot_tube_id) references public.iqc_aliquot_tubes (tenant_id, id)
    on delete restrict,
  constraint iqc_qual_records_capa_fkey
    foreign key (tenant_id, capa_ticket_id) references public.capa_tickets (tenant_id, id)
    on delete restrict
);

create index idx_iqc_qual_records_tenant_date
  on public.iqc_qualitative_records (tenant_id, performed_date desc, created_at desc);

create index idx_iqc_qual_records_dept_status
  on public.iqc_qualitative_records (tenant_id, department, approval_status, conclusion);

select app.enable_tenant_rls('public.iqc_qualitative_records'::regclass);

alter table public.iqc_aliquot_tubes
  add constraint iqc_aliquot_tubes_qual_record_fkey
    foreign key (tenant_id, used_in_qual_record_id)
    references public.iqc_qualitative_records (tenant_id, id)
    on delete restrict;

-- Chống tạo trùng SKPH cho cùng 1 phiếu IQC Định tính (đồng bộ mẫu M17)
create unique index capa_iqc_qual_record_unique
  on public.capa_tickets (tenant_id, (part_a_json->>'iqc_qualitative_record_id'))
  where source_type = 'IQC' and nullif(part_a_json->>'iqc_qualitative_record_id', '') is not null;

create or replace function app.iqc_qualitative_records_guard_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_only_capa_link boolean;
  v_check_tenant   uuid;
  v_check_dept     varchar(64);
  v_check_ym       char(7);
begin
  v_check_tenant := coalesce(new.tenant_id, old.tenant_id);
  perform pg_advisory_xact_lock(hashtextextended('iqc:' || v_check_tenant::text, 0));

  -- Bảo vệ kỳ chốt sổ tháng: chặn INSERT/UPDATE/DELETE phiếu định tính thuộc tháng đã LOCKED
  if tg_op in ('INSERT', 'UPDATE') then
    v_check_dept := new.department;
    v_check_ym   := to_char(new.performed_date, 'YYYY-MM')::char(7);
    if exists (
      select 1 from public.iqc_month_locks m
      where m.tenant_id = v_check_tenant
        and m.department = v_check_dept
        and m.period_ym = v_check_ym
        and m.status = 'LOCKED'
    ) then
      raise exception 'Ky IQC da khoa' using errcode = 'P0001';
    end if;
  end if;

  if tg_op in ('UPDATE', 'DELETE') then
    v_check_dept := old.department;
    v_check_ym   := to_char(old.performed_date, 'YYYY-MM')::char(7);
    if exists (
      select 1 from public.iqc_month_locks m
      where m.tenant_id = v_check_tenant
        and m.department = v_check_dept
        and m.period_ym = v_check_ym
        and m.status = 'LOCKED'
    ) then
      raise exception 'Ky IQC da khoa' using errcode = 'P0001';
    end if;
  end if;

  if tg_op = 'INSERT' then
    return new;
  end if;

  if tg_op = 'DELETE' then
    if old.approval_status = 'APPROVED' then
      raise exception 'Phieu IQC dinh tinh da duyet, khong the xoa cung' using errcode = '42501';
    end if;
    return old;
  end if;

  if tg_op = 'UPDATE' then
    if new.id is distinct from old.id
       or new.tenant_id is distinct from old.tenant_id
       or new.record_code is distinct from old.record_code
       or new.performed_by is distinct from old.performed_by
       or new.created_at is distinct from old.created_at then
      raise exception 'Khong duoc sua dinh danh bat bien cua phieu IQC dinh tinh' using errcode = '42501';
    end if;

    if old.capa_ticket_id is not null and new.capa_ticket_id is distinct from old.capa_ticket_id then
      raise exception 'Khong duoc go hoac doi lien ket SKPH cua phieu IQC dinh tinh' using errcode = '42501';
    end if;

    if old.capa_ticket_id is not null and new.conclusion <> 'FAIL' then
      raise exception 'Phieu IQC dinh tinh da gan SKPH, khong the doi ket luan sang PASS' using errcode = '42501';
    end if;

    if (old.negative_aliquot_tube_id is not null
        and new.negative_aliquot_tube_id is distinct from old.negative_aliquot_tube_id)
       or (old.positive_aliquot_tube_id is not null
           and new.positive_aliquot_tube_id is distinct from old.positive_aliquot_tube_id) then
      raise exception 'Khong duoc doi ong mau tach chiet da gan vao phieu IQC dinh tinh' using errcode = '42501';
    end if;

    if old.approval_status = 'APPROVED' then
      v_only_capa_link := (to_jsonb(new) - 'capa_ticket_id' - 'updated_at')
        = (to_jsonb(old) - 'capa_ticket_id' - 'updated_at');

      if old.capa_ticket_id is null
         and new.capa_ticket_id is not null
         and old.conclusion = 'FAIL'
         and v_only_capa_link then
        return new;
      end if;

      raise exception 'Phieu IQC dinh tinh da duyet, khong the chinh sua' using errcode = '42501';
    end if;
  end if;

  return new;
end;
$$;

create trigger iqc_qualitative_records_guard_write
  before insert or update or delete on public.iqc_qualitative_records
  for each row execute function app.iqc_qualitative_records_guard_write();

-- 54) iqc_qualitative_readings (Chi tiết dòng đọc Vạch C/T & tổng quát)
create table public.iqc_qualitative_readings (
  id              uuid        primary key default gen_random_uuid(),
  tenant_id       uuid        not null references public.tenants (id) on delete restrict,
  record_id       uuid        not null,
  line_order      smallint    not null default 1,
  control_type    varchar(24) not null,
  control_code    varchar(96),
  control_line_c  varchar(24) not null,
  test_line_t     varchar(24) not null,
  observed_result varchar(48) not null,
  expected_result varchar(48),
  is_pass         boolean     not null,
  notes           text,
  created_at      timestamptz not null default now(),
  updated_at      timestamptz not null default now(),
  constraint iqc_qual_readings_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_qual_readings_record_order_key unique (tenant_id, record_id, line_order),
  constraint iqc_qual_readings_order_check
    check (line_order >= 1 and line_order <= 100),
  constraint iqc_qual_readings_control_type_check
    check (control_type in ('POSITIVE', 'NEGATIVE', 'INTERNAL_CONTROL', 'OTHER')),
  constraint iqc_qual_readings_line_c_check
    check (control_line_c in ('PRESENT', 'ABSENT', 'INVALID', 'NA')),
  constraint iqc_qual_readings_line_t_check
    check (test_line_t in ('POSITIVE', 'NEGATIVE', 'WEAK_POSITIVE', 'INVALID', 'NA')),
  constraint iqc_qual_readings_pass_lines_check
    check (not (is_pass and (control_line_c in ('ABSENT', 'INVALID') or test_line_t = 'INVALID'))),
  constraint iqc_qual_readings_result_check
    check (
      btrim(observed_result) <> ''
      and observed_result !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(expected_result, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(control_code, '') !~* E'(^|[\r\n])P\\||PID\\|'
      and coalesce(notes, '') !~* E'(^|[\r\n])P\\||PID\\|'
    ),
  constraint iqc_qual_readings_record_fkey
    foreign key (tenant_id, record_id) references public.iqc_qualitative_records (tenant_id, id)
    on delete restrict
);

create index idx_iqc_qual_readings_record
  on public.iqc_qualitative_readings (tenant_id, record_id, line_order asc);

select app.enable_tenant_rls('public.iqc_qualitative_readings'::regclass);

create or replace function app.iqc_qual_readings_guard_approved()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_status varchar(16);
begin
  if tg_op = 'UPDATE' then
    if new.id is distinct from old.id
       or new.tenant_id is distinct from old.tenant_id
       or new.record_id is distinct from old.record_id
       or new.created_at is distinct from old.created_at then
      raise exception 'Khong duoc doi dinh danh phieu cua dong doc ket qua IQC dinh tinh'
        using errcode = '42501';
    end if;
  end if;

  if tg_op in ('UPDATE', 'DELETE') then
    select r.approval_status into v_status
    from public.iqc_qualitative_records r
    where (r.tenant_id, r.id) = (old.tenant_id, old.record_id);

    if v_status = 'APPROVED' then
      raise exception 'Phieu IQC dinh tinh da duyet, khong the % dong doc ket qua', tg_op
        using errcode = '42501';
    end if;
  end if;

  if tg_op in ('INSERT', 'UPDATE') then
    select r.approval_status into v_status
    from public.iqc_qualitative_records r
    where (r.tenant_id, r.id) = (new.tenant_id, new.record_id);

    if v_status = 'APPROVED' then
      raise exception 'Phieu IQC dinh tinh da duyet, khong the % dong doc ket qua', tg_op
        using errcode = '42501';
    end if;
  end if;

  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger iqc_qual_readings_guard_approved
  before insert or update or delete on public.iqc_qualitative_readings
  for each row execute function app.iqc_qual_readings_guard_approved();

-- -----------------------------------------------------------------------------
-- 5) Thu hồi quyền EXECUTE trên toàn bộ hàm trigger app.* mới / cập nhật ở M18
-- -----------------------------------------------------------------------------
revoke all on function
  app.iqc_guard_month_lock_write(),
  app.iqc_guard_sigma_snapshot_write(),
  app.iqc_schedules_guard_write(),
  app.iqc_aliquot_tubes_guard_write(),
  app.iqc_qualitative_records_guard_write(),
  app.iqc_qual_readings_guard_approved()
from public, anon, authenticated, vietqora_api;
