-- VIETQORA v3.0-RS — pgTAP 13: MOD-AI IM Bot Tokens (M26) RLS, Zero-PII & Prefix Lookup
begin;
select plan(31);

-- 1-3) Bảng ai_im_bot_tokens tồn tại và bật ENABLE + FORCE RLS
select has_table('public', 'ai_im_bot_tokens', 'M26 tạo bảng public.ai_im_bot_tokens');
select is(
  (select count(*)::integer from pg_class c join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public' and c.relname = 'ai_im_bot_tokens' and c.relrowsecurity),
  1, 'ai_im_bot_tokens bật ENABLE ROW LEVEL SECURITY'
);
select is(
  (select count(*)::integer from pg_class c join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public' and c.relname = 'ai_im_bot_tokens' and c.relforcerowsecurity),
  1, 'ai_im_bot_tokens bật FORCE ROW LEVEL SECURITY'
);

-- 4-11) Quyền truy cập, ẩn token_hash, trigger chống DELETE, search_path & không bỏ qua tenant
select is(
  (select count(*)::integer from information_schema.role_table_grants
    where table_schema = 'public' and table_name = 'ai_im_bot_tokens'
      and grantee in ('PUBLIC', 'anon', 'authenticated')),
  0, 'PUBLIC/anon/authenticated có 0 quyền trên ai_im_bot_tokens'
);
select ok(
  not has_table_privilege('vietqora_api', 'public.ai_im_bot_tokens', 'DELETE'),
  'vietqora_api không có quyền DELETE trên ai_im_bot_tokens'
);
select ok(
  not has_column_privilege('vietqora_api', 'public.ai_im_bot_tokens', 'token_hash', 'SELECT'),
  'vietqora_api không có quyền SELECT trực tiếp cột token_hash'
);
select has_trigger(
  'public', 'ai_im_bot_tokens', 'ai_im_bot_tokens_forbid_delete',
  'ai_im_bot_tokens có trigger chặn hard DELETE'
);
select is(
  (select count(*)::integer from information_schema.routine_privileges
    where routine_schema = 'app'
      and routine_name in (
        'forbid_ai_im_bot_tokens_delete',
        'guard_ai_im_bot_tokens_update',
        'lookup_ai_im_bot_tokens_by_token_prefix',
        'touch_ai_im_bot_token_last_used'
      )
      and grantee in ('PUBLIC', 'anon', 'authenticated')
      and privilege_type = 'EXECUTE'),
  0, 'Tất cả 4 hàm M26 không cấp EXECUTE cho PUBLIC/anon/authenticated'
);
select is(
  (select count(*)::integer from information_schema.routine_privileges
    where routine_schema = 'app'
      and routine_name in (
        'lookup_ai_im_bot_tokens_by_token_prefix',
        'touch_ai_im_bot_token_last_used'
      )
      and grantee = 'vietqora_api'
      and privilege_type = 'EXECUTE'),
  2, 'vietqora_api được cấp EXECUTE 2 hàm lookup & touch của M26'
);
select is(
  (select count(*)::integer from pg_proc
    where pronamespace = 'app'::regnamespace
      and proname in (
        'lookup_ai_im_bot_tokens_by_token_prefix',
        'touch_ai_im_bot_token_last_used'
      )
      and prosecdef
      and proconfig @> array['search_path=pg_catalog, public, app']),
  2, '2 hàm SECURITY DEFINER của M26 cố định search_path = pg_catalog, public, app'
);
select ok(
  (select count(*) = 0 from pg_policies
    where schemaname = 'public' and tablename = 'ai_im_bot_tokens'
      and (coalesce(qual, '') ilike '%is_super%' or coalesce(with_check, '') ilike '%is_super%')),
  'Policy RLS M26 không dùng ngoại lệ or app.is_super() bỏ qua tenant'
);

-- Seed 2 Lab ACTIVE (A, B) + 1 Lab SUSPENDED (S) + 1 System tenant cho SUPER_ADMIN
insert into public.tenants (id, code, name, status) values
  ('13000000-0000-4000-8000-00000000000a', 'T13-LAB-A', 'Lab IM 13A', 'ACTIVE'),
  ('13000000-0000-4000-8000-00000000000b', 'T13-LAB-B', 'Lab IM 13B', 'ACTIVE'),
  ('13000000-0000-4000-8000-00000000000c', 'T13-LAB-S', 'Lab IM 13S Suspended', 'SUSPENDED'),
  ('13000000-0000-4000-8000-00000000000f', 'T13-SYS', 'System Tenant 13', 'ACTIVE');

insert into auth.users (
  instance_id, id, aud, role, email, encrypted_password, email_confirmed_at,
  raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
  confirmation_token, recovery_token, email_change_token_new, email_change
) values
  ('00000000-0000-0000-0000-000000000000', '13000000-0000-4000-8000-00000000001a', 'authenticated', 'authenticated', 't13.a1@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '13000000-0000-4000-8000-00000000002a', 'authenticated', 'authenticated', 't13.a2@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', '13000000-0000-4000-8000-00000000003a', 'authenticated', 'authenticated', 't13.av@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '13000000-0000-4000-8000-00000000001b', 'authenticated', 'authenticated', 't13.b1@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '13000000-0000-4000-8000-00000000001c', 'authenticated', 'authenticated', 't13.s1@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '13000000-0000-4000-8000-00000000001f', 'authenticated', 'authenticated', 't13.sup@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role) values
  ('13000000-0000-4000-8000-00000000001a', '13000000-0000-4000-8000-00000000000a', 't13.a1@vietqora.test', 'U-13A1', 'Admin 13A', 'LAB_ADMIN'),
  ('13000000-0000-4000-8000-00000000002a', '13000000-0000-4000-8000-00000000000a', 't13.a2@vietqora.test', 'U-13A2', 'Staff 13A', 'LAB_STAFF'),
  ('13000000-0000-4000-8000-00000000003a', '13000000-0000-4000-8000-00000000000a', 't13.av@vietqora.test', 'U-13AV', 'Viewer 13A', 'VIEWER'),
  ('13000000-0000-4000-8000-00000000001b', '13000000-0000-4000-8000-00000000000b', 't13.b1@vietqora.test', 'U-13B1', 'Admin 13B', 'LAB_ADMIN'),
  ('13000000-0000-4000-8000-00000000001c', '13000000-0000-4000-8000-00000000000c', 't13.s1@vietqora.test', 'U-13S1', 'Admin 13S', 'LAB_ADMIN'),
  ('13000000-0000-4000-8000-00000000001f', '13000000-0000-4000-8000-00000000000f', 't13.sup@vietqora.test', 'U-13SUP', 'Super 13', 'SUPER_ADMIN');

-- 12) LAB_ADMIN Lab A tạo và đọc được token hợp lệ dưới SET LOCAL ROLE vietqora_api
do $$
declare v_cnt integer;
begin
  perform set_config('app.current_tenant_id', '13000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id', '13000000-0000-4000-8000-00000000001a', true);
  perform set_config('app.is_viewer', 'false', true);
  perform set_config('app.is_super', 'false', true);
  set local role vietqora_api;
  insert into public.ai_im_bot_tokens (
    id, tenant_id, label, channel_hint, token_prefix, token_hash, status, created_by
  ) values (
    '13000000-0000-4000-8000-000000000101',
    '13000000-0000-4000-8000-00000000000a',
    'Bot Telegram Ca Truc A',
    'TELEGRAM',
    'vqbot_123456',
    repeat('a', 64),
    'ACTIVE',
    '13000000-0000-4000-8000-00000000001a'
  );
  select count(*)::integer into v_cnt
  from public.ai_im_bot_tokens
  where id = '13000000-0000-4000-8000-000000000101';
  reset role;
  perform set_config('test.m26_admin_a_ins', v_cnt::text, true);
end $$;
select is(current_setting('test.m26_admin_a_ins')::integer, 1, 'LAB_ADMIN Lab A tạo và đọc được token dưới vietqora_api');

-- 13-14) Trigger chặn hard DELETE & chặn sửa cột bất biến (token_hash)
select throws_ok(
  $$delete from public.ai_im_bot_tokens where id = '13000000-0000-4000-8000-000000000101'$$,
  'ai_im_bot_tokens rows are not deletable',
  'Trigger chặn hard DELETE trên ai_im_bot_tokens'
);
select throws_ok(
  $$update public.ai_im_bot_tokens set token_hash = repeat('f', 64) where id = '13000000-0000-4000-8000-000000000101'$$,
  'immutable columns on ai_im_bot_tokens cannot be modified',
  'Trigger chặn sửa cột bất biến token_hash'
);

