-- VIETQORA v3.0-RS — pgTAP 12: MOD-AI Assistant (M25) RLS, User Isolation & Zero-PII
begin;
select plan(25);

-- 1-3) 3 bảng AI tồn tại và 3/3 bật ENABLE + FORCE RLS
select is(
  (select count(*)::integer from pg_tables
    where schemaname = 'public' and tablename in ('ai_conversations', 'ai_messages', 'ai_usage_daily')),
  3, 'M25 tạo đủ 3 bảng ai_conversations, ai_messages, ai_usage_daily'
);
select is(
  (select count(*)::integer from pg_class c join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public' and c.relname in ('ai_conversations', 'ai_messages', 'ai_usage_daily') and c.relrowsecurity),
  3, '3/3 bảng AI bật ENABLE ROW LEVEL SECURITY'
);
select is(
  (select count(*)::integer from pg_class c join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public' and c.relname in ('ai_conversations', 'ai_messages', 'ai_usage_daily') and c.relforcerowsecurity),
  3, '3/3 bảng AI bật FORCE ROW LEVEL SECURITY'
);

-- 4-9) Grants, trigger chặn DELETE trên ai_usage_daily, search_path & không có nhánh is_super
select is(
  (select count(*)::integer from information_schema.role_table_grants
    where table_schema = 'public'
      and table_name in ('ai_conversations', 'ai_messages', 'ai_usage_daily')
      and grantee in ('anon', 'authenticated')),
  0, 'anon và authenticated có 0 quyền trên 3 bảng AI'
);
select ok(
  not has_table_privilege('vietqora_api', 'public.ai_usage_daily', 'DELETE'),
  'vietqora_api không có quyền DELETE trên ai_usage_daily'
);
select has_trigger('public', 'ai_usage_daily', 'ai_usage_daily_forbid_delete', 'ai_usage_daily có trigger chặn DELETE');
select is(
  (select count(*)::integer from information_schema.routine_privileges
    where routine_schema = 'app' and routine_name = 'forbid_ai_usage_daily_delete'
      and grantee in ('PUBLIC', 'anon', 'authenticated') and privilege_type = 'EXECUTE'),
  0, 'app.forbid_ai_usage_daily_delete không cấp EXECUTE cho PUBLIC/anon/authenticated'
);
select ok(
  (select proconfig @> array['search_path=pg_catalog, public, app']
     from pg_proc where proname = 'forbid_ai_usage_daily_delete' and pronamespace = 'app'::regnamespace),
  'app.forbid_ai_usage_daily_delete cố định search_path'
);
select ok(
  (select count(*) = 0 from pg_policies
    where schemaname = 'public' and tablename in ('ai_conversations', 'ai_messages', 'ai_usage_daily')
      and (coalesce(qual, '') ilike '%is_super%' or coalesce(with_check, '') ilike '%is_super%')),
  'Không có ngoại lệ app.is_super() trong policy RLS M25'
);

-- Seed 2 Lab ACTIVE (A: Admin, Staff, Viewer; B: Admin) + 1 Lab SUSPENDED
insert into public.tenants (id, code, name, status) values
  ('12000000-0000-4000-8000-00000000000a', 'T12-LAB-A', 'Lab AI 12A', 'ACTIVE'),
  ('12000000-0000-4000-8000-00000000000b', 'T12-LAB-B', 'Lab AI 12B', 'ACTIVE'),
  ('12000000-0000-4000-8000-00000000000c', 'T12-LAB-S', 'Lab AI 12S Suspended', 'SUSPENDED');

insert into auth.users (
  instance_id, id, aud, role, email, encrypted_password, email_confirmed_at,
  raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
  confirmation_token, recovery_token, email_change_token_new, email_change
) values
  ('00000000-0000-0000-0000-000000000000', '12000000-0000-4000-8000-00000000001a', 'authenticated', 'authenticated', 't12.a1@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', '12000000-0000-4000-8000-00000000002a', 'authenticated', 'authenticated', 't12.a2@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', '12000000-0000-4000-8000-00000000003a', 'authenticated', 'authenticated', 't12.av@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', '12000000-0000-4000-8000-00000000001b', 'authenticated', 'authenticated', 't12.b1@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', '12000000-0000-4000-8000-00000000001c', 'authenticated', 'authenticated', 't12.s1@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role) values
  ('12000000-0000-4000-8000-00000000001a', '12000000-0000-4000-8000-00000000000a', 't12.a1@vietqora.test', 'U-12A1', 'Admin 12A', 'LAB_ADMIN'),
  ('12000000-0000-4000-8000-00000000002a', '12000000-0000-4000-8000-00000000000a', 't12.a2@vietqora.test', 'U-12A2', 'Staff 12A', 'LAB_STAFF'),
  ('12000000-0000-4000-8000-00000000003a', '12000000-0000-4000-8000-00000000000a', 't12.av@vietqora.test', 'U-12AV', 'Viewer 12A', 'VIEWER'),
  ('12000000-0000-4000-8000-00000000001b', '12000000-0000-4000-8000-00000000000b', 't12.b1@vietqora.test', 'U-12B1', 'Admin 12B', 'LAB_ADMIN'),
  ('12000000-0000-4000-8000-00000000001c', '12000000-0000-4000-8000-00000000000c', 't12.s1@vietqora.test', 'U-12S1', 'Admin 12S', 'LAB_ADMIN');

insert into public.ai_conversations (id, tenant_id, user_id, title, last_route) values
  ('12000000-0000-4000-8000-000000000101', '12000000-0000-4000-8000-00000000000a', '12000000-0000-4000-8000-00000000001a', 'Hỏi Hard-Lock AU480', '/iqc');
insert into public.ai_messages (id, tenant_id, conversation_id, user_id, role, content) values
  ('12000000-0000-4000-8000-000000000201', '12000000-0000-4000-8000-00000000000a', '12000000-0000-4000-8000-000000000101', '12000000-0000-4000-8000-00000000001a', 'USER', 'Máy AU480 bị Hard-Lock hôm nay vì sao?');
insert into public.ai_usage_daily (tenant_id, usage_date, request_count, tokens_total) values
  ('12000000-0000-4000-8000-00000000000a', current_date, 1, 250);

-- 10) Trigger chặn DELETE trên ai_usage_daily
select throws_ok(
  $$delete from public.ai_usage_daily where tenant_id = '12000000-0000-4000-8000-00000000000a' and usage_date = current_date$$,
  'ai_usage_daily rows are not deletable',
  'Trigger chặn DELETE trên ai_usage_daily'
);

-- 11-14) Cross-tenant dưới SET LOCAL ROLE vietqora_api (kể cả app.is_super=true) cho conversations & usage_daily
do $$
declare v_cnt integer; v_usage integer;
begin
  perform set_config('app.current_tenant_id', '12000000-0000-4000-8000-00000000000b', true);
  perform set_config('app.current_user_id', '12000000-0000-4000-8000-00000000001b', true);
  perform set_config('app.is_viewer', 'false', true);
  perform set_config('app.is_super', 'true', true);
  set local role vietqora_api;
  select count(*)::integer into v_cnt from public.ai_conversations;
  select count(*)::integer into v_usage from public.ai_usage_daily;
  reset role;
  perform set_config('test.m25_cross_read', v_cnt::text, true);
  perform set_config('test.m25_cross_usage', v_usage::text, true);
