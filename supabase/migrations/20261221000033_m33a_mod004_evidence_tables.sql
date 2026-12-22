-- VIETQORA v3.0-RS — M33: MOD-004 evidence lifecycle and CH03..CH12 records.
-- M00-M32 are immutable. This migration adds exactly 15 public tables.

alter table public.evidence_files
  add column retention_years integer,
  add column retention_expires_at date,
  add column disposition_method varchar(24),
  add constraint evidence_files_retention_years_check
    check (retention_years is null or retention_years in (2, 5, 10, -1)),
  add constraint evidence_files_disposition_method_check
    check (disposition_method is null or disposition_method in ('SHRED', 'DELETE', 'RETURN', 'TRANSFER', 'PERMANENT'));

alter table public.equipment
  add column group_subtype varchar(32),
  add column exempt_calibration_from_year integer;

alter table public.inventory_items
  add column msds_file_id uuid,
  add constraint inventory_items_msds_file_fkey
    foreign key (tenant_id, msds_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict;

alter table public.iso2429_cabinets
  add column self_assessment_rounds_json jsonb not null default '[]'::jsonb,
  add column strict_auditor_independence boolean not null default false,
  add column pinned_evidence_snapshot_json jsonb not null default '[]'::jsonb;

create table public.iso2429_evidence_items (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  cabinet_id uuid,
  criterion_code varchar(16) not null,
  chapter_no smallint not null,
  evidence_scope varchar(16) not null default 'MULTI_YEAR',
  fiscal_year integer,
  valid_from_year integer not null,
  valid_until_year integer,
  status varchar(16) not null default 'ACTIVE',
  source_kind varchar(16) not null,
  evidence_file_id uuid,
  sop_document_id uuid,
  live_link_json jsonb,
  file_name_snapshot text not null default '',
  sha256 char(64) not null,
  created_by uuid not null references public.users (id) on delete restrict,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint iso2429_evidence_items_tenant_id_id_key unique (tenant_id, id),
  constraint iso2429_evidence_items_chapter_check check (chapter_no between 1 and 12),
  constraint iso2429_evidence_items_scope_check check (evidence_scope in ('MULTI_YEAR', 'ANNUAL')),
  constraint iso2429_evidence_items_status_check check (status in ('ACTIVE', 'SUPERSEDED', 'ARCHIVED', 'MISSING')),
  constraint iso2429_evidence_items_source_kind_check check (source_kind in ('S3', 'SOP', 'LIVE_LINK')),
  constraint iso2429_evidence_items_sha256_check check (sha256 ~ '^[0-9a-f]{64}$'),
  constraint iso2429_evidence_items_valid_year_check check (valid_until_year is null or valid_until_year >= valid_from_year),
  constraint iso2429_evidence_items_scope_year_check check (
    (evidence_scope = 'ANNUAL' and cabinet_id is not null and fiscal_year is not null and fiscal_year = valid_from_year)
    or (evidence_scope = 'MULTI_YEAR' and cabinet_id is null and fiscal_year is null)
  ),
  constraint iso2429_evidence_items_source_link_check check (
    (source_kind = 'S3' and evidence_file_id is not null and sop_document_id is null and live_link_json is null)
    or (source_kind = 'SOP' and evidence_file_id is null and sop_document_id is not null and live_link_json is null)
    or (source_kind = 'LIVE_LINK' and evidence_file_id is null and sop_document_id is null and live_link_json is not null)
    or status = 'MISSING'
  ),
  constraint iso2429_evidence_items_cabinet_fkey
    foreign key (tenant_id, cabinet_id) references public.iso2429_cabinets (tenant_id, id) on delete restrict,
  constraint iso2429_evidence_items_file_fkey
    foreign key (tenant_id, evidence_file_id) references public.evidence_files (tenant_id, id) on delete restrict,
  constraint iso2429_evidence_items_sop_fkey
    foreign key (tenant_id, sop_document_id) references public.sop_documents (tenant_id, id) on delete restrict
);
create index iso2429_evidence_items_lookup_idx
  on public.iso2429_evidence_items (tenant_id, cabinet_id, chapter_no, criterion_code, status);

create table public.personnel_profiles (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  user_id uuid,
  full_name_display text not null,
  joined_date date not null,
  left_date date,
  position_title text not null,
  department text not null,
  is_active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint personnel_profiles_tenant_id_id_key unique (tenant_id, id),
  constraint personnel_profiles_user_fkey foreign key (tenant_id, user_id)
    references public.users (tenant_id, id) on delete restrict,
  constraint personnel_profiles_dates_check check (left_date is null or left_date >= joined_date)
);

create table public.personnel_dossier_records (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  personnel_id uuid not null,
  fiscal_year integer,
  record_kind varchar(32) not null,
  evidence_scope varchar(16) not null,
  valid_from_year integer not null,
  valid_until_year integer,
  status varchar(16) not null default 'MISSING',
  evidence_file_id uuid,
  sha256 char(64),
  verified_by uuid,
  verified_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint personnel_dossier_records_tenant_id_id_key unique (tenant_id, id),
  constraint personnel_dossier_records_personnel_fkey foreign key (tenant_id, personnel_id)
    references public.personnel_profiles (tenant_id, id) on delete restrict,
  constraint personnel_dossier_records_file_fkey foreign key (tenant_id, evidence_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict,
  constraint personnel_dossier_records_verified_by_fkey foreign key (tenant_id, verified_by)
    references public.users (tenant_id, id) on delete restrict,
  constraint personnel_dossier_records_kind_check check (record_kind in (
    'DEGREE', 'LICENSE', 'APPOINTMENT', 'JOB_DESCRIPTION', 'PROBATION_ORIENTATION',
    'SIGN_AUTHORIZATION', 'SIGNATURE_SPECIMEN', 'FOUNDATION_TRAINING',
    'HEALTH_CHECK', 'COMPETENCE_ASSESSMENT', 'CME', 'VACCINATION_EXPOSURE'
  )),
  constraint personnel_dossier_records_scope_check check (evidence_scope in ('MULTI_YEAR', 'ANNUAL')),
  constraint personnel_dossier_records_scope_year_check check (
    (evidence_scope = 'ANNUAL' and fiscal_year is not null and fiscal_year = valid_from_year)
    or (evidence_scope = 'MULTI_YEAR' and fiscal_year is null)
  ),
  constraint personnel_dossier_records_status_check check (status in ('MISSING', 'SUBMITTED', 'VERIFIED', 'EXPIRED', 'SUPERSEDED')),
  constraint personnel_dossier_records_sha256_check check (sha256 is null or sha256 ~ '^[0-9a-f]{64}$'),
  constraint personnel_dossier_records_valid_year_check check (valid_until_year is null or valid_until_year >= valid_from_year)
);

create table public.satisfaction_surveys (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  fiscal_year integer not null,
  token_hash char(64) not null,
  status varchar(16) not null default 'OPEN',
  created_at timestamptz not null default now(),
  constraint satisfaction_surveys_tenant_id_id_key unique (tenant_id, id),
  constraint satisfaction_surveys_tenant_year_key unique (tenant_id, fiscal_year),
  constraint satisfaction_surveys_token_hash_check check (token_hash ~ '^[0-9a-f]{64}$'),
  constraint satisfaction_surveys_status_check check (status in ('OPEN', 'CLOSED'))
);

create table public.satisfaction_responses (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  survey_id uuid not null,
  respondent_token char(64) not null,
  answers_json jsonb not null default '{}'::jsonb,
  submitted_at timestamptz not null default now(),
  constraint satisfaction_responses_tenant_id_id_key unique (tenant_id, id),
  constraint satisfaction_responses_unique_token_key unique (tenant_id, survey_id, respondent_token),
  constraint satisfaction_responses_survey_fkey foreign key (tenant_id, survey_id)
    references public.satisfaction_surveys (tenant_id, id) on delete restrict,
  constraint satisfaction_responses_token_hash_check check (respondent_token ~ '^[0-9a-f]{64}$'),
  constraint satisfaction_responses_answers_zero_pii_check check (answers_json::text !~* '(^|[^a-z])(p|pid)[|]'),
  constraint satisfaction_responses_digits_zero_pii_check check (answers_json::text !~ '[0-9]{10,}')
);

create table public.external_referral_labs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  code varchar(64) not null,
  display_name text not null,
  contact_json jsonb not null default '{}'::jsonb,
  is_active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint external_referral_labs_tenant_id_id_key unique (tenant_id, id),
  constraint external_referral_labs_tenant_code_key unique (tenant_id, code)
);

create table public.inventory_item_regulatory_docs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  inventory_item_id uuid not null,
  evidence_file_id uuid,
  doc_kind varchar(16) not null,
  expires_at date,
  sha256 char(64) not null,
  created_at timestamptz not null default now(),
  constraint inventory_item_regulatory_docs_tenant_id_id_key unique (tenant_id, id),
  constraint inventory_item_regulatory_docs_kind_check check (doc_kind in ('LICENSE', 'CO', 'CQ')),
  constraint inventory_item_regulatory_docs_sha256_check check (sha256 ~ '^[0-9a-f]{64}$'),
  constraint inventory_item_regulatory_docs_item_fkey foreign key (tenant_id, inventory_item_id)
    references public.inventory_items (tenant_id, id) on delete restrict,
  constraint inventory_item_regulatory_docs_file_fkey foreign key (tenant_id, evidence_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict
);

create table public.sample_rejection_logs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  fiscal_year integer not null,
  rejected_at timestamptz not null,
  reason_code varchar(64) not null,
  sample_code_hash char(64) not null,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  constraint sample_rejection_logs_tenant_id_id_key unique (tenant_id, id),
  constraint sample_rejection_logs_sample_hash_check check (sample_code_hash ~ '^[0-9a-f]{64}$'),
  constraint sample_rejection_logs_reason_zero_pii_check check (reason_code !~* '(^|[^a-z])(p|pid)[|]'),
  constraint sample_rejection_logs_digits_zero_pii_check check (reason_code !~ '[0-9]{10,}'),
  constraint sample_rejection_logs_file_fkey foreign key (tenant_id, evidence_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict
);

create table public.critical_value_logs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  fiscal_year integer not null,
  reported_at timestamptz not null,
  analyte_code varchar(64) not null,
  result_band varchar(32) not null,
  notification_channel varchar(32) not null,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  constraint critical_value_logs_tenant_id_id_key unique (tenant_id, id),
  constraint critical_value_logs_analyte_zero_pii_check check (analyte_code !~* '(^|[^a-z])(p|pid)[|]'),
  constraint critical_value_logs_digits_zero_pii_check check (result_band !~ '[0-9]{10,}'),
  constraint critical_value_logs_file_fkey foreign key (tenant_id, evidence_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict
);

create table public.data_transmission_audit_logs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  fiscal_year integer not null,
  source_system varchar(32) not null,
  target_system varchar(32) not null,
  checked_at timestamptz not null,
  outcome varchar(16) not null,
  findings_json jsonb not null default '[]'::jsonb,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  constraint data_transmission_audit_logs_tenant_id_id_key unique (tenant_id, id),
  constraint data_transmission_audit_logs_outcome_check check (outcome in ('PASS', 'FAIL', 'PARTIAL')),
  constraint data_transmission_audit_logs_file_fkey foreign key (tenant_id, evidence_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict
);

create table public.risk_register_items (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  risk_code varchar(64) not null,
  description text not null,
  probability smallint not null,
  severity smallint not null,
  review_year integer not null,
  status varchar(16) not null default 'OPEN',
  owner_user_id uuid,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint risk_register_items_tenant_id_id_key unique (tenant_id, id),
  constraint risk_register_items_tenant_code_key unique (tenant_id, risk_code),
  constraint risk_register_items_probability_check check (probability between 1 and 5),
  constraint risk_register_items_severity_check check (severity between 1 and 5),
  constraint risk_register_items_status_check check (status in ('OPEN', 'MITIGATED', 'ACCEPTED', 'CLOSED')),
  constraint risk_register_items_owner_fkey foreign key (tenant_id, owner_user_id)
    references public.users (tenant_id, id) on delete restrict
);

create table public.custom_quality_indicators (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  indicator_code varchar(64) not null,
  title text not null,
  formula_json jsonb not null,
  unit varchar(24) not null,
  is_active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint custom_quality_indicators_tenant_id_id_key unique (tenant_id, id),
  constraint custom_quality_indicators_tenant_code_key unique (tenant_id, indicator_code)
);

create table public.improvement_projects (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  fiscal_year integer not null,
  project_code varchar(64) not null,
  title text not null,
  pdca_stage varchar(16) not null,
  owner_user_id uuid,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint improvement_projects_tenant_id_id_key unique (tenant_id, id),
  constraint improvement_projects_tenant_code_key unique (tenant_id, project_code),
  constraint improvement_projects_pdca_stage_check check (pdca_stage in ('PLAN', 'DO', 'CHECK', 'ACT')),
  constraint improvement_projects_owner_fkey foreign key (tenant_id, owner_user_id)
    references public.users (tenant_id, id) on delete restrict,
  constraint improvement_projects_file_fkey foreign key (tenant_id, evidence_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict
);

create table public.env_monitoring_logs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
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
  constraint env_monitoring_logs_tenant_id_id_key unique (tenant_id, id),
  constraint env_monitoring_logs_humidity_check check (humidity_pct is null or humidity_pct between 0 and 100),
  constraint env_monitoring_logs_file_fkey foreign key (tenant_id, evidence_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict
);

create table public.safety_equipment_checks (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  fiscal_year integer not null,
  equipment_type varchar(32) not null,
  checked_at timestamptz not null,
  outcome varchar(16) not null,
  notes text,
  evidence_file_id uuid,
  created_at timestamptz not null default now(),
  constraint safety_equipment_checks_tenant_id_id_key unique (tenant_id, id),
  constraint safety_equipment_checks_outcome_check check (outcome in ('PASS', 'FAIL', 'NA')),
  constraint safety_equipment_checks_file_fkey foreign key (tenant_id, evidence_file_id)
    references public.evidence_files (tenant_id, id) on delete restrict
);
