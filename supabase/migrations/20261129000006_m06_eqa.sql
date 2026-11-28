-- =============================================================================
-- VIETQORA — M06: EQA / ngoại kiểm ISO 13528 (3 bảng)
--   eqa_programs, eqa_rounds, eqa_results
-- =============================================================================

create table public.eqa_programs (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id        uuid        not null,
  provider_name varchar(120) not null,
  program_code  varchar(64) not null,
  program_name  varchar(160) not null,
  cycle_year    smallint    not null,
  is_deleted    boolean     not null default false,
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  deleted_at    timestamptz,
  constraint eqa_programs_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  constraint eqa_programs_cycle_year_check check (cycle_year between 2000 and 2100),
  constraint eqa_programs_tenant_id_id_key unique (tenant_id, id)
);

create unique index eqa_programs_identity_uk
  on public.eqa_programs (lab_id, provider_name, program_code, cycle_year)
  where is_deleted = false;

select app.enable_tenant_rls('public.eqa_programs'::regclass);

-- ------------------------------ eqa_rounds ----------------------------------
create table public.eqa_rounds (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  program_id    uuid        not null,
  round_code    varchar(64) not null,
  received_date date,
  due_date      date        not null,
  report_date   date,
  status        varchar(24) not null default 'OPEN',
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint eqa_rounds_program_fkey
    foreign key (tenant_id, program_id) references public.eqa_programs (tenant_id, id) on delete restrict,
  constraint eqa_rounds_status_check
    check (status in ('OPEN', 'SUBMITTED', 'EVALUATED')),
  constraint eqa_rounds_dates_check
    check (report_date is null or report_date >= due_date),
  constraint eqa_rounds_tenant_id_id_key unique (tenant_id, id),
  constraint eqa_rounds_program_round_uk unique (program_id, round_code)
);

select app.enable_tenant_rls('public.eqa_rounds'::regclass);

-- ------------------------------ eqa_results ---------------------------------
create table public.eqa_results (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  round_id      uuid        not null,
  analyte_code  varchar(40) not null,
  unit          varchar(32),
  lab_value     double precision,
  target_mean   double precision,
  target_sd     double precision not null,
  u_lab         double precision,
  u_ref         double precision,
  z_score       double precision,
  bias_pct      double precision,
  en_score      double precision,
  verdict       varchar(16) not null default 'PASS',
  created_at_utc timestamptz not null default now(),
  updated_at_utc timestamptz not null default now(),
  constraint eqa_results_round_fkey
    foreign key (tenant_id, round_id) references public.eqa_rounds (tenant_id, id) on delete restrict,
  constraint eqa_results_verdict_check
    check (verdict in ('PASS', 'WARNING', 'FAIL')),
  constraint eqa_results_stats_check
    check (
      target_sd > 0
      and (u_lab is null or u_lab >= 0)
      and (u_ref is null or u_ref >= 0)
    ),
  constraint eqa_results_tenant_id_id_key unique (tenant_id, id),
  constraint eqa_results_round_analyte_uk unique (round_id, analyte_code)
);

select app.enable_tenant_rls('public.eqa_results'::regclass);
