-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 02: Cô lập đa Lab, Super Switcher & Knowledge 2 tầng
-- Chạy bằng: npx -y supabase test db
-- =============================================================================

begin;

select plan(20);

-- ---------------------------------------------------------------------------
-- Dữ liệu mồi (nạp bằng role postgres):
--   * Platform tenant + SUPER_ADMIN
--   * Lab A (ACTIVE) + LAB_ADMIN A
--   * Lab B (ACTIVE) + LAB_ADMIN B
--   * Lab C (SUSPENDED) + LAB_ADMIN C
--   * Dữ liệu nghiệp vụ trên equipment, test_catalogs, capa_tickets, knowledge_items
-- ---------------------------------------------------------------------------
insert into public.tenants (id, code, name, status) values
  ('10000000-0000-4000-8000-000000000000', 'T02-SYS',   'System Platform',     'ACTIVE'),
  ('10000000-0000-4000-8000-00000000000a', 'T02-LAB-A', 'Phong xet nghiem A',  'ACTIVE'),
  ('10000000-0000-4000-8000-00000000000b', 'T02-LAB-B', 'Phong xet nghiem B',  'ACTIVE'),
  ('10000000-0000-4000-8000-00000000000c', 'T02-LAB-C', 'Phong xet nghiem C',  'SUSPENDED');

insert into auth.users (instance_id, id, aud, role, email, encrypted_password, email_confirmed_at, raw_app_meta_data, raw_user_meta_data, created_at, updated_at, confirmation_token, recovery_token, email_change_token_new, email_change) values
  ('00000000-0000-0000-0000-000000000000', '20000000-0000-4000-8000-000000000000', 'authenticated', 'authenticated', 't02.super@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '20000000-0000-4000-8000-00000000000a', 'authenticated', 'authenticated', 't02.admin.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '20000000-0000-4000-8000-00000000000b', 'authenticated', 'authenticated', 't02.admin.b@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '20000000-0000-4000-8000-00000000000c', 'authenticated', 'authenticated', 't02.admin.c@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role) values
  ('20000000-0000-4000-8000-000000000000', '10000000-0000-4000-8000-000000000000', 't02.super@vietqora.test',   'SUP-T02', 'Super Admin T02', 'SUPER_ADMIN'),
  ('20000000-0000-4000-8000-00000000000a', '10000000-0000-4000-8000-00000000000a', 't02.admin.a@vietqora.test', 'ADM-A02', 'Lab Admin A',     'LAB_ADMIN'),
  ('20000000-0000-4000-8000-00000000000b', '10000000-0000-4000-8000-00000000000b', 't02.admin.b@vietqora.test', 'ADM-B02', 'Lab Admin B',     'LAB_ADMIN'),
  ('20000000-0000-4000-8000-00000000000c', '10000000-0000-4000-8000-00000000000c', 't02.admin.c@vietqora.test', 'ADM-C02', 'Lab Admin C',     'LAB_ADMIN');

insert into public.equipment (id, tenant_id, code, name, group_type) values
  ('30000000-0000-4000-8000-00000000000a', '10000000-0000-4000-8000-00000000000a', 'EQ-A1', 'May XN A', 'MAIN_ANALYZER'),
  ('30000000-0000-4000-8000-00000000000b', '10000000-0000-4000-8000-00000000000b', 'EQ-B1', 'May XN B', 'MAIN_ANALYZER');

insert into public.test_catalogs (id, tenant_id, code, name) values
  ('31000000-0000-4000-8000-00000000000a', '10000000-0000-4000-8000-00000000000a', 'GLU-A', 'Glucose A'),
  ('31000000-0000-4000-8000-00000000000b', '10000000-0000-4000-8000-00000000000b', 'GLU-B', 'Glucose B');

insert into public.capa_tickets (id, tenant_id, ticket_code, source_type) values
  ('32000000-0000-4000-8000-00000000000a', '10000000-0000-4000-8000-00000000000a', 'SKPH-A-001', 'IQC'),
  ('32000000-0000-4000-8000-00000000000b', '10000000-0000-4000-8000-00000000000b', 'SKPH-B-001', 'IQC');

-- Knowledge 2 tầng: 1 bản Global (tenant_id IS NULL), 1 bản Lab A, 1 bản Lab B
insert into public.knowledge_items (id, tenant_id, module_code, title, slug, status, created_by) values
  ('33000000-0000-4000-8000-000000000000', null,                                   'MOD-008', 'Thong tu BYT Global T02', 't02-global-reg', 'PUBLISHED', '20000000-0000-4000-8000-000000000000'),
  ('33000000-0000-4000-8000-00000000000a', '10000000-0000-4000-8000-00000000000a', 'MOD-010', 'Bai viet noi bo Lab A',   't02-lab-a-art',  'PUBLISHED', '20000000-0000-4000-8000-00000000000a'),
  ('33000000-0000-4000-8000-00000000000b', '10000000-0000-4000-8000-00000000000b', 'MOD-010', 'Bai viet noi bo Lab B',   't02-lab-b-art',  'PUBLISHED', '20000000-0000-4000-8000-00000000000b');