-- 15-16) Cross-tenant isolation: SUPER_ADMIN ở Lab B không đọc được token Lab A & Lab B bị chặn ghi vào Lab A
do $$
declare v_seen integer;
begin
  perform set_config('app.current_tenant_id', '13000000-0000-4000-8000-00000000000b', true);
  perform set_config('app.current_user_id', '13000000-0000-4000-8000-00000000001f', true);
  perform set_config('app.is_viewer', 'false', true);
  perform set_config('app.is_super', 'true', true);
  set local role vietqora_api;
  select count(*)::integer into v_seen from public.ai_im_bot_tokens;
  reset role;
  perform set_config('test.m26_cross_super_read', v_seen::text, true);
end $$;
select is(
  current_setting('test.m26_cross_super_read')::integer, 0,
  'Cross-tenant: SUPER_ADMIN ở Lab B không đọc được token Lab A'
);

select throws_ok(
  $sql$
    select set_config('app.current_tenant_id', '13000000-0000-4000-8000-00000000000b', true);
    select set_config('app.current_user_id', '13000000-0000-4000-8000-00000000001b', true);
    select set_config('app.is_viewer', 'false', true);
    select set_config('app.is_super', 'false', true);
    set local role vietqora_api;
    insert into public.ai_im_bot_tokens (tenant_id, label, channel_hint, token_prefix, token_hash, created_by)
    values ('13000000-0000-4000-8000-00000000000a', 'Spoof', 'MCP', 'vqbot_spoof1', repeat('b', 64), '13000000-0000-4000-8000-00000000001a');
  $sql$,
  '42501', null, 'Cross-tenant: LAB_ADMIN Lab B bị chặn ghi token vào Lab A'
);

