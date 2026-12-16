-- VIETQORA M24 — durable authentication state & behavioral security guards
begin;
select plan(29);

-- 1-11: Schema, RLS & FORCE RLS coverage for all 4 M24 tables
select has_table('public', 'auth_mfa_challenges', 'M24 tạo bảng MFA challenge bền vững');
select has_table('public', 'auth_totp_replay', 'M24 tạo bảng TOTP replay bền vững');
select has_table('public', 'auth_session_security', 'M24 tạo bảng trạng thái phiên bền vững');
select has_table('public', 'auth_revoked_tokens', 'M24 tạo bảng thu hồi JWT theo phiên');
select ok((select relrowsecurity from pg_class where oid = 'public.auth_mfa_challenges'::regclass), 'MFA challenge bật RLS');
select ok((select relforcerowsecurity from pg_class where oid = 'public.auth_mfa_challenges'::regclass), 'MFA challenge bật FORCE RLS');
select ok((select relrowsecurity from pg_class where oid = 'public.auth_totp_replay'::regclass), 'TOTP replay bật RLS');
select ok((select relforcerowsecurity from pg_class where oid = 'public.auth_totp_replay'::regclass), 'TOTP replay bật FORCE RLS');
select ok((select relrowsecurity from pg_class where oid = 'public.auth_session_security'::regclass), 'Session security bật RLS');
select ok((select relforcerowsecurity from pg_class where oid = 'public.auth_session_security'::regclass), 'Session security bật FORCE RLS');
select ok((select relrowsecurity and relforcerowsecurity from pg_class where oid = 'public.auth_revoked_tokens'::regclass), 'Revoked tokens bật RLS + FORCE RLS');

-- 12-17: Grants, search_path, triggers & least-privilege
select is(
  (select count(*)::integer from information_schema.role_table_grants
    where table_schema = 'public'
      and table_name in ('auth_mfa_challenges','auth_totp_replay','auth_session_security','auth_revoked_tokens')
      and grantee in ('anon','authenticated')),
  0,
  'anon/authenticated không có quyền M24'
);
select ok(
  not has_table_privilege('vietqora_api', 'public.auth_totp_replay', 'DELETE'),
  'vietqora_api không có quyền DELETE trên auth_totp_replay'
);
select ok((select has_function_privilege('vietqora_api', 'app.consume_mfa_challenge(uuid,uuid,timestamptz,bigint)', 'EXECUTE')), 'vietqora_api được execute consume function');
select ok((select not has_function_privilege('anon', 'app.consume_mfa_challenge(uuid,uuid,timestamptz,bigint)', 'EXECUTE')), 'anon không execute consume function');
select ok((select proconfig @> array['search_path=pg_catalog, public, app'] from pg_proc where proname='consume_mfa_challenge' and pronamespace='app'::regnamespace), 'consume function cố định search_path');
select has_trigger('public', 'auth_session_security', 'auth_session_security_forbid_delete', 'Session security chặn DELETE');
select has_trigger('public', 'auth_totp_replay', 'auth_totp_replay_forbid_delete', 'TOTP replay chặn DELETE');

-- Chuẩn bị 2 user thật từ seed cho test hành vi
create temp table _m24_actors as
select id, tenant_id, row_number() over (order by id) as rn
from public.users
limit 2;

insert into public.auth_mfa_challenges (jti, user_id, tenant_id, secret_hash, expires_at)
select 'aaaaaaaa-0000-4000-8000-000000000001'::uuid, id, tenant_id, 'hash-1', clock_timestamp() + interval '5 minutes'
from _m24_actors where rn = 1;

insert into public.auth_mfa_challenges (jti, user_id, tenant_id, secret_hash, expires_at)
select 'aaaaaaaa-0000-4000-8000-000000000002'::uuid, id, tenant_id, 'hash-1', clock_timestamp() + interval '5 minutes'
from _m24_actors where rn = 1;

insert into public.auth_session_security (user_id, screen_locked_at, screen_lock_updated_at)
select id, clock_timestamp(), clock_timestamp() from _m24_actors where rn = 1;

