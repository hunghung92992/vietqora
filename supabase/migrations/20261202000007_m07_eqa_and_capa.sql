-- =============================================================================
-- VIETQORA v3.0-RS — M07: Ngoại kiểm EQA & SKPH/CAPA (5 bảng)
-- =============================================================================
-- Bảng (MOD-011 & MOD-012):
--   27. eqa_programs
--   28. eqa_rounds      (khóa bất biến khi phase = 'LOCKED')
--   29. eqa_results     (khóa theo đợt cha LOCKED)
--   30. capa_tickets    (khóa bất biến khi closed_at IS NOT NULL)
--   31. capa_actions    (khóa theo phiếu cha đã đóng)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 27) eqa_programs (Chương trình ngoại kiểm đa trung tâm)
-- -----------------------------------------------------------------------------
create table public.eqa_programs (
  id                uuid        primary key default gen_random_uuid(),
  tenant_id         uuid        not null references public.tenants (id) on delete restrict,
  provider_name     text        not null,
  program_name      text        not null,
  department        varchar(64),
  stat_method       varchar(32) not null default 'ISO_13528',
  ocr_template_json jsonb,
  is_active         boolean     not null default true,
  created_at        timestamptz not null default now(),
  updated_at        timestamptz not null default now(),
  constraint eqa_programs_tenant_id_id_key unique (tenant_id, id)
);

select app.enable_tenant_rls('public.eqa_programs'::regclass);

