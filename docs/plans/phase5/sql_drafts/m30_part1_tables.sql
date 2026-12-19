-- VIETQORA M30 draft: lifecycle/evidence and CH03..CH12 tables.
-- Apply as a new migration only; M00-M29 remain immutable.

alter table public.evidence_files
  add column if not exists retention_years integer,
  add column if not exists retention_expires_at date,
  add column if not exists disposition_method varchar(24),
  add constraint evidence_files_retention_check check
    (retention_years is null or retention_years in (2, 5, 10, -1)),
  add constraint evidence_files_disposition_check check
    (disposition_method is null or disposition_method in ('SHRED', 'DELETE', 'RETURN', 'TRANSFER', 'PERMANENT'));
alter table public.equipment add column if not exists group_subtype varchar(32);
alter table public.equipment add column if not exists exempt_calibration_from_year integer;
alter table public.inventory_items add column if not exists msds_file_id uuid;
alter table public.validation_dossiers add column if not exists target_type varchar(24);
alter table public.iso2429_cabinets
  add column if not exists self_assessment_rounds_json jsonb not null default '[]'::jsonb,
  add column if not exists strict_auditor_independence boolean not null default false,
  add column if not exists pinned_evidence_snapshot_json jsonb not null default '[]'::jsonb;

create table public.iso2429_evidence_items (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  cabinet_id uuid,
  criterion_code varchar(16) not null,
  chapter_no smallint not null check (chapter_no between 1 and 12),
  evidence_scope varchar(16) not null check (evidence_scope in ('MULTI_YEAR','ANNUAL')),
  fiscal_year integer,
  valid_from_year integer not null,
  valid_until_year integer,
  status varchar(16) not null default 'ACTIVE'
    check (status in ('ACTIVE','SUPERSEDED','ARCHIVED','MISSING')),
  source_kind varchar(16) not null check (source_kind in ('S3','SOP','LIVE_LINK')),
  evidence_file_id uuid,
  sop_document_id uuid,
  live_link_json jsonb,
  file_name_snapshot text not null default '',
  sha256 char(64) not null check (sha256 ~ '^[0-9a-f]{64}$'),
  created_by uuid not null references public.users(id) on delete restrict,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, cabinet_id)
    references public.iso2429_cabinets(tenant_id, id) on delete restrict,
  foreign key (tenant_id, evidence_file_id)
    references public.evidence_files(tenant_id, id) on delete restrict,
  foreign key (tenant_id, sop_document_id)
    references public.sop_documents(tenant_id, id) on delete restrict,
  check (valid_until_year is null or valid_until_year >= valid_from_year),
  check ((evidence_scope = 'ANNUAL' and cabinet_id is not null and fiscal_year is not null)
      or (evidence_scope = 'MULTI_YEAR' and cabinet_id is null)),
  check ((source_kind = 'S3' and evidence_file_id is not null)
      or (source_kind = 'SOP' and sop_document_id is not null)
      or (source_kind = 'LIVE_LINK' and live_link_json is not null)
      or status = 'MISSING')
);

create table public.personnel_profiles (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  user_id uuid,
  full_name_display text not null,
  joined_date date not null,
  left_date date,
  position_title text not null,
  department text not null,
  is_active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, user_id) references public.users(tenant_id, id) on delete restrict,
  check (left_date is null or left_date >= joined_date)
);

create table public.personnel_dossier_records (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  personnel_id uuid not null,
  fiscal_year integer,
  record_kind varchar(32) not null,
  evidence_scope varchar(16) not null check (evidence_scope in ('MULTI_YEAR','ANNUAL')),
  valid_from_year integer not null,
  valid_until_year integer,
  status varchar(16) not null default 'MISSING'
    check (status in ('MISSING','SUBMITTED','VERIFIED','EXPIRED','SUPERSEDED')),
  evidence_file_id uuid,
  sha256 char(64) check (sha256 is null or sha256 ~ '^[0-9a-f]{64}$'),
  verified_by uuid references public.users(id) on delete restrict,
  verified_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, personnel_id) references public.personnel_profiles(tenant_id, id) on delete restrict,
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id) on delete restrict,
  check (record_kind in ('DEGREE','LICENSE','APPOINTMENT','JOB_DESCRIPTION','PROBATION_ORIENTATION',
    'SIGN_AUTHORIZATION','SIGNATURE_SPECIMEN','FOUNDATION_TRAINING','HEALTH_CHECK',
    'COMPETENCE_ASSESSMENT','CME','VACCINATION_EXPOSURE')),
  check ((evidence_scope = 'ANNUAL' and fiscal_year is not null)
      or (evidence_scope = 'MULTI_YEAR' and fiscal_year is null))
);