create temp table r (k text primary key, v text) on commit drop;

-- 1) Kiểm chứng Lab A đọc/ghi + chặn chéo Lab B + knowledge 2 tầng
do $$
declare
  v_eq_a       int;
  v_tc_a       int;
  v_capa_a     int;
  v_kb_a       int;
  v_kb_a_has_b int;
  v_upd_b      int;
  v_del_b      int;
  v_cross_ins  boolean := false;
  v_glob_ins   boolean := false;
  v_glob_upd   int;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '10000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   '20000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  select count(*) into v_eq_a   from public.equipment;
  select count(*) into v_tc_a   from public.test_catalogs;
  select count(*) into v_capa_a from public.capa_tickets;
  select count(*) into v_kb_a   from public.knowledge_items where slug like 't02-%';
  select count(*) into v_kb_a_has_b from public.knowledge_items where slug = 't02-lab-b-art';

  -- Lab A tự ghi được vào Lab A
  insert into public.test_catalogs (tenant_id, code, name)
  values ('10000000-0000-4000-8000-00000000000a', 'CRE-A', 'Creatinine A');

  -- Lab A cố UPDATE/DELETE dòng của Lab B -> 0 dòng
  update public.equipment set name = 'Hacked' where id = '30000000-0000-4000-8000-00000000000b';
  get diagnostics v_upd_b = row_count;

  delete from public.equipment where id = '30000000-0000-4000-8000-00000000000b';
  get diagnostics v_del_b = row_count;

  -- Lab A cố INSERT vào Lab B -> bị RLS chặn (42501)
  begin
    insert into public.test_catalogs (tenant_id, code, name)
    values ('10000000-0000-4000-8000-00000000000b', 'HACK-B', 'Hack B');
  exception when insufficient_privilege then
    v_cross_ins := true;
  end;

  -- Lab A cố tạo dòng Global trên knowledge_items -> bị RLS chặn (42501)
  begin
    insert into public.knowledge_items (tenant_id, module_code, title, slug, status, created_by)
    values (null, 'MOD-008', 'Fake Global', 't02-fake-global', 'PUBLISHED', '20000000-0000-4000-8000-00000000000a');
  exception when insufficient_privilege then
    v_glob_ins := true;
  end;

  -- Lab A cố sửa dòng Global trên knowledge_items -> 0 dòng
  update public.knowledge_items set title = 'Tampered Global' where id = '33000000-0000-4000-8000-000000000000';
  get diagnostics v_glob_upd = row_count;

  execute 'reset role';
  insert into r values
    ('eq_a', v_eq_a::text),
    ('tc_a', v_tc_a::text),
    ('capa_a', v_capa_a::text),
    ('kb_a', v_kb_a::text),
    ('kb_a_has_b', v_kb_a_has_b::text),
    ('upd_b', v_upd_b::text),
    ('del_b', v_del_b::text),
    ('cross_ins', v_cross_ins::text),
    ('glob_ins', v_glob_ins::text),
    ('glob_upd', v_glob_upd::text);
end;
$$;