insert into public.auth_revoked_tokens (token_hash, user_id, expires_at)
select repeat('a', 64), id, clock_timestamp() + interval '1 hour' from _m24_actors where rn = 1;

-- 18-21: Behavioral app.consume_mfa_challenge (first ok, same step replay false, downgrade false, next step ok)
select is(
  app.consume_mfa_challenge(
    'aaaaaaaa-0000-4000-8000-000000000001'::uuid,
    (select id from _m24_actors where rn = 1),
    clock_timestamp(),
    50000
  ),
  true,
  'consume_mfa_challenge lần đầu trả true'
);
select is(
  app.consume_mfa_challenge(
    'aaaaaaaa-0000-4000-8000-000000000002'::uuid,
    (select id from _m24_actors where rn = 1),
    clock_timestamp(),
    50000
  ),
  false,
  'consume_mfa_challenge cùng totp_step với jti mới trả false'
);
select is(
  app.consume_mfa_challenge(
    'aaaaaaaa-0000-4000-8000-000000000002'::uuid,
    (select id from _m24_actors where rn = 1),
    clock_timestamp(),
    49999
  ),
  false,
  'consume_mfa_challenge hạ cấp totp_step trả false'
);
select is(
  app.consume_mfa_challenge(
    'aaaaaaaa-0000-4000-8000-000000000002'::uuid,
    (select id from _m24_actors where rn = 1),
    clock_timestamp(),
    50001
  ),
  true,
  'consume_mfa_challenge bước tiếp theo trên jti mới (chưa bị cháy) trả true'
);

-- 22-23: Trigger blocks DELETE on auth_session_security & auth_totp_replay
select throws_ok(
  $$delete from public.auth_session_security where user_id = (select id from _m24_actors where rn = 1)$$,
  'auth security rows in auth_session_security are not deletable',
  'Trigger chặn DELETE trên auth_session_security'
);
select throws_ok(
  $$delete from public.auth_totp_replay where user_id = (select id from _m24_actors where rn = 1)$$,
  'auth security rows in auth_totp_replay are not deletable',
  'Trigger chặn DELETE trên auth_totp_replay'
);

-- 25-29: Least-privilege RLS isolation under SET LOCAL ROLE vietqora_api (even with is_super=true)
do $$
declare
  v_u2 uuid;
  v_t2 uuid;
  v_c1 integer;
  v_c2 integer;
  v_c3 integer;
  v_c4 integer;
begin
  select id, tenant_id into v_u2, v_t2 from _m24_actors where rn = 2;
  perform set_config('app.current_user_id', v_u2::text, true);
  perform set_config('app.current_tenant_id', v_t2::text, true);
  perform set_config('app.is_super', 'true', true);
  set local role vietqora_api;
  select count(*)::integer into v_c1 from public.auth_mfa_challenges;
  select count(*)::integer into v_c2 from public.auth_totp_replay;
  select count(*)::integer into v_c3 from public.auth_session_security;
  select count(*)::integer into v_c4 from public.auth_revoked_tokens;
  reset role;
  perform set_config('test.m24_c1', v_c1::text, true);
  perform set_config('test.m24_c2', v_c2::text, true);
  perform set_config('test.m24_c3', v_c3::text, true);
  perform set_config('test.m24_c4', v_c4::text, true);
end $$;

select is(current_setting('test.m24_c1')::integer, 0, 'RLS: user 2 không thấy MFA challenge của user 1');
select is(current_setting('test.m24_c2')::integer, 0, 'RLS: user 2 không thấy TOTP replay của user 1');
select is(current_setting('test.m24_c3')::integer, 0, 'RLS: user 2 không thấy session security của user 1');
select is(current_setting('test.m24_c4')::integer, 0, 'RLS: user 2 không thấy revoked tokens của user 1');

select ok(
  (select count(*) = 0 from pg_policies
    where schemaname = 'public'
      and tablename in ('auth_mfa_challenges','auth_totp_replay','auth_session_security','auth_revoked_tokens')
      and (coalesce(qual, '') ilike '%is_super%' or coalesce(with_check, '') ilike '%is_super%')),
  'Không còn ngoại lệ app.is_super() trong policy RLS M24'
);

select * from finish();
rollback;
