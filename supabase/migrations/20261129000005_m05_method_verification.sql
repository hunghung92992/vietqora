-- =============================================================================
-- VIETQORA — M05: Method verification (5 bảng, tên theo Data_Architecture/D-03)
--   mv_dossiers, mv_studies, mv_levels, mv_measurements, mv_calculation_runs
-- =============================================================================

create table public.mv_dossiers (
  id                uuid primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id            uuid        not null,
  title             varchar(160) not null,
  status            varchar(20) not null default 'DRAFT',
  verification_code varchar(32),
  locked_at_utc     timestamptz,
  locked_by         uuid references public.iam_users (id) on delete restrict,
  created_at_utc    timestamptz not null default now(),
  updated_at_utc    timestamptz not null default now(),
  deleted_at        timestamptz,
  constraint mv_dossiers_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint mv_dossiers_status_check check (status in ('DRAFT', 'LOCKED')),
  constraint mv_dossiers_tenant_id_id_key unique (tenant_id, id)
);

create unique index mv_dossiers_lab_title_uk
  on public.mv_dossiers (lab_id, title)
  where deleted_at is null;

create unique index mv_dossiers_verification_code_uk
  on public.mv_dossiers (verification_code)
  where verification_code is not null;

select app.enable_tenant_rls('public.mv_dossiers'::regclass);

-- ------------------------------ mv_studies ----------------------------------
create table public.mv_studies (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  dossier_id    uuid        not null,
  standard_code varchar(24) not null,
  analyte       varchar(120) not null,
  unit          varchar(32),
  instrument    varchar(120),
  reagent_lot   varchar(64),
  days_k        smallint    not null,
  reps_n        smallint    not null,
  alpha         numeric(4, 2) not null default 0.05,
  decimals      smallint    not null default 2,
  n_sample      smallint,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint mv_studies_dossier_fkey
    foreign key (tenant_id, dossier_id) references public.mv_dossiers (tenant_id, id) on delete restrict,
  constraint mv_studies_standard_check
    check (standard_code in ('EP15_A3', 'EP06', 'EP28', 'EP17', 'EP12', 'EP09', 'EP26', 'EP31')),
  constraint mv_studies_dimensions_check
    check (
      days_k between 2 and 20
      and reps_n between 2 and 20
      and alpha in (0.05, 0.01, 0.10)
      and decimals between 0 and 5
      and (n_sample is null or n_sample between 1 and 20)
    ),
  constraint mv_studies_tenant_id_id_key unique (tenant_id, id),
  constraint mv_studies_dossier_standard_uk unique (dossier_id, standard_code)
);

select app.enable_tenant_rls('public.mv_studies'::regclass);

-- ------------------------------- mv_levels ----------------------------------
create table public.mv_levels (
  id                    uuid primary key default gen_random_uuid(),
  tenant_id             uuid        not null references public.saas_tenants (id) on delete restrict,
  study_id              uuid        not null,
  level_order           smallint    not null,
  level_name            varchar(80) not null,
  claim_type            varchar(12) not null default 'CV_PCT',
  claim_repeatability   double precision,
  claim_within_lab      double precision,
  target_value          double precision,
  tv_scenario           varchar(8),
  tv_params_json        jsonb       not null default '{}'::jsonb,
  allowable_bias        double precision,
  allowable_bias_unit   varchar(16),
  created_at_utc        timestamptz not null default now(),
  updated_at_utc        timestamptz not null default now(),
  constraint mv_levels_study_fkey
    foreign key (tenant_id, study_id) references public.mv_studies (tenant_id, id) on delete restrict,
  constraint mv_levels_order_check check (level_order >= 1),
  constraint mv_levels_claim_type_check check (claim_type in ('CV_PCT', 'SD')),
  constraint mv_levels_claim_check
    check (
      (claim_repeatability is null or claim_repeatability > 0)
      and (claim_within_lab is null or claim_within_lab > 0)
    ),
  constraint mv_levels_tenant_id_id_key unique (tenant_id, id),
  constraint mv_levels_study_order_uk unique (study_id, level_order)
);

select app.enable_tenant_rls('public.mv_levels'::regclass);

