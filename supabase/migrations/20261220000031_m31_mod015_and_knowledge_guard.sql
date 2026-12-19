-- VIETQORA M31: MOD-015 and knowledge guard hardening.

create or replace function app.knowledge_items_global_guard()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  perform pg_advisory_xact_lock(hashtextextended(
    'knowledge_global:' || coalesce(old.id, new.id)::text, 0));

  if tg_op = 'DELETE' then
    if old.tenant_id is not null and old.status = 'DRAFT' then
      return old;
    end if;
    raise exception 'Global or published knowledge items cannot be deleted, use status=ARCHIVED'
      using errcode = '42501';
  end if;

  if tg_op = 'UPDATE' and (old.tenant_id is null or new.tenant_id is null)
     and not app.is_super() then
    raise exception 'Updating global knowledge requires SUPER_ADMIN' using errcode = '42501';
  end if;

  return new;
end;
$$;

revoke all on function app.knowledge_items_global_guard() from public, anon, authenticated, vietqora_api;

drop trigger if exists knowledge_items_global_guard on public.knowledge_items;
create trigger knowledge_items_global_guard
before update or delete on public.knowledge_items
for each row execute function app.knowledge_items_global_guard();

create table public.alert_channel_settings (
  tenant_id uuid primary key references public.tenants(id) on delete restrict,
  email_enabled boolean not null default false,
  zalo_oa_enabled boolean not null default false,
  telegram_enabled boolean not null default false,
  email_endpoint text,
  zalo_oa_endpoint text,
  telegram_chat_id text,
  email_token_enc text,
  zalo_oa_token_enc text,
  telegram_token_enc text,
  quiet_hours_start_min smallint not null default 1320,
  quiet_hours_end_min smallint not null default 360,
  daily_digest_enabled boolean not null default true,
  daily_digest_time_min smallint not null default 450,
  delegations_json jsonb not null default '[]'::jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint alert_channel_settings_quiet_check
    check (quiet_hours_start_min between 0 and 1439
       and quiet_hours_end_min between 0 and 1439
       and daily_digest_time_min between 0 and 1439),
  constraint alert_channel_settings_pii_check
    check (delegations_json::text !~* '(PID\||(^|\n)P\||(^|[^0-9])[0-9]{12}([^0-9]|$)|(^|[^0-9])0[35789]([ .-]?[0-9]){8}([^0-9]|$))')
);
select app.enable_tenant_rls('public.alert_channel_settings'::regclass);
revoke all on public.alert_channel_settings from anon, authenticated, public;

create table public.quality_annual_plans (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  plan_year smallint not null,
  title text not null,
  items_json jsonb not null default '[]'::jsonb,
  status varchar(12) not null default 'DRAFT',
  approved_by uuid references public.users(id) on delete restrict,
  approved_at timestamptz,
  sha256 char(64),
  reopen_reason text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint quality_annual_plans_tenant_year_key unique (tenant_id, plan_year),
  constraint quality_annual_plans_tenant_id_id_key unique (tenant_id, id),
  constraint quality_annual_plans_status_check check (status in ('DRAFT','APPROVED','LOCKED')),
  constraint quality_annual_plans_year_check check (plan_year between 2000 and 2200),
  constraint quality_annual_plans_hash_check check (sha256 is null or sha256 ~ '^[0-9a-f]{64}$'),
  constraint quality_annual_plans_title_pii_check
    check (title !~* '(PID\||(^|\n)P\||(^|[^0-9])[0-9]{12}([^0-9]|$)|(^|[^0-9])0[35789]([ .-]?[0-9]){8}([^0-9]|$))')
);
select app.enable_tenant_rls('public.quality_annual_plans'::regclass);
revoke all on public.quality_annual_plans from anon, authenticated, public;
revoke delete on public.quality_annual_plans from vietqora_api;

create or replace function app.quality_annual_plans_guard_locked()
returns trigger language plpgsql security definer
set search_path = pg_catalog, public, app as $$
begin
  if old.status = 'LOCKED' then
    if tg_op = 'UPDATE' and new.status = 'DRAFT'
       and app.has_flag('REOPEN_LOCKED_PERIOD')
       and length(btrim(coalesce(new.reopen_reason, ''))) >= 10 then
      return new;
    end if;
    raise exception 'Quality annual plan is LOCKED and immutable' using errcode = '42501';
  end if;
  if tg_op = 'DELETE' then return old; end if;
  return new;
end;
$$;
revoke all on function app.quality_annual_plans_guard_locked() from public, anon, authenticated, vietqora_api;
create trigger quality_annual_plans_guard_locked
before update or delete on public.quality_annual_plans
for each row execute function app.quality_annual_plans_guard_locked();

create unique index idx_alerts_open_dedup
  on public.alerts (tenant_id, dedup_key)
  where resolved_at is null and dedup_key is not null;

alter table public.calendar_events
  add constraint calendar_events_assignee_same_tenant_fkey
    foreign key (tenant_id, assignee_id) references public.users(tenant_id, id) on delete restrict,
  add constraint calendar_events_delegated_same_tenant_fkey
    foreign key (tenant_id, delegated_to_id) references public.users(tenant_id, id) on delete restrict,
  add constraint calendar_events_title_pii_check
    check (title !~* '(PID\||(^|\n)P\||(^|[^0-9])[0-9]{12}([^0-9]|$)|(^|[^0-9])0[35789]([ .-]?[0-9]){8}([^0-9]|$))');

alter table public.shift_handovers
  add constraint shift_handovers_from_same_tenant_fkey
    foreign key (tenant_id, from_user_id) references public.users(tenant_id, id) on delete restrict,
  add constraint shift_handovers_to_same_tenant_fkey
    foreign key (tenant_id, to_user_id) references public.users(tenant_id, id) on delete restrict,
  add constraint shift_handovers_notes_pii_check
    check (coalesce(notes, '') !~* '(PID\||(^|\n)P\||(^|[^0-9])[0-9]{12}([^0-9]|$)|(^|[^0-9])0[35789]([ .-]?[0-9]){8}([^0-9]|$))');
revoke delete on public.alerts, public.shift_handovers from vietqora_api, anon, authenticated, public;