-- -----------------------------------------------------------------------------
-- 28) eqa_rounds (Đợt ngoại kiểm 2 giai đoạn + Phiếu XN.QTQL.016-BM.01)
-- -----------------------------------------------------------------------------
create table public.eqa_rounds (
  id               uuid        primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.tenants (id) on delete restrict,
  program_id       uuid        not null,
  program_name     text        not null,
  round_code       varchar(64) not null,
  received_date    date,
  due_date         date        not null,
  phase            varchar(24) not null default 'PHASE_A_SUBMIT',
  results_json     jsonb       not null default '{}'::jsonb,
  review_form_json jsonb,
  qa_reviewed_by   uuid        references public.users (id) on delete restrict,
  approved_by      uuid        references public.users (id) on delete restrict,
  locked_at        timestamptz,
  integrity_hash   char(64),
  created_at       timestamptz not null default now(),
  updated_at       timestamptz not null default now(),
  constraint eqa_rounds_tenant_id_id_key unique (tenant_id, id),
  constraint eqa_rounds_phase_check
    check (phase in ('PHASE_A_SUBMIT', 'PHASE_B_EVAL', 'LOCKED')),
  constraint eqa_rounds_hash_check
    check (integrity_hash is null or integrity_hash ~ '^[0-9a-f]{64}$'),
  constraint eqa_rounds_program_fkey
    foreign key (tenant_id, program_id) references public.eqa_programs (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.eqa_rounds'::regclass);

create or replace function app.eqa_rounds_guard_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.phase = 'LOCKED' then
    if tg_op = 'UPDATE'
       and new.phase <> 'LOCKED'
       and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Dot ngoai kiem EQA da khoa bat bien (LOCKED), khong the %', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger eqa_rounds_guard_locked
  before update or delete on public.eqa_rounds
  for each row execute function app.eqa_rounds_guard_locked();

-- -----------------------------------------------------------------------------
-- 29) eqa_results (Kết quả từng chỉ tiêu EQA theo 2 tầng Peer Group)
-- -----------------------------------------------------------------------------
create table public.eqa_results (
  id         uuid             primary key default gen_random_uuid(),
  tenant_id  uuid             not null references public.tenants (id) on delete restrict,
  round_id   uuid             not null,
  test_id    uuid             not null,
  lab_value  double precision,
  peer_mean  double precision,
  peer_sd    double precision,
  z_score    double precision,
  sdi        double precision,
  bias_pct   double precision,
  en_score   double precision,
  verdict    varchar(24),
  peer_tier  varchar(24)      not null default 'SAME_INSTRUMENT',
  created_at timestamptz      not null default now(),
  updated_at timestamptz      not null default now(),
  constraint eqa_results_tenant_id_id_key unique (tenant_id, id),
  constraint eqa_results_peer_tier_check
    check (peer_tier in ('ALL_METHODS', 'SAME_INSTRUMENT')),
  constraint eqa_results_round_fkey
    foreign key (tenant_id, round_id) references public.eqa_rounds (tenant_id, id)
    on delete restrict,
  constraint eqa_results_test_fkey
    foreign key (tenant_id, test_id) references public.test_catalogs (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.eqa_results'::regclass);

create or replace function app.eqa_results_guard_round_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_tenant_id uuid := coalesce(new.tenant_id, old.tenant_id);
  v_round_id  uuid := coalesce(new.round_id, old.round_id);
begin
  if exists (
    select 1
    from public.eqa_rounds r
    where r.tenant_id = v_tenant_id
      and r.id = v_round_id
      and r.phase = 'LOCKED'
  ) then
    raise exception 'Dot EQA cha da khoa (LOCKED), khong the % ket qua EQA', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger eqa_results_guard_round_locked
  before insert or update or delete on public.eqa_results
  for each row execute function app.eqa_results_guard_round_locked();

-- -----------------------------------------------------------------------------
-- 30) capa_tickets (Sự cố & SKPH / CAPA — XN.QTQL.025-BM.01, Kanban 5 cột)
-- -----------------------------------------------------------------------------
create table public.capa_tickets (
  id                    uuid        primary key default gen_random_uuid(),
  tenant_id             uuid        not null references public.tenants (id) on delete restrict,
  ticket_code           varchar(32) not null,
  source_type           varchar(32) not null,
  source_ref_id         uuid,
  risk_level            varchar(16) not null default 'MEDIUM',
  status                varchar(24) not null default 'NEW',
  part_a_json           jsonb       not null default '{}'::jsonb,
  part_b_root_cause_json jsonb,
  effectiveness_status  varchar(20),
  followup_ticket_id    uuid,
  closed_at             timestamptz,
  integrity_hash        char(64),
  created_by            uuid        references public.users (id) on delete restrict,
  created_at            timestamptz not null default now(),
  updated_at            timestamptz not null default now(),
  constraint capa_tickets_tenant_id_id_key unique (tenant_id, id),
  constraint capa_tickets_tenant_code_key unique (tenant_id, ticket_code),
  constraint capa_tickets_source_type_check
    check (source_type in (
      'IQC', 'EQA', 'EQUIPMENT', 'INVENTORY',
      'ANALYTICAL', 'CLINICAL_2429', 'BIOSAFETY_OTHER'
    )),
  constraint capa_tickets_risk_level_check
    check (risk_level in ('LOW', 'MEDIUM', 'HIGH', 'CRITICAL')),
  constraint capa_tickets_status_check
    check (status in ('NEW', 'ANALYZING', 'IN_PROGRESS', 'VERIFYING', 'CLOSED')),
  constraint capa_tickets_effectiveness_check
    check (effectiveness_status is null or effectiveness_status in ('EFFECTIVE', 'INEFFECTIVE', 'PENDING')),
  constraint capa_tickets_hash_check
    check (integrity_hash is null or integrity_hash ~ '^[0-9a-f]{64}$'),
  constraint capa_tickets_followup_fkey
    foreign key (tenant_id, followup_ticket_id) references public.capa_tickets (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.capa_tickets'::regclass);

create or replace function app.capa_tickets_guard_closed()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if old.closed_at is not null then
    if tg_op = 'UPDATE'
       and new.closed_at is null
       and app.has_flag('REOPEN_LOCKED_PERIOD') then
      return new;
    end if;
    raise exception 'Phieu SKPH/CAPA da dong bat bien (closed_at IS NOT NULL), khong the %', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger capa_tickets_guard_closed
  before update or delete on public.capa_tickets
  for each row execute function app.capa_tickets_guard_closed();

-- Hoàn tất liên kết FK kép từ iqc_violations -> capa_tickets
alter table public.iqc_violations
  add constraint iqc_violations_capa_ticket_fkey
    foreign key (tenant_id, capa_ticket_id) references public.capa_tickets (tenant_id, id)
    on delete restrict;

-- -----------------------------------------------------------------------------
-- 31) capa_actions (Hành động Khắc phục tức thời / Khắc phục / Phòng ngừa)
-- -----------------------------------------------------------------------------
create table public.capa_actions (
  id           uuid        primary key default gen_random_uuid(),
  tenant_id    uuid        not null references public.tenants (id) on delete restrict,
  capa_id      uuid        not null,
  action_type  varchar(16) not null,
  description  text        not null,
  assignee_id  uuid        references public.users (id) on delete restrict,
  due_date     date,
  completed_at timestamptz,
  created_at   timestamptz not null default now(),
  updated_at   timestamptz not null default now(),
  constraint capa_actions_tenant_id_id_key unique (tenant_id, id),
  constraint capa_actions_type_check
    check (action_type in ('CORRECTION', 'CORRECTIVE', 'PREVENTIVE')),
  constraint capa_actions_ticket_fkey
    foreign key (tenant_id, capa_id) references public.capa_tickets (tenant_id, id)
    on delete restrict
);

select app.enable_tenant_rls('public.capa_actions'::regclass);

create or replace function app.capa_actions_guard_ticket_closed()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_tenant_id uuid := coalesce(new.tenant_id, old.tenant_id);
  v_capa_id   uuid := coalesce(new.capa_id, old.capa_id);
begin
  if exists (
    select 1
    from public.capa_tickets t
    where t.tenant_id = v_tenant_id
      and t.id = v_capa_id
      and t.closed_at is not null
  ) then
    raise exception 'Phieu CAPA cha da dong (closed_at IS NOT NULL), khong the % hanh dong', tg_op
      using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger capa_actions_guard_ticket_closed
  before insert or update or delete on public.capa_actions
  for each row execute function app.capa_actions_guard_ticket_closed();
