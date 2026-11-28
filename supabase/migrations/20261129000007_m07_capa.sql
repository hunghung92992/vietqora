-- =============================================================================
-- VIETQORA — M07: CAPA (2 bảng)
--   capa_incidents, capa_actions — 5 nguồn (D-06), khóa cứng + SHA-256.
-- =============================================================================

create table public.capa_incidents (
  id               uuid primary key default gen_random_uuid(),
  tenant_id        uuid        not null references public.saas_tenants (id) on delete restrict,
  lab_id           uuid        not null,
  incident_code    varchar(32) not null,
  source_type      varchar(24) not null,
  -- Liên kết lỏng tới IQC/EQA/AUDIT/EQUIPMENT theo ADR-016 (không FK).
  source_ref_id    uuid,
  risk_level       varchar(16) not null default 'MEDIUM',
  summary          text        not null,
  rca_5m_json      jsonb       not null default '{}'::jsonb,
  effectiveness_note text,
  status           varchar(24) not null default 'OPEN',
  approved_by      uuid references public.iam_users (id) on delete restrict,
  locked_at_utc    timestamptz,
  locked_hash      char(64),
  created_at_utc   timestamptz not null default now(),
  updated_at_utc   timestamptz not null default now(),
  deleted_at       timestamptz,
  constraint capa_incidents_lab_fkey
    foreign key (tenant_id, lab_id) references public.iqc_labs (tenant_id, id) on delete restrict,
  -- D-06: thêm EQUIPMENT (5 nguồn).
  constraint capa_incidents_source_type_check
    check (source_type in ('IQC', 'EQA', 'AUDIT_2429', 'EQUIPMENT', 'MANUAL')),
  constraint capa_incidents_risk_level_check
    check (risk_level in ('LOW', 'MEDIUM', 'HIGH', 'CRITICAL')),
  constraint capa_incidents_status_check
    check (status in ('OPEN', 'IN_PROGRESS', 'PENDING_VERIFICATION', 'LOCKED')),
  constraint capa_incidents_locked_hash_check
    check (locked_hash is null or char_length(locked_hash) = 64),
  constraint capa_incidents_tenant_id_id_key unique (tenant_id, id),
  constraint capa_incidents_code_uk unique (tenant_id, incident_code)
);

select app.enable_tenant_rls('public.capa_incidents'::regclass);

-- ------------------------------ capa_actions --------------------------------
create table public.capa_actions (
  id                    uuid primary key default gen_random_uuid(),
  tenant_id             uuid        not null references public.saas_tenants (id) on delete restrict,
  incident_id           uuid        not null,
  action_type           varchar(24) not null,
  description           text        not null,
  owner_user_id         uuid references public.iam_users (id) on delete restrict,
  due_date              date,
  completed_at_utc      timestamptz,
  attachment_keys_json  jsonb       not null default '[]'::jsonb,
  status                varchar(24) not null default 'OPEN',
  created_at_utc        timestamptz not null default now(),
  updated_at_utc        timestamptz not null default now(),
  constraint capa_actions_incident_fkey
    foreign key (tenant_id, incident_id) references public.capa_incidents (tenant_id, id) on delete restrict,
  constraint capa_actions_type_check
    check (action_type in ('CORRECTION', 'CORRECTIVE_ACTION')),
  constraint capa_actions_status_check
    check (status in ('OPEN', 'IN_PROGRESS', 'DONE', 'CANCELLED')),
  constraint capa_actions_tenant_id_id_key unique (tenant_id, id)
);

select app.enable_tenant_rls('public.capa_actions'::regclass);

-- -----------------------------------------------------------------------------
-- Khóa cứng: không sửa/xóa hồ sơ LOCKED, kể cả dữ liệu con.
-- -----------------------------------------------------------------------------
create or replace function app.capa_guard_locked()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_incident uuid;
begin
  if tg_table_name = 'capa_incidents' then
    if tg_op <> 'INSERT' and old.status = 'LOCKED' then
      raise exception 'Ho so CAPA da LOCKED, khong the % (NFR-013)', lower(tg_op)
        using errcode = '55000';
    end if;
    if tg_op = 'DELETE' then
      return old;
    end if;
    return new;
  end if;

  if tg_op = 'DELETE' then
    v_incident := old.incident_id;
  else
    v_incident := new.incident_id;
  end if;

  if exists (
    select 1
    from public.capa_incidents i
    where i.id = v_incident and i.status = 'LOCKED'
  ) then
    raise exception 'Ho so CAPA da LOCKED, khong the % hanh dong con (NFR-013)', lower(tg_op)
      using errcode = '55000';
  end if;

  if tg_op = 'DELETE' then
    return old;
  end if;
  return new;
end;
$$;

create trigger capa_incidents_guard_locked
  before update or delete on public.capa_incidents
  for each row execute function app.capa_guard_locked();

create trigger capa_actions_guard_locked
  before insert or update or delete on public.capa_actions
  for each row execute function app.capa_guard_locked();
