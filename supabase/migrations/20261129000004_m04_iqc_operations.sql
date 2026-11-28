-- =============================================================================
-- VIETQORA — M04: IQC operations (5 bảng)
--   iqc_runs, iqc_measurements, iqc_violations, iqc_sigma_snapshots, iqc_schedules
-- =============================================================================

create table public.iqc_runs (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id        uuid        not null,
  run_date      date        not null,
  run_index     smallint    not null,
  entered_by    uuid references public.iam_users (id) on delete restrict,
  notes         text,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint iqc_runs_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint iqc_runs_run_index_check check (run_index >= 1),
  constraint iqc_runs_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_runs_lab_date_index_uk
  on public.iqc_runs (lab_id, run_date, run_index);

select app.enable_tenant_rls('public.iqc_runs'::regclass);

-- --------------------------- iqc_measurements -------------------------------
create table public.iqc_measurements (
  id                    uuid primary key default gen_random_uuid(),
  tenant_id             uuid        not null references public.saas_tenants (id) on delete restrict,
  run_id                uuid        not null,
  chain_id              uuid        not null,
  lot_id                uuid        not null,
  control_limit_id      uuid        not null,
  level_no              smallint    not null,
  measured_value        double precision not null,
  sdi                   double precision not null,
  is_excluded_from_stats boolean     not null default false,
  exclusion_reason      text,
  corrective_note       text,
  eval_status           varchar(24) not null default 'PENDING',
  engine_version        varchar(32),
  created_by            uuid references public.iam_users (id) on delete restrict,
  created_at_utc        timestamptz not null default now(),
  updated_at_utc        timestamptz not null default now(),
  deleted_at            timestamptz,
  constraint iqc_measurements_run_fkey
    foreign key (tenant_id, run_id) references public.iqc_runs (tenant_id, id) on delete restrict,
  constraint iqc_measurements_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id) on delete restrict,
  constraint iqc_measurements_lot_fkey
    foreign key (tenant_id, lot_id) references public.iqc_qc_lots (tenant_id, id) on delete restrict,
  constraint iqc_measurements_limit_fkey
    foreign key (tenant_id, control_limit_id)
    references public.iqc_control_limits (tenant_id, id) on delete restrict,
  constraint iqc_measurements_level_check check (level_no between 1 and 3),
  constraint iqc_measurements_exclusion_check
    check (not is_excluded_from_stats or exclusion_reason is not null),
  constraint iqc_measurements_eval_status_check
    check (eval_status in ('PENDING', 'PASS', 'WARNING', 'REJECTION')),
  constraint iqc_measurements_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_measurements_run_chain_level_uk
  on public.iqc_measurements (run_id, chain_id, level_no)
  where deleted_at is null;

create index iqc_measurements_chain_date_idx
  on public.iqc_measurements (tenant_id, chain_id, level_no, run_id);

create index iqc_measurements_chain_stats_idx
  on public.iqc_measurements (tenant_id, chain_id, is_excluded_from_stats);

select app.enable_tenant_rls('public.iqc_measurements'::regclass);

-- ----------------------------- iqc_violations -------------------------------
-- D-05: đủ 12 quy tắc chuẩn + 7T; scope WITHIN_LEVEL / ACROSS_LEVEL.
create table public.iqc_violations (
  id             uuid primary key default gen_random_uuid(),
  tenant_id      uuid        not null references public.saas_tenants (id) on delete restrict,
  measurement_id uuid        not null,
  rule_code      varchar(16) not null,
  severity       varchar(16) not null default 'REJECTION',
  scope          varchar(32) not null default 'WITHIN_LEVEL',
  details_json   jsonb       not null default '{}'::jsonb,
  detected_at_utc timestamptz not null default now(),
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint iqc_violations_measurement_fkey
    foreign key (tenant_id, measurement_id)
    references public.iqc_measurements (tenant_id, id) on delete restrict,
  constraint iqc_violations_rule_code_check
    check (rule_code in (
      '1_2s', '1_3s', '2_2s', 'R_4s', '2of3_2s', '3_1s', '4_1s',
      '6_x', '8_x', '9_x', '10_x', '12_x', '7T'
    )),
  constraint iqc_violations_severity_check
    check (severity in ('WARNING', 'REJECTION')),
  constraint iqc_violations_scope_check
    check (scope in ('WITHIN_LEVEL', 'ACROSS_LEVEL')),
  constraint iqc_violations_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_violations_measurement_rule_uk
  on public.iqc_violations (measurement_id, rule_code);

create index iqc_violations_severity_idx
  on public.iqc_violations (tenant_id, severity, detected_at_utc desc);

select app.enable_tenant_rls('public.iqc_violations'::regclass);

-- -------------------------- iqc_sigma_snapshots -----------------------------
create table public.iqc_sigma_snapshots (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id        uuid        not null,
  period_from   date        not null,
  period_to     date        not null,
  z_factor      numeric(6, 2),
  engine_version varchar(32),
  payload_json  jsonb       not null default '{}'::jsonb,
  created_by    uuid references public.iam_users (id) on delete restrict,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint iqc_sigma_snapshots_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint iqc_sigma_snapshots_period_check check (period_to >= period_from),
  constraint iqc_sigma_snapshots_tenant_id_id_key unique (tenant_id, id)
);

select app.enable_tenant_rls('public.iqc_sigma_snapshots'::regclass);

-- ----------------------------- iqc_schedules --------------------------------
create table public.iqc_schedules (
  id                uuid primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.saas_tenants (id) on delete restrict,
  chain_id          uuid        not null,
  frequency         varchar(16) not null,
  shift_code        varchar(32),
  hard_lock_enabled boolean     not null default false,
  next_due_utc      timestamptz,
  is_active         boolean     not null default true,
  created_at_utc    timestamptz not null default now(),
  updated_at_utc    timestamptz not null default now(),
  constraint iqc_schedules_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id) on delete restrict,
  constraint iqc_schedules_frequency_check
    check (frequency in ('SHIFT', 'DAILY', 'WEEKLY', 'MONTHLY')),
  constraint iqc_schedules_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_schedules_chain_freq_shift_uk
  on public.iqc_schedules (chain_id, frequency, coalesce(shift_code, ''));

select app.enable_tenant_rls('public.iqc_schedules'::regclass);

comment on column public.iqc_measurements.corrective_note is
  'Ghi chú khắc phục nhanh (D-01); hành động chính thức đi qua capa_incidents';
comment on column public.iqc_violations.rule_code is
  '12 quy tắc Westgard + 7T theo vietqora_shared::WestgardRule (D-05)';
