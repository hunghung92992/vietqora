-- =============================================================================
-- VIETQORA v3.0-RS — M05: Nội kiểm IQC, Hard-Lock & Chốt sổ Tháng (5 bảng)
-- =============================================================================
-- Bảng (MOD-003):
--   18. iqc_runs
--   19. iqc_violations
--   20. iqc_schedules
--   21. iqc_sigma_snapshots
--   22. iqc_month_locks
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 18) iqc_runs (Điểm chạy nội kiểm — hợp nhất chạy & đo đạc, hỗ trợ 1-3 mức)
-- -----------------------------------------------------------------------------
create table public.iqc_runs (
  id               uuid             primary key default gen_random_uuid(),
  tenant_id        uuid             not null references public.tenants (id) on delete restrict,
  equipment_id     uuid             not null,
  test_id          uuid             not null,
  qc_lot_id        uuid             not null,
  chain_id         uuid             not null,
  control_limit_id uuid             not null,
  level_no         smallint         not null,
  value            double precision,
  qual_value       text,
  z_score          double precision,
  westgard_rules   text[]           not null default '{}'::text[],
  status           varchar(16)      not null default 'PENDING',
  is_excluded      boolean          not null default false,
  exclude_reason   text,
  corrective_note  text,
  is_hard_locked   boolean          not null default false,
  source           varchar(16)      not null default 'MANUAL',
  measured_at      timestamptz      not null default now(),
  month_locked_at  timestamptz,
  actor_id         uuid             references public.users (id) on delete restrict,
  created_at       timestamptz      not null default now(),
  updated_at       timestamptz      not null default now(),
  constraint iqc_runs_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_runs_level_no_check
    check (level_no between 1 and 3),
  constraint iqc_runs_value_or_qual_check
    check (value is not null or qual_value is not null),
  constraint iqc_runs_status_check
    check (status in ('PASS', 'WARNING', 'REJECT', 'PENDING')),
  constraint iqc_runs_source_check
    check (source in ('MANUAL', 'EXCEL', 'LIS', 'EDGE')),
  constraint iqc_runs_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint iqc_runs_test_fkey
    foreign key (tenant_id, test_id) references public.test_catalogs (tenant_id, id)
    on delete restrict,
  constraint iqc_runs_qc_lot_fkey
    foreign key (tenant_id, qc_lot_id) references public.qc_lots (tenant_id, id)
    on delete restrict,
  constraint iqc_runs_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id)
    on delete restrict,
  constraint iqc_runs_control_limit_fkey
    foreign key (tenant_id, control_limit_id) references public.iqc_control_limits (tenant_id, id)
    on delete restrict
);

create index idx_iqc_runs_chain_measured
  on public.iqc_runs (tenant_id, chain_id, measured_at desc);

select app.enable_tenant_rls('public.iqc_runs'::regclass);

-- Chặn sửa/xóa điểm IQC thuộc tháng đã chốt (chỉ mở ngược bằng REOPEN_LOCKED_PERIOD)
create or replace function app.iqc_runs_guard_month_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.month_locked_at is not null then
    if tg_op = 'UPDATE'
       and new.month_locked_at is null
       and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Diem IQC thuoc ky thang da khoa (month_locked_at IS NOT NULL), khong the %', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger iqc_runs_guard_month_locked
  before update or delete on public.iqc_runs
  for each row execute function app.iqc_runs_guard_month_locked();

-- Mốc hiệu lực CLSI C24 bất biến sau khi đã có điểm iqc_runs tham chiếu
create or replace function app.iqc_control_limits_guard_in_use()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if exists (
    select 1
    from public.iqc_runs r
    where r.tenant_id = old.tenant_id
      and r.control_limit_id = old.id
  ) then
    if tg_op = 'DELETE'
       or new.target_mean is distinct from old.target_mean
       or new.target_sd is distinct from old.target_sd
       or new.effective_from is distinct from old.effective_from then
      raise exception 'Moc gioi han kiem soat CLSI C24 da co diem IQC gan vao, khong the sua/xoa'
        using errcode = '42501';
    end if;
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger iqc_control_limits_guard_in_use
  before update or delete on public.iqc_control_limits
  for each row execute function app.iqc_control_limits_guard_in_use();