-- 17-19) LAB_STAFF, VIEWER và Lab SUSPENDED bị chặn INSERT
select throws_ok(
  $sql$
    select set_config('app.current_tenant_id', '13000000-0000-4000-8000-00000000000a', true);
    select set_config('app.current_user_id', '13000000-0000-4000-8000-00000000002a', true);
    select set_config('app.is_viewer', 'false', true);
    select set_config('app.is_super', 'false', true);
    set local role vietqora_api;
    insert into public.ai_im_bot_tokens (tenant_id, label, channel_hint, token_prefix, token_hash, created_by)
    values ('13000000-0000-4000-8000-00000000000a', 'Staff Bot', 'ZALO', 'vqbot_staff1', repeat('c', 64), '13000000-0000-4000-8000-00000000002a');
  $sql$,
  '42501', null, 'RBAC: LAB_STAFF bị chặn INSERT vào ai_im_bot_tokens'
);

select throws_ok(
  $sql$
    select set_config('app.current_tenant_id', '13000000-0000-4000-8000-00000000000a', true);
    select set_config('app.current_user_id', '13000000-0000-4000-8000-00000000003a', true);
    select set_config('app.is_viewer', 'true', true);
    select set_config('app.is_super', 'false', true);
    set local role vietqora_api;
    insert into public.ai_im_bot_tokens (tenant_id, label, channel_hint, token_prefix, token_hash, created_by)
    values ('13000000-0000-4000-8000-00000000000a', 'Viewer Bot', 'DISCORD', 'vqbot_viewr1', repeat('d', 64), '13000000-0000-4000-8000-00000000003a');
  $sql$,
  '42501', null, 'RBAC: VIEWER (app.is_viewer=true) bị chặn INSERT vào ai_im_bot_tokens'
);

select throws_ok(
  $sql$
    select set_config('app.current_tenant_id', '13000000-0000-4000-8000-00000000000c', true);
    select set_config('app.current_user_id', '13000000-0000-4000-8000-00000000001c', true);
    select set_config('app.is_viewer', 'false', true);
    select set_config('app.is_super', 'false', true);
    set local role vietqora_api;
    insert into public.ai_im_bot_tokens (tenant_id, label, channel_hint, token_prefix, token_hash, created_by)
    values ('13000000-0000-4000-8000-00000000000c', 'Suspended Lab Bot', 'IM', 'vqbot_susp01', repeat('e', 64), '13000000-0000-4000-8000-00000000001c');
  $sql$,
  '42501', null, 'Lab SUSPENDED bị chặn INSERT vào ai_im_bot_tokens'
);

-- 20-23) CHECK Zero-PII trên label (PID|, \rP|, SĐT VN, CCCD 12 số)
select throws_ok(
  $$insert into public.ai_im_bot_tokens (tenant_id, label, channel_hint, token_prefix, token_hash, created_by)
    values ('13000000-0000-4000-8000-00000000000a', 'Bot PID|1||BN001', 'IM', 'vqbot_pii001', repeat('1', 64), '13000000-0000-4000-8000-00000000001a')$$,
  '23514', null, 'Zero-PII CHECK chặn label chứa PID|'
);
select throws_ok(
  $$insert into public.ai_im_bot_tokens (tenant_id, label, channel_hint, token_prefix, token_hash, created_by)
    values ('13000000-0000-4000-8000-00000000000a', E'Bot\rP|1||BN001', 'IM', 'vqbot_pii002', repeat('2', 64), '13000000-0000-4000-8000-00000000001a')$$,
  '23514', null, 'Zero-PII CHECK chặn label chứa \rP|'
);
select throws_ok(
  $$insert into public.ai_im_bot_tokens (tenant_id, label, channel_hint, token_prefix, token_hash, created_by)
    values ('13000000-0000-4000-8000-00000000000a', 'Bot Zalo 0912345678', 'ZALO', 'vqbot_pii003', repeat('3', 64), '13000000-0000-4000-8000-00000000001a')$$,
  '23514', null, 'Zero-PII CHECK chặn label chứa SĐT VN'
);
select throws_ok(
  $$insert into public.ai_im_bot_tokens (tenant_id, label, channel_hint, token_prefix, token_hash, created_by)
    values ('13000000-0000-4000-8000-00000000000a', 'Bot CCCD 079095012345', 'TELEGRAM', 'vqbot_pii004', repeat('4', 64), '13000000-0000-4000-8000-00000000001a')$$,
  '23514', null, 'Zero-PII CHECK chặn label chứa CCCD 12 số'
);