create table public.satisfaction_surveys (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  fiscal_year integer not null,
  token_hash char(64) not null check (token_hash ~ '^[0-9a-f]{64}$'),
  status varchar(16) not null default 'OPEN' check (status in ('OPEN','CLOSED')),
  created_at timestamptz not null default now(),
  unique (tenant_id, id), unique (tenant_id, fiscal_year)
);

create table public.satisfaction_responses (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  survey_id uuid not null,
  respondent_token char(64) not null check (respondent_token ~ '^[0-9a-f]{64}$'),
  answers_json jsonb not null default '{}'::jsonb,
  submitted_at timestamptz not null default now(),
  unique (tenant_id, id), unique (tenant_id, survey_id, respondent_token),
  foreign key (tenant_id, survey_id) references public.satisfaction_surveys(tenant_id, id) on delete restrict,
  check (answers_json::text !~* E'(^|[^a-z])(P|PID)\\|'),
  check (answers_json::text !~* E'[0-9]{10,}')
);

create table public.external_referral_labs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  code varchar(64) not null,
  display_name text not null,
  contact_json jsonb not null default '{}'::jsonb,
  is_active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id), unique (tenant_id, code)
);

create table public.inventory_item_regulatory_docs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  inventory_item_id uuid not null,
  evidence_file_id uuid,
  doc_kind varchar(16) not null check (doc_kind in ('LICENSE','CO','CQ')),
  expires_at date,
  sha256 char(64) not null check (sha256 ~ '^[0-9a-f]{64}$'),
  created_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, inventory_item_id) references public.inventory_items(tenant_id, id) on delete restrict,
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id) on delete restrict
);

create table public.sample_rejection_logs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  fiscal_year integer not null,
  rejected_at timestamptz not null,
  reason_code varchar(64) not null,
  sample_code_hash char(64) not null check (sample_code_hash ~ '^[0-9a-f]{64}$'),
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id) on delete restrict,
  check (reason_code !~* E'(^|[^a-z])(P|PID)\\|'),
  check (reason_code !~ E'[0-9]{10,}')
);

create table public.critical_value_logs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  fiscal_year integer not null,
  reported_at timestamptz not null,
  analyte_code varchar(64) not null,
  result_band varchar(32) not null,
  notification_channel varchar(32) not null,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id) on delete restrict,
  check (analyte_code !~* E'(^|[^a-z])(P|PID)\\|'),
  check (result_band !~ E'[0-9]{10,}')
);

create table public.data_transmission_audit_logs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  fiscal_year integer not null,
  source_system varchar(32) not null,
  target_system varchar(32) not null,
  checked_at timestamptz not null,
  outcome varchar(16) not null check (outcome in ('PASS','FAIL','PARTIAL')),
  findings_json jsonb not null default '[]'::jsonb,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id)
);

create table public.risk_register_items (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  risk_code varchar(64) not null,
  description text not null,
  probability smallint not null check (probability between 1 and 5),
  severity smallint not null check (severity between 1 and 5),
  review_year integer not null,
  status varchar(16) not null default 'OPEN' check (status in ('OPEN','MITIGATED','ACCEPTED','CLOSED')),
  owner_user_id uuid references public.users(id) on delete restrict,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id), unique (tenant_id, risk_code),
  foreign key (tenant_id, owner_user_id) references public.users(tenant_id, id) on delete restrict
);

create table public.custom_quality_indicators (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  indicator_code varchar(64) not null,
  title text not null,
  formula_json jsonb not null,
  unit varchar(24) not null,
  is_active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id), unique (tenant_id, indicator_code)
);

create table public.improvement_projects (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  fiscal_year integer not null,
  project_code varchar(64) not null,
  title text not null,
  pdca_stage varchar(16) not null check (pdca_stage in ('PLAN','DO','CHECK','ACT')),
  owner_user_id uuid references public.users(id) on delete restrict,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id), unique (tenant_id, project_code),
  foreign key (tenant_id, owner_user_id) references public.users(tenant_id, id) on delete restrict,
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id) on delete restrict
);

create table public.env_monitoring_logs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  fiscal_year integer not null,
  location_code varchar(64) not null,
  measured_at timestamptz not null,
  temperature_c numeric(6,2),
  humidity_pct numeric(6,2),
  min_temperature_c numeric(6,2),
  max_temperature_c numeric(6,2),
  min_humidity_pct numeric(6,2),
  max_humidity_pct numeric(6,2),
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id) on delete restrict,
  check (humidity_pct is null or humidity_pct between 0 and 100)
);

create table public.safety_equipment_checks (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  fiscal_year integer not null,
  equipment_type varchar(32) not null,
  checked_at timestamptz not null,
  outcome varchar(16) not null check (outcome in ('PASS','FAIL','NA')),
  notes text,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, evidence_file_id) references public.evidence_files(tenant_id, id) on delete restrict
);

alter table public.inventory_items
  add constraint inventory_items_msds_file_fkey foreign key (tenant_id, msds_file_id)
  references public.evidence_files(tenant_id, id) on delete restrict;