end $$;
select is(current_setting('test.m25_cross_read')::integer, 0, 'Cross-tenant: Lab B không đọc được hội thoại Lab A');
select is(current_setting('test.m25_cross_usage')::integer, 0, 'Cross-tenant: Lab B không đọc được ai_usage_daily của Lab A');

select throws_ok(
  $sql$
    set local role vietqora_api;
    insert into public.ai_conversations (tenant_id, user_id, title)
    values ('12000000-0000-4000-8000-00000000000a', '12000000-0000-4000-8000-00000000001a', 'Spoof');
  $sql$,
  '42501', null, 'Cross-tenant: Lab B bị chặn ghi vào ai_conversations của Lab A'
);
select throws_ok(
  $sql$
    set local role vietqora_api;
    insert into public.ai_usage_daily (tenant_id, usage_date, request_count)
    values ('12000000-0000-4000-8000-00000000000a', current_date + 1, 1);
  $sql$,
  '42501', null, 'Cross-tenant: Lab B bị chặn ghi vào ai_usage_daily của Lab A'
);

-- 15-19) Same-tenant user isolation: User A2 không đọc/sửa/xóa/chèn vào hội thoại User A1
do $$
declare v_c integer; v_m integer; v_u integer; v_d integer;
begin
  perform set_config('app.current_tenant_id', '12000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id', '12000000-0000-4000-8000-00000000002a', true);
  perform set_config('app.is_viewer', 'false', true);
  perform set_config('app.is_super', 'false', true);
  set local role vietqora_api;
  select count(*)::integer into v_c from public.ai_conversations;
  select count(*)::integer into v_m from public.ai_messages;
  with upd as (update public.ai_conversations set title = 'Hack' where id = '12000000-0000-4000-8000-000000000101' returning id)
    select count(*)::integer into v_u from upd;
  with del as (delete from public.ai_conversations where id = '12000000-0000-4000-8000-000000000101' returning id)
    select count(*)::integer into v_d from del;
  reset role;
  perform set_config('test.m25_u2_c', v_c::text, true);
  perform set_config('test.m25_u2_m', v_m::text, true);
  perform set_config('test.m25_u2_u', v_u::text, true);
  perform set_config('test.m25_u2_d', v_d::text, true);