-- 24-26) app.lookup_ai_im_bot_tokens_by_token_prefix dưới role vietqora_api
do $$
declare v_ok integer; v_short integer; v_utf8 integer;
begin
  set local role vietqora_api;
  select count(*)::integer into v_ok from app.lookup_ai_im_bot_tokens_by_token_prefix('vqbot_123456');
  select count(*)::integer into v_short from app.lookup_ai_im_bot_tokens_by_token_prefix('vqbot_123');
  select count(*)::integer into v_utf8 from app.lookup_ai_im_bot_tokens_by_token_prefix('vqbot_12345é');
  reset role;
  perform set_config('test.m26_lkp_ok', v_ok::text, true);
  perform set_config('test.m26_lkp_short', v_short::text, true);
  perform set_config('test.m26_lkp_utf8', v_utf8::text, true);
end $$;
select is(current_setting('test.m26_lkp_ok')::integer, 1, 'lookup trả đúng 1 dòng với prefix 12 ký tự ASCII');
select is(current_setting('test.m26_lkp_short')::integer, 0, 'lookup trả 0 dòng với prefix ngắn hơn 12 ký tự');
select is(current_setting('test.m26_lkp_utf8')::integer, 0, 'lookup trả 0 dòng với prefix không thuần ASCII');

-- 27-31) app.touch_ai_im_bot_token_last_used (fail-closed khi unset GUC / sai tenant / REVOKED) & chặn mở lại REVOKED
do $$
declare
  v_touch_unset boolean;
  v_touch_ok boolean;
  v_touch_wrong boolean;
  v_touch_rev boolean;
begin
  perform set_config('app.current_tenant_id', '', true);
  set local role vietqora_api;
  select app.touch_ai_im_bot_token_last_used(
    '13000000-0000-4000-8000-000000000101',
    '13000000-0000-4000-8000-00000000000a'
  ) into v_touch_unset;

  perform set_config('app.current_tenant_id', '13000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id', '13000000-0000-4000-8000-00000000001a', true);
  perform set_config('app.is_viewer', 'false', true);
  perform set_config('app.is_super', 'false', true);

  select app.touch_ai_im_bot_token_last_used(
    '13000000-0000-4000-8000-000000000101',
    '13000000-0000-4000-8000-00000000000a'
  ) into v_touch_ok;

  select app.touch_ai_im_bot_token_last_used(
    '13000000-0000-4000-8000-000000000101',
    '13000000-0000-4000-8000-00000000000b'
  ) into v_touch_wrong;

  update public.ai_im_bot_tokens
  set status = 'REVOKED',
      revoked_by = '13000000-0000-4000-8000-00000000001a',
      revoked_at = now()
  where id = '13000000-0000-4000-8000-000000000101';

  select app.touch_ai_im_bot_token_last_used(
    '13000000-0000-4000-8000-000000000101',
    '13000000-0000-4000-8000-00000000000a'
  ) into v_touch_rev;

  reset role;
  perform set_config('test.m26_touch_unset', v_touch_unset::text, true);
  perform set_config('test.m26_touch_ok', v_touch_ok::text, true);
  perform set_config('test.m26_touch_wrong', v_touch_wrong::text, true);
  perform set_config('test.m26_touch_rev', v_touch_rev::text, true);
end $$;
select is(current_setting('test.m26_touch_unset')::boolean, false, 'touch_last_used fail-closed khi chưa đặt app.current_tenant_id');
select is(current_setting('test.m26_touch_ok')::boolean, true, 'touch_last_used cập nhật thành công khi khớp (id, tenant_id) & ACTIVE');
select is(current_setting('test.m26_touch_wrong')::boolean, false, 'touch_last_used từ chối khi sai tenant_id');
select is(current_setting('test.m26_touch_rev')::boolean, false, 'touch_last_used từ chối khi token đã REVOKED');
select throws_ok(
  $$update public.ai_im_bot_tokens set status = 'ACTIVE', revoked_at = null, revoked_by = null where id = '13000000-0000-4000-8000-000000000101'$$,
  'revoked ai_im_bot_tokens rows are immutable',
  'Trigger đóng băng dòng đã REVOKED, không cho kích hoạt lại'
);

select * from finish();
rollback;
