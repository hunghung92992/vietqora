-- VIETQORA v3.0-RS — M24: durable auth security state
-- M00-M23 are immutable. This migration adds only durable MFA/session/revocation state.

create table public.auth_mfa_challenges (
  jti uuid primary key,
  user_id uuid not null references public.users (id) on delete restrict,
  tenant_id uuid not null references public.tenants (id) on delete restrict,
  secret_hash text not null,
  attempts integer not null default 0,
  expires_at timestamptz not null,
  consumed_at timestamptz,
  created_at timestamptz not null default clock_timestamp(),
  constraint auth_mfa_challenges_attempts_check check (attempts >= 0 and attempts <= 5),
  constraint auth_mfa_challenges_expiry_check check (expires_at > created_at)
);

create index idx_auth_mfa_challenges_user_expiry
  on public.auth_mfa_challenges (user_id, expires_at);

create table public.auth_totp_replay (
  user_id uuid primary key references public.users (id) on delete restrict,
  last_step bigint not null,
  updated_at timestamptz not null default clock_timestamp(),
  constraint auth_totp_replay_step_check check (last_step >= 0)
);

create table public.auth_session_security (
  user_id uuid primary key references public.users (id) on delete restrict,
  screen_locked_at timestamptz,
  screen_lock_updated_at timestamptz,
  tokens_revoked_before timestamptz,
  updated_at timestamptz not null default clock_timestamp()
);

create index idx_auth_session_security_revoked
  on public.auth_session_security (user_id, tokens_revoked_before);

create table public.auth_revoked_tokens (
  token_hash char(64) primary key,
  user_id uuid not null references public.users (id) on delete restrict,
  expires_at timestamptz not null,
  revoked_at timestamptz not null default clock_timestamp()
);

create index idx_auth_revoked_tokens_user_expiry
  on public.auth_revoked_tokens (user_id, expires_at);

revoke all on public.auth_mfa_challenges, public.auth_totp_replay, public.auth_session_security, public.auth_revoked_tokens
  from anon, authenticated, public;
grant select, insert, update, delete on public.auth_mfa_challenges to vietqora_api;
grant select, insert, update on public.auth_totp_replay to vietqora_api;
grant select, insert, update on public.auth_session_security to vietqora_api;
grant select, insert, delete on public.auth_revoked_tokens to vietqora_api;

alter table public.auth_mfa_challenges enable row level security;
alter table public.auth_mfa_challenges force row level security;
alter table public.auth_totp_replay enable row level security;
alter table public.auth_totp_replay force row level security;
alter table public.auth_session_security enable row level security;
alter table public.auth_session_security force row level security;
alter table public.auth_revoked_tokens enable row level security;
alter table public.auth_revoked_tokens force row level security;

create policy auth_mfa_challenges_select on public.auth_mfa_challenges
  for select to vietqora_api using (user_id = app.current_user_id());
create policy auth_mfa_challenges_insert on public.auth_mfa_challenges
  for insert to vietqora_api with check (user_id = app.current_user_id());
create policy auth_mfa_challenges_update on public.auth_mfa_challenges
  for update to vietqora_api using (user_id = app.current_user_id())
  with check (user_id = app.current_user_id());
create policy auth_mfa_challenges_delete on public.auth_mfa_challenges
  for delete to vietqora_api using (user_id = app.current_user_id());

create policy auth_totp_replay_select on public.auth_totp_replay
  for select to vietqora_api using (user_id = app.current_user_id());
create policy auth_totp_replay_insert on public.auth_totp_replay
  for insert to vietqora_api with check (user_id = app.current_user_id());
create policy auth_totp_replay_update on public.auth_totp_replay
  for update to vietqora_api using (user_id = app.current_user_id())
  with check (user_id = app.current_user_id());

create policy auth_session_security_select on public.auth_session_security
  for select to vietqora_api using (user_id = app.current_user_id());
create policy auth_session_security_insert on public.auth_session_security
  for insert to vietqora_api with check (user_id = app.current_user_id());
create policy auth_session_security_update on public.auth_session_security
  for update to vietqora_api using (user_id = app.current_user_id())
  with check (user_id = app.current_user_id());

create policy auth_revoked_tokens_select on public.auth_revoked_tokens
  for select to vietqora_api using (user_id = app.current_user_id());
create policy auth_revoked_tokens_insert on public.auth_revoked_tokens
  for insert to vietqora_api with check (user_id = app.current_user_id());
create policy auth_revoked_tokens_delete on public.auth_revoked_tokens
  for delete to vietqora_api using (user_id = app.current_user_id());

create or replace function app.forbid_auth_security_delete()
returns trigger
language plpgsql
security invoker
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op = 'DELETE' and tg_table_name in ('auth_session_security', 'auth_totp_replay') then
    raise exception 'auth security rows in % are not deletable', tg_table_name;
  end if;
  return old;
end;
$$;

revoke all on function app.forbid_auth_security_delete() from public, anon, authenticated;

create trigger auth_session_security_forbid_delete
  before delete on public.auth_session_security
  for each row execute function app.forbid_auth_security_delete();

create trigger auth_totp_replay_forbid_delete
  before delete on public.auth_totp_replay
  for each row execute function app.forbid_auth_security_delete();

-- Atomic single-use challenge consumption and TOTP replay claim with advisory lock.
create or replace function app.consume_mfa_challenge(
  p_jti uuid,
  p_user_id uuid,
  p_now timestamptz,
  p_totp_step bigint
)
returns boolean
language plpgsql
security invoker
set search_path = pg_catalog, public, app
as $$
declare
  v_last bigint;
begin
  perform pg_advisory_xact_lock(hashtextextended('auth_totp:' || p_user_id::text, 0));

  select last_step into v_last
    from public.auth_totp_replay
    where user_id = p_user_id
    for update;
  if v_last is not null and p_totp_step <= v_last then
    return false;
  end if;

  update public.auth_mfa_challenges
     set consumed_at = p_now
   where jti = p_jti and user_id = p_user_id
     and consumed_at is null and expires_at > p_now and attempts < 5;
  if not found then
    return false;
  end if;

  insert into public.auth_totp_replay(user_id, last_step, updated_at)
  values (p_user_id, p_totp_step, p_now)
  on conflict (user_id) do update
    set last_step = excluded.last_step, updated_at = excluded.updated_at
    where public.auth_totp_replay.last_step < excluded.last_step;
  if not found then
    update public.auth_mfa_challenges
       set consumed_at = null
     where jti = p_jti and user_id = p_user_id and consumed_at = p_now;
    return false;
  end if;

  return true;
end;
$$;

revoke all on function app.consume_mfa_challenge(uuid, uuid, timestamptz, bigint)
  from public, anon, authenticated;
grant execute on function app.consume_mfa_challenge(uuid, uuid, timestamptz, bigint)
  to vietqora_api;

-- M24 pgTAP coverage is in 11_auth_security_m24.test.sql.
