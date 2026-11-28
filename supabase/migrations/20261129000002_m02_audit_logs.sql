-- =============================================================================
-- VIETQORA — M02: audit & auth session log (2 bảng)
--   audit_events, sys_auth_sessions_log — cả hai INSERT-only (3 lớp).
-- =============================================================================

create table public.audit_events (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid        not null references public.saas_tenants (id) on delete restrict,
  actor_id      uuid references public.iam_users (id) on delete restrict,
  actor_is_super boolean    not null default false,
  entity_type   varchar(64) not null,
  entity_id     uuid,
  action        varchar(32) not null,
  before_json   jsonb,
  after_json    jsonb,
  reason        text,
  trace_id      varchar(64),
  created_at_utc timestamptz not null default now()
);

create index audit_events_tenant_time_idx
  on public.audit_events (tenant_id, entity_type, created_at_utc desc);

create index audit_events_tenant_entity_idx
  on public.audit_events (tenant_id, entity_id);

select app.enable_tenant_rls('public.audit_events'::regclass, true);

create table public.sys_auth_sessions_log (
  id            uuid primary key default gen_random_uuid(),
  tenant_id     uuid references public.saas_tenants (id) on delete restrict,
  user_id       uuid references public.iam_users (id) on delete restrict,
  account_tier  varchar(16),
  event_type    varchar(32) not null,
  actor_is_super boolean    not null default false,
  source_ip     inet,
  user_agent    text,
  detail_json   jsonb,
  created_at_utc timestamptz not null default now(),
  constraint sys_auth_sessions_log_account_tier_check
    check (account_tier is null or account_tier in ('ACC-001', 'ACC-002', 'ACC-003')),
  constraint sys_auth_sessions_log_event_type_check
    check (event_type in ('LOGIN_OK', 'LOGIN_FAIL', 'LOGOUT', 'LAB_SWITCH', 'ACCESS_DENIED'))
);

create index sys_auth_sessions_log_tenant_time_idx
  on public.sys_auth_sessions_log (tenant_id, created_at_utc desc);

revoke all on public.sys_auth_sessions_log from anon, authenticated, PUBLIC;
grant select, insert on public.sys_auth_sessions_log to vietqora_api;
alter table public.sys_auth_sessions_log enable row level security;
alter table public.sys_auth_sessions_log force row level security;

-- Dòng toàn cục (tenant_id IS NULL) chỉ Super nhìn thấy.
create policy sys_auth_sessions_log_select on public.sys_auth_sessions_log
  for select to vietqora_api
  using (app.is_super() or tenant_id = app.current_tenant_id());

create policy sys_auth_sessions_log_insert on public.sys_auth_sessions_log
  for insert to vietqora_api
  with check (
    app.is_super()
    or tenant_id is null
    or tenant_id = app.current_tenant_id()
  );

create trigger sys_auth_sessions_log_forbid_update_delete
  before update or delete on public.sys_auth_sessions_log
  for each row execute function app.forbid_update_delete();

comment on table public.audit_events is 'Sổ kiểm toán bất biến — INSERT-only, lưu tối thiểu 5 năm (Q-009)';
comment on table public.sys_auth_sessions_log is 'Lịch sử đăng nhập/phiên — INSERT-only; tenant_id NULL = toàn cục';