end $$;
select is(current_setting('test.m25_u2_c')::integer, 0, 'Same-tenant: User A2 không đọc được ai_conversations của User A1');
select is(current_setting('test.m25_u2_m')::integer, 0, 'Same-tenant: User A2 không đọc được ai_messages của User A1');
select is(current_setting('test.m25_u2_u')::integer, 0, 'Same-tenant: User A2 không sửa được ai_conversations của User A1');
select is(current_setting('test.m25_u2_d')::integer, 0, 'Same-tenant: User A2 không xóa được ai_conversations của User A1');

select throws_ok(
  $sql$
    set local role vietqora_api;
    insert into public.ai_messages (tenant_id, conversation_id, user_id, role, content)
    values ('12000000-0000-4000-8000-00000000000a', '12000000-0000-4000-8000-000000000101', '12000000-0000-4000-8000-00000000002a', 'USER', 'Chèn trái phép');
  $sql$,
  '23503', null, 'Same-tenant: User A2 bị chặn chèn ai_messages vào hội thoại User A1'
);

-- 20) VIEWER ngoại lệ hợp lệ: tạo, đọc và xóa hội thoại của chính mình khi app.is_viewer = true
do $$
declare v_seen integer; v_del integer;
begin
  perform set_config('app.current_tenant_id', '12000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id', '12000000-0000-4000-8000-00000000003a', true);
  perform set_config('app.is_viewer', 'true', true);
  set local role vietqora_api;
  insert into public.ai_conversations (id, tenant_id, user_id, title)
    values ('12000000-0000-4000-8000-000000000103', '12000000-0000-4000-8000-00000000000a', '12000000-0000-4000-8000-00000000003a', 'Câu hỏi của VIEWER');
  select count(*)::integer into v_seen from public.ai_conversations where id = '12000000-0000-4000-8000-000000000103';
  with d as (delete from public.ai_conversations where id = '12000000-0000-4000-8000-000000000103' returning id)
    select count(*)::integer into v_del from d;
  reset role;
  perform set_config('test.m25_viewer_ok', ((v_seen = 1 and v_del = 1)::integer)::text, true);
end $$;
select is(current_setting('test.m25_viewer_ok')::integer, 1, 'VIEWER (app.is_viewer=true) tạo, đọc và xóa được hội thoại của chính mình');

-- 21-23) CHECK Zero-PII (case-insensitive) trên ai_messages.content & ai_conversations.title
select throws_ok(
  $sql$
    insert into public.ai_messages (tenant_id, conversation_id, user_id, role, content)
    values ('12000000-0000-4000-8000-00000000000a', '12000000-0000-4000-8000-000000000101', '12000000-0000-4000-8000-00000000001a', 'USER', 'msh|cobas|pid|1||001234567890')
  $sql$,
  '23514', null, 'Zero-PII CHECK chặn ai_messages chứa pid| (không phân biệt hoa/thường)'
);
select throws_ok(
  $sql$
    insert into public.ai_messages (tenant_id, conversation_id, user_id, role, content)
    values ('12000000-0000-4000-8000-00000000000a', '12000000-0000-4000-8000-000000000101', '12000000-0000-4000-8000-00000000001a', 'USER', E'H|\\^&|||AU480\r2P|1||BN001')
  $sql$,
  '23514', null, 'Zero-PII CHECK chặn ai_messages chứa khung ASTM \r2P|'
);
select throws_ok(
  $sql$
    insert into public.ai_conversations (tenant_id, user_id, title)
    values ('12000000-0000-4000-8000-00000000000a', '12000000-0000-4000-8000-00000000001a', 'PID|1||BN001')
  $sql$,
  '23514', null, 'Zero-PII CHECK chặn ai_conversations.title chứa PID|'
);

-- 24-25) Lab SUSPENDED bị chặn ghi vào ai_conversations & ai_usage_daily
select set_config('app.current_tenant_id', '12000000-0000-4000-8000-00000000000c', true);
select set_config('app.current_user_id', '12000000-0000-4000-8000-00000000001c', true);
select set_config('app.is_viewer', 'false', true);
select throws_ok(
  $sql$
    set local role vietqora_api;
    insert into public.ai_conversations (tenant_id, user_id, title)
    values ('12000000-0000-4000-8000-00000000000c', '12000000-0000-4000-8000-00000000001c', 'Lab bị tạm ngưng');
  $sql$,
  '42501', null, 'Lab SUSPENDED bị chặn ghi vào ai_conversations'
);
select throws_ok(
  $sql$
    set local role vietqora_api;
    insert into public.ai_usage_daily (tenant_id, usage_date, request_count)
    values ('12000000-0000-4000-8000-00000000000c', current_date, 1);
  $sql$,
  '42501', null, 'Lab SUSPENDED bị chặn ghi vào ai_usage_daily'
);

select * from finish();
rollback;