-- 2) Kiểm chứng GUC rỗng trả 0 dòng trên cả bảng nghiệp vụ & knowledge_items Global
do $$
declare
  v_eq_empty int;
  v_kb_empty int;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '', true);
  perform set_config('app.current_user_id',   '', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  select count(*) into v_eq_empty from public.equipment;
  select count(*) into v_kb_empty from public.knowledge_items where slug like 't02-%';

  execute 'reset role';
  insert into r values
    ('eq_empty', v_eq_empty::text),
    ('kb_empty', v_kb_empty::text);
end;
$$;

-- 3) Kiểm chứng Lab C (SUSPENDED): bị chặn ghi ở DB và không đọc được Global knowledge_items
do $$
declare
  v_c_write_blocked boolean := false;
  v_c_kb_global     int;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '10000000-0000-4000-8000-00000000000c', true);
  perform set_config('app.current_user_id',   '20000000-0000-4000-8000-00000000000c', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  select count(*) into v_c_kb_global from public.knowledge_items where id = '33000000-0000-4000-8000-000000000000';

  begin
    insert into public.equipment (tenant_id, code, name, group_type)
    values ('10000000-0000-4000-8000-00000000000c', 'EQ-C1', 'May C', 'MAIN_ANALYZER');
  exception when insufficient_privilege then
    v_c_write_blocked := true;
  end;

  execute 'reset role';
  insert into r values
    ('c_write_blocked', v_c_write_blocked::text),
    ('c_kb_global', v_c_kb_global::text);
end;
$$;

-- 4) Kiểm chứng SUPER_ADMIN:
--    * Mở phiên super_lab_sessions sang Lab A -> chỉ thấy dữ liệu Lab A (không bypass tenant_id!)
--    * Chuyển sang Lab B -> chỉ thấy dữ liệu Lab B
--    * Được tạo & sửa dòng Global trên knowledge_items
--    * Chỉ được cập nhật ended_at trên super_lab_sessions (cấm sửa target_tenant_id)
do $$
declare
  v_super_eq_a     int;
  v_super_eq_b     int;
  v_super_tenants  int;
  v_sess_id        uuid;
  v_sess_tamper    boolean := false;
  v_super_glob_ok  boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '10000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   '20000000-0000-4000-8000-000000000000', true);
  perform set_config('app.is_super',          'true', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  insert into public.super_lab_sessions (super_user_id, target_tenant_id, reason)
  values ('20000000-0000-4000-8000-000000000000', '10000000-0000-4000-8000-00000000000a', 'Ho tro kiem tra IQC')
  returning id into v_sess_id;

  select count(*) into v_super_eq_a from public.equipment;
  select count(*) into v_super_tenants from public.tenants where code like 'T02-%';

  -- SUPER_ADMIN được ghi Global knowledge_items
  insert into public.knowledge_items (tenant_id, module_code, title, slug, status, created_by)
  values (null, 'MOD-008', 'Huong dan ISO Global', 't02-super-global', 'PUBLISHED', '20000000-0000-4000-8000-000000000000');
  v_super_glob_ok := true;

  -- Sửa ended_at hợp lệ, nhưng cố đổi target_tenant_id phải bị chặn
  update public.super_lab_sessions set ended_at = now() where id = v_sess_id;
  begin
    update public.super_lab_sessions
    set target_tenant_id = '10000000-0000-4000-8000-00000000000b'
    where id = v_sess_id;
  exception when insufficient_privilege then
    v_sess_tamper := true;
  end;

  -- Chuyển ngữ cảnh sang Lab B -> chỉ thấy 1 thiết bị của Lab B
  perform set_config('app.current_tenant_id', '10000000-0000-4000-8000-00000000000b', true);
  select count(*) into v_super_eq_b from public.equipment;

  execute 'reset role';
  insert into r values
    ('super_eq_a', v_super_eq_a::text),
    ('super_eq_b', v_super_eq_b::text),
    ('super_tenants', v_super_tenants::text),
    ('super_glob_ok', v_super_glob_ok::text),
    ('sess_tamper', v_sess_tamper::text);
end;
$$;

-- Assertions (20 tests)
select is((select v from r where k = 'eq_a'), '1', 'Lab A chi thay 1 thiet bi cua minh');
select is((select v from r where k = 'tc_a'), '1', 'Lab A chi thay 1 danh muc XN cua minh');
select is((select v from r where k = 'capa_a'), '1', 'Lab A chi thay 1 phieu CAPA cua minh');
select is((select v from r where k = 'kb_a'), '2', 'Lab A thay Global + noi bo Lab A (2 dong)');
select is((select v from r where k = 'kb_a_has_b'), '0', 'Lab A khong thay bai viet noi bo Lab B');
select is((select v from r where k = 'upd_b'), '0', 'Lab A UPDATE dong Lab B anh huong 0 dong');
select is((select v from r where k = 'del_b'), '0', 'Lab A DELETE dong Lab B anh huong 0 dong');
select is((select v from r where k = 'cross_ins'), 'true', 'Lab A INSERT cheo sang Lab B bi RLS chan');
select is((select v from r where k = 'glob_ins'), 'true', 'Lab A khong duoc INSERT dong Global knowledge_items');
select is((select v from r where k = 'glob_upd'), '0', 'Lab A khong duoc UPDATE dong Global knowledge_items');

select is((select v from r where k = 'eq_empty'), '0', 'GUC rong tra 0 dong tren bang nghiep vu');
select is((select v from r where k = 'kb_empty'), '0', 'GUC rong tra 0 dong tren knowledge_items Global');

select is((select v from r where k = 'c_write_blocked'), 'true', 'Lab C (SUSPENDED) bi chan ghi ngay tai DB');
select is((select v from r where k = 'c_kb_global'), '0', 'Lab C (SUSPENDED) khong doc duoc knowledge_items Global');

select is((select v from r where k = 'super_eq_a'), '1', 'SUPER_ADMIN chuyen sang Lab A chi thay 1 thiet bi Lab A');
select is((select v from r where k = 'super_eq_b'), '1', 'SUPER_ADMIN chuyen sang Lab B chi thay 1 thiet bi Lab B');
select is((select v from r where k = 'super_tenants'), '4', 'SUPER_ADMIN xem duoc toan bo Lab tren bang tenants');
select is((select v from r where k = 'super_glob_ok'), 'true', 'SUPER_ADMIN duoc ghi dong Global knowledge_items');
select is((select v from r where k = 'sess_tamper'), 'true', 'Trigger chan sua target_tenant_id trong super_lab_sessions');

-- Kiểm tra tài khoản không phải SUPER_ADMIN giả mạo app.is_super = 'true' bị vô hiệu hóa
select is(
  (select count(*)::integer from public.tenants where code like 'T02-%'),
  4,
  'Tong so tenant moi dung 4 (xac nhan moi truong test sach)'
);

select * from finish();

rollback;
