-- =============================================================================
-- VIETQORA — M03: IQC master data (9 bảng)
--   iqc_labs, iqc_analytes, iqc_instruments, iqc_methods, iqc_qc_materials,
--   iqc_qc_lots, iqc_chains, iqc_westgard_configs, iqc_control_limits
-- =============================================================================

-- ------------------------------- iqc_labs -----------------------------------
create table public.iqc_labs (
  id                  uuid primary key default gen_random_uuid(),
  tenant_id           uuid        not null references public.saas_tenants (id) on delete restrict,
  name                varchar(120) not null,
  is_demo_readonly    boolean     not null default false,
  westgard_scope_mode varchar(32) not null default 'WITHIN_LEVEL',
  reset_on_lot_change boolean     not null default true,
  settings_json       jsonb       not null default '{}'::jsonb,
  created_at_utc      timestamptz not null default now(),
  updated_at_utc      timestamptz not null default now(),
  deleted_at          timestamptz,
  constraint iqc_labs_westgard_scope_mode_check
    check (westgard_scope_mode in ('WITHIN_LEVEL', 'ACROSS_LEVEL', 'BOTH')),
  constraint iqc_labs_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_labs_tenant_name_uk
  on public.iqc_labs (tenant_id, name)
  where deleted_at is null;

select app.enable_tenant_rls('public.iqc_labs'::regclass);

-- ----------------------------- iqc_analytes ---------------------------------
create table public.iqc_analytes (
  id                uuid primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id            uuid        not null,
  code              varchar(40) not null,
  name              varchar(120) not null,
  unit              varchar(32),
  tea_pct           numeric(8, 4),
  allowable_bias_pct numeric(8, 4),
  allowable_cv_pct  numeric(8, 4),
  quality_source    varchar(120),
  notes             text,
  is_active         boolean     not null default true,
  created_at_utc    timestamptz not null default now(),
  updated_at_utc    timestamptz not null default now(),
  deleted_at        timestamptz,
  constraint iqc_analytes_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint iqc_analytes_tolerance_check
    check (
      (tea_pct is null or tea_pct > 0)
      and (allowable_cv_pct is null or allowable_cv_pct > 0)
      and (allowable_bias_pct is null or allowable_bias_pct >= 0)
    ),
  constraint iqc_analytes_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_analytes_lab_code_uk
  on public.iqc_analytes (lab_id, code)
  where deleted_at is null;

select app.enable_tenant_rls('public.iqc_analytes'::regclass);

-- ---------------------------- iqc_instruments -------------------------------
create table public.iqc_instruments (
  id           uuid primary key default gen_random_uuid(),
  tenant_id    uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id       uuid        not null,
  code         varchar(40) not null,
  name         varchar(120) not null,
  manufacturer varchar(120),
  is_active    boolean     not null default true,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  deleted_at   timestamptz,
  constraint iqc_instruments_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint iqc_instruments_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_instruments_lab_code_uk
  on public.iqc_instruments (lab_id, code)
  where deleted_at is null;

select app.enable_tenant_rls('public.iqc_instruments'::regclass);

-- ------------------------------ iqc_methods ---------------------------------
create table public.iqc_methods (
  id           uuid primary key default gen_random_uuid(),
  tenant_id    uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id       uuid        not null,
  name         varchar(120) not null,
  principle    varchar(160),
  is_active    boolean     not null default true,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  deleted_at   timestamptz,
  constraint iqc_methods_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint iqc_methods_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_methods_lab_name_uk
  on public.iqc_methods (lab_id, name)
  where deleted_at is null;

select app.enable_tenant_rls('public.iqc_methods'::regclass);

-- --------------------------- iqc_qc_materials -------------------------------
create table public.iqc_qc_materials (
  id           uuid primary key default gen_random_uuid(),
  tenant_id    uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id       uuid        not null,
  name         varchar(160) not null,
  manufacturer varchar(120),
  levels_count smallint    not null default 1,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  deleted_at   timestamptz,
  constraint iqc_qc_materials_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint iqc_qc_materials_levels_check
    check (levels_count between 1 and 3),
  constraint iqc_qc_materials_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_qc_materials_lab_name_uk
  on public.iqc_qc_materials (lab_id, name)
  where deleted_at is null;

select app.enable_tenant_rls('public.iqc_qc_materials'::regclass);

-- ----------------------------- iqc_qc_lots ----------------------------------
create table public.iqc_qc_lots (
  id                uuid primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.saas_tenants (id) on delete restrict,
  qc_material_id    uuid        not null,
  lot_code          varchar(64) not null,
  opened_date       date,
  closed_expiry_date date       not null,
  open_expiry_date  date,
  status            varchar(20) not null default 'AVAILABLE',
  created_at_utc    timestamptz not null default now(),
  updated_at_utc    timestamptz not null default now(),
  deleted_at        timestamptz,
  constraint iqc_qc_lots_material_fkey
    foreign key (tenant_id, qc_material_id)
    references public.iqc_qc_materials (tenant_id, id) on delete restrict,
  constraint iqc_qc_lots_status_check
    check (status in ('AVAILABLE', 'OPENED', 'EXPIRED', 'DEPLETED')),
  constraint iqc_qc_lots_expiry_check
    check (opened_date is null or closed_expiry_date >= opened_date),
  constraint iqc_qc_lots_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_qc_lots_material_lot_uk
  on public.iqc_qc_lots (tenant_id, qc_material_id, lot_code)
  where deleted_at is null;

select app.enable_tenant_rls('public.iqc_qc_lots'::regclass);

-- ------------------------------ iqc_chains ----------------------------------
create table public.iqc_chains (
  id             uuid primary key default gen_random_uuid(),
  tenant_id      uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id         uuid        not null,
  analyte_id     uuid        not null,
  instrument_id  uuid        not null,
  method_id      uuid        not null,
  qc_material_id uuid        not null,
  display_color  varchar(16),
  is_active      boolean     not null default true,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  deleted_at     timestamptz,
  constraint iqc_chains_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint iqc_chains_analyte_fkey
    foreign key (tenant_id, analyte_id) references public.iqc_analytes (tenant_id, id) on delete restrict,
  constraint iqc_chains_instrument_fkey
    foreign key (tenant_id, instrument_id) references public.iqc_instruments (tenant_id, id) on delete restrict,
  constraint iqc_chains_method_fkey
    foreign key (tenant_id, method_id) references public.iqc_methods (tenant_id, id) on delete restrict,
  constraint iqc_chains_material_fkey
    foreign key (tenant_id, qc_material_id)
    references public.iqc_qc_materials (tenant_id, id) on delete restrict,
  constraint iqc_chains_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_chains_unique_uk
  on public.iqc_chains (lab_id, analyte_id, instrument_id, method_id, qc_material_id)
  where deleted_at is null;

select app.enable_tenant_rls('public.iqc_chains'::regclass);

-- -------------------------- iqc_westgard_configs ----------------------------
create table public.iqc_westgard_configs (
  id                  uuid primary key default gen_random_uuid(),
  tenant_id           uuid        not null references public.saas_tenants (id) on delete restrict,
  chain_id            uuid        not null,
  rules_json          jsonb       not null default '{}'::jsonb,
  westgard_scope_mode varchar(32) not null default 'WITHIN_LEVEL',
  is_active           boolean     not null default true,
  created_at_utc      timestamptz not null default now(),
  updated_at_utc      timestamptz not null default now(),
  constraint iqc_westgard_configs_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id) on delete restrict,
  constraint iqc_westgard_configs_scope_check
    check (westgard_scope_mode in ('WITHIN_LEVEL', 'ACROSS_LEVEL', 'BOTH')),
  constraint iqc_westgard_configs_tenant_id_id_key unique (tenant_id, id),
  constraint iqc_westgard_configs_chain_uk unique (tenant_id, chain_id)
);

select app.enable_tenant_rls('public.iqc_westgard_configs'::regclass);

-- --------------------------- iqc_control_limits -----------------------------
create table public.iqc_control_limits (
  id               uuid primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.saas_tenants (id) on delete restrict,
  chain_id         uuid        not null,
  lot_id           uuid        not null,
  level_no         smallint    not null,
  target_value     double precision,
  mfg_mean         double precision,
  mfg_range_text   varchar(80),
  mean             double precision not null,
  sd               double precision not null,
  effective_from   date        not null,
  effective_to     date,
  is_new_lot       boolean     not null default false,
  status           varchar(20) not null default 'EFFECTIVE',
  reason           text,
  superseded_by_id uuid,
  created_by       uuid references public.iam_users (id) on delete restrict,
  created_at_utc   timestamptz not null default now(),
  updated_at_utc   timestamptz not null default now(),
  constraint iqc_control_limits_chain_fkey
    foreign key (tenant_id, chain_id) references public.iqc_chains (tenant_id, id) on delete restrict,
  constraint iqc_control_limits_lot_fkey
    foreign key (tenant_id, lot_id) references public.iqc_qc_lots (tenant_id, id) on delete restrict,
  constraint iqc_control_limits_superseded_fkey
    foreign key (tenant_id, superseded_by_id)
    references public.iqc_control_limits (tenant_id, id) on delete restrict,
  constraint iqc_control_limits_level_check check (level_no between 1 and 3),
  constraint iqc_control_limits_sd_check check (sd > 0),
  constraint iqc_control_limits_effective_check
    check (effective_to is null or effective_to >= effective_from),
  constraint iqc_control_limits_status_check
    check (status in ('DRAFT', 'EFFECTIVE', 'SUPERSEDED')),
  constraint iqc_control_limits_tenant_id_id_key unique (tenant_id, id)
);

create unique index iqc_control_limits_effective_uk
  on public.iqc_control_limits (chain_id, lot_id, level_no, effective_from)
  where status = 'EFFECTIVE';

create index iqc_control_limits_lookup_idx
  on public.iqc_control_limits (tenant_id, chain_id, lot_id, level_no, effective_from desc);

select app.enable_tenant_rls('public.iqc_control_limits'::regclass);

comment on column public.iqc_westgard_configs.rules_json is
  'Cấu hình 12 quy tắc Westgard + 7T dạng JSONB (D-01)';
comment on column public.iqc_control_limits.status is
  'EFFECTIVE / SUPERSEDED / DRAFT — phiên bản hóa khoảng kiểm soát';