-- -----------------------------------------------------------------------------
-- 19) iqc_violations (Vi phạm 12 luật Westgard + 7T)
-- -----------------------------------------------------------------------------
create table public.iqc_violations (
  id             uuid        primary key default gen_random_uuid(),
  tenant_id      uuid        not null references public.tenants (id) on delete restrict,
  run_id         uuid        not null,
  chain_id       uuid        not null,
  rule_code      varchar(16) not null,
  severity       varchar(16) not null,
  scope          varchar(16) not null default 'WITHIN_LEVEL',
  resolved_at    timestamptz,
  capa_ticket_id uuid,
  created_at     timestamptz not null default now(),
  updated_at     timestamptz not null default now(),
  constraint iqc_violations_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_violations_rule_code_check
    check (rule_code in (
      '1-2s', '1-3s', '2-2s', 'R-4s', '4-1s', '10x',
      '8x', '9x', '12x', '3-1s', '6x', '2of3-2s', '7T'
    )),
  constraint iqc_violations_severity_check
    check (severity in ('WARNING', 'REJECT')),
  constraint iqc_violations_scope_check
    check (scope in ('WITHIN_LEVEL', 'ACROSS_LEVEL')),
  constraint iqc_violations_run_fkey
    foreign key (tenant_id, run_id) references public.iqc_runs (tenant_id, id)
    on delete restrict,
  constraint iqc_violations_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id)
    on delete restrict
);

create index idx_iqc_violations_run
  on public.iqc_violations (tenant_id, run_id);

select app.enable_tenant_rls('public.iqc_violations'::regclass);

-- -----------------------------------------------------------------------------
-- 20) iqc_schedules (Lịch chạy IQC & Cơ chế Hard-Lock)
-- -----------------------------------------------------------------------------
create table public.iqc_schedules (
  id                      uuid        primary key default gen_random_uuid(),
  tenant_id               uuid        not null references public.tenants (id) on delete restrict,
  equipment_id            uuid        not null,
  chain_id                uuid        not null,
  shift_rule              jsonb       not null default '{}'::jsonb,
  grace_minutes           int         not null default 30,
  hard_lock_enabled       boolean     not null default false,
  hard_lock_active        boolean     not null default false,
  emergency_unlocked_by   uuid        references public.users (id) on delete restrict,
  emergency_unlock_reason text,
  emergency_unlocked_at   timestamptz,
  created_at              timestamptz not null default now(),
  updated_at              timestamptz not null default now(),
  constraint iqc_schedules_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_schedules_grace_minutes_check
    check (grace_minutes >= 0),
  constraint iqc_schedules_equipment_fkey
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id)
    on delete restrict,
  constraint iqc_schedules_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.iqc_schedules'::regclass);

-- -----------------------------------------------------------------------------
-- 21) iqc_sigma_snapshots (Báo cáo Six Sigma & CUSUM tháng + luồng ký 3 bước)
-- -----------------------------------------------------------------------------
create table public.iqc_sigma_snapshots (
  id              uuid             primary key default gen_random_uuid(),
  tenant_id       uuid             not null references public.tenants (id) on delete restrict,
  chain_id        uuid             not null,
  period_ym       char(7)          not null,
  n_points        int              not null default 0,
  mean_val        double precision,
  sd_val          double precision,
  cv_pct          double precision,
  bias_pct        double precision,
  te_pct          double precision,
  sigma_val       double precision,
  cusum_json      jsonb,
  approval_status varchar(16)      not null default 'OPEN',
  qa_checked_by   uuid             references public.users (id) on delete restrict,
  approved_by     uuid             references public.users (id) on delete restrict,
  locked_at       timestamptz,
  created_at      timestamptz      not null default now(),
  updated_at      timestamptz      not null default now(),
  constraint iqc_sigma_snapshots_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_sigma_snapshots_tenant_chain_period_key unique (tenant_id, chain_id, period_ym),
  constraint iqc_sigma_snapshots_period_check
    check (period_ym ~ '^\d{4}-(0[1-9]|1[0-2])$'),
  constraint iqc_sigma_snapshots_status_check
    check (approval_status in ('OPEN', 'QA_CHECKED', 'LOCKED')),
  constraint iqc_sigma_snapshots_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.iqc_sigma_snapshots'::regclass);

-- -----------------------------------------------------------------------------
-- 22) iqc_month_locks (Chốt sổ IQC tháng bất biến kèm SHA-256)
-- -----------------------------------------------------------------------------
create table public.iqc_month_locks (
  id             uuid        primary key default gen_random_uuid(),
  tenant_id      uuid        not null references public.tenants (id) on delete restrict,
  department     varchar(64) not null,
  period_ym      char(7)     not null,
  status         varchar(16) not null default 'OPEN',
  locked_by      uuid        references public.users (id) on delete restrict,
  locked_at      timestamptz,
  reopened_by    uuid        references public.users (id) on delete restrict,
  reopen_reason  text,
  integrity_hash char(64),
  created_at     timestamptz not null default now(),
  updated_at     timestamptz not null default now(),
  constraint iqc_month_locks_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_month_locks_tenant_dept_period_key unique (tenant_id, department, period_ym),
  constraint iqc_month_locks_period_check
    check (period_ym ~ '^\d{4}-(0[1-9]|1[0-2])$'),
  constraint iqc_month_locks_status_check
    check (status in ('OPEN', 'LOCKED', 'REOPENED')),
  constraint iqc_month_locks_hash_check
    check (integrity_hash is null or integrity_hash ~ '^[0-9a-f]{64}$')
);

select app.enable_tenant_rls('public.iqc_month_locks'::regclass);