-- ---------------------------- mv_measurements -------------------------------
create table public.mv_measurements (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  level_id      uuid        not null,
  day_index     smallint    not null,
  rep_index     smallint    not null,
  measured_value double precision not null,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint mv_measurements_level_fkey
    foreign key (tenant_id, level_id) references public.mv_levels (tenant_id, id) on delete restrict,
  constraint mv_measurements_indices_check
    check (day_index between 1 and 20 and rep_index between 1 and 20),
  constraint mv_measurements_tenant_id_id_key unique (tenant_id, id),
  constraint mv_measurements_level_index_uk unique (level_id, day_index, rep_index)
);

select app.enable_tenant_rls('public.mv_measurements'::regclass);

-- -------------------------- mv_calculation_runs -----------------------------
create table public.mv_calculation_runs (
  id                 uuid primary key default gen_random_uuid(),
  tenant_id          uuid        not null references public.saas_tenants (id) on delete restrict,
  study_id           uuid        not null,
  engine_version     varchar(32) not null,
  input_hash         char(64)    not null,
  result_json        jsonb       not null,
  is_locked_snapshot boolean     not null default false,
  created_by         uuid references public.iam_users (id) on delete restrict,
  created_at_utc     timestamptz not null default now(),
  constraint mv_calculation_runs_study_fkey
    foreign key (tenant_id, study_id) references public.mv_studies (tenant_id, id) on delete restrict,
  constraint mv_calculation_runs_hash_check check (char_length(input_hash) = 64),
  constraint mv_calculation_runs_tenant_id_id_key unique (tenant_id, id)
);

-- Snapshot tính toán: chỉ INSERT (NFR-013, D-03).
select app.enable_tenant_rls('public.mv_calculation_runs'::regclass, true);

-- -----------------------------------------------------------------------------
-- Trigger khóa: hồ sơ LOCKED thì cấm sửa/xóa cả hồ sơ lẫn dữ liệu con.
-- -----------------------------------------------------------------------------
create or replace function app.mv_guard_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_dossier uuid;
begin
  if tg_table_name = 'mv_dossiers' then
    if tg_op <> 'INSERT' and old.status = 'LOCKED' then
      raise exception 'Ho so MV da LOCKED, khong the % (NFR-013)', lower(tg_op)
        using errcode = '55000';
    end if;
    if tg_op = 'DELETE' then
      return old;
    end if;
    return new;
  end if;

  if tg_op = 'DELETE' then
    case tg_table_name
      when 'mv_studies' then
        v_dossier := old.dossier_id;
      when 'mv_levels' then
        select s.dossier_id into v_dossier
        from public.mv_studies s where s.id = old.study_id;
      when 'mv_measurements' then
        select s.dossier_id into v_dossier
        from public.mv_levels l
        join public.mv_studies s on s.id = l.study_id
        where l.id = old.level_id;
      when 'mv_calculation_runs' then
        select s.dossier_id into v_dossier
        from public.mv_studies s where s.id = old.study_id;
    end case;
  else
    case tg_table_name
      when 'mv_studies' then
        v_dossier := new.dossier_id;
      when 'mv_levels' then
        select s.dossier_id into v_dossier
        from public.mv_studies s where s.id = new.study_id;
      when 'mv_measurements' then
        select s.dossier_id into v_dossier
        from public.mv_levels l
        join public.mv_studies s on s.id = l.study_id
        where l.id = new.level_id;
      when 'mv_calculation_runs' then
        select s.dossier_id into v_dossier
        from public.mv_studies s where s.id = new.study_id;
    end case;
  end if;

  if v_dossier is not null and exists (
    select 1 from public.mv_dossiers d where d.id = v_dossier and d.status = 'LOCKED'
  ) then
    raise exception 'Ho so MV da LOCKED, khong the % du lieu con (NFR-013)', lower(tg_op)
      using errcode = '55000';
  end if;

  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger mv_dossiers_guard_locked
  before insert or update or delete on public.mv_dossiers
  for each row execute function app.mv_guard_locked();

create trigger mv_studies_guard_locked
  before insert or update or delete on public.mv_studies
  for each row execute function app.mv_guard_locked();

create trigger mv_levels_guard_locked
  before insert or update or delete on public.mv_levels
  for each row execute function app.mv_guard_locked();

create trigger mv_measurements_guard_locked
  before insert or update or delete on public.mv_measurements
  for each row execute function app.mv_guard_locked();

create trigger mv_calculation_runs_guard_locked
  before insert or update or delete on public.mv_calculation_runs
  for each row execute function app.mv_guard_locked();

comment on column public.mv_dossiers.verification_code is
  'Mã kiểm tra duy nhất — thay cho bảng mv_verification_codes (D-03)';
