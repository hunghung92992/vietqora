-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 09: Toàn vẹn M19 (iqc_hard_lock_policies)
-- (RLS/FORCE RLS, phân quyền LAB_ADMIN/QA/TRUONG_KHOA vs LAB_STAFF/VIEWER,
--  cô lập tenant, cấm DELETE cứng, Zero-PII CHECK)
-- Chạy bằng: npx -y supabase test db --local
-- =============================================================================

begin;

select plan(15);

-- Dữ liệu mồi độc lập: 2 Lab ACTIVE
insert into public.tenants (id, code, name, status) values
  ('90000000-0000-4000-8000-00000000000a', 'T09-LAB-A', 'Phong xet nghiem 09A', 'ACTIVE'),
  ('90000000-0000-4000-8000-00000000000b', 'T09-LAB-B', 'Phong xet nghiem 09B', 'ACTIVE');

insert into auth.users (
  instance_id, id, aud, role, email, encrypted_password, email_confirmed_at,
  raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
  confirmation_token, recovery_token, email_change_token_new, email_change
) values
  ('00000000-0000-0000-0000-000000000000', '90000000-0000-4000-8000-000000000010', 'authenticated', 'authenticated', 't09.adm.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '90000000-0000-4000-8000-000000000011', 'authenticated', 'authenticated', 't09.qa.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '90000000-0000-4000-8000-000000000012', 'authenticated', 'authenticated', 't09.tk.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '90000000-0000-4000-8000-000000000013', 'authenticated', 'authenticated', 't09.ktv.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '90000000-0000-4000-8000-000000000014', 'authenticated', 'authenticated', 't09.vwr.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '90000000-0000-4000-8000-000000000015', 'authenticated', 'authenticated', 't09.qa.b@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role) values
  ('90000000-0000-4000-8000-000000000010', '90000000-0000-4000-8000-00000000000a', 't09.adm.a@vietqora.test', 'ADM-09A', 'Admin Lab 09A', 'LAB_ADMIN'),
  ('90000000-0000-4000-8000-000000000011', '90000000-0000-4000-8000-00000000000a', 't09.qa.a@vietqora.test', 'QA-09A', 'QA Lab 09A', 'QA'),
  ('90000000-0000-4000-8000-000000000012', '90000000-0000-4000-8000-00000000000a', 't09.tk.a@vietqora.test', 'TK-09A', 'Truong khoa Lab 09A', 'TRUONG_KHOA'),
  ('90000000-0000-4000-8000-000000000013', '90000000-0000-4000-8000-00000000000a', 't09.ktv.a@vietqora.test', 'KTV-09A', 'KTV Lab 09A', 'LAB_STAFF'),
  ('90000000-0000-4000-8000-000000000014', '90000000-0000-4000-8000-00000000000a', 't09.vwr.a@vietqora.test', 'VWR-09A', 'Viewer Lab 09A', 'VIEWER'),
  ('90000000-0000-4000-8000-000000000015', '90000000-0000-4000-8000-00000000000b', 't09.qa.b@vietqora.test', 'QA-09B', 'QA Lab 09B', 'QA');

-- 1-4) Phủ RLS, FORCE RLS, quyền bảng & hàm app.*
select is(
  (
    select count(*)::integer
    from pg_class c
    join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relname = 'iqc_hard_lock_policies'
      and c.relrowsecurity
      and c.relforcerowsecurity
  ),
  1,
  '1) iqc_hard_lock_policies bat ca ENABLE va FORCE ROW LEVEL SECURITY'
);

select is(
  has_table_privilege('anon', 'public.iqc_hard_lock_policies', 'SELECT')
  or has_table_privilege('authenticated', 'public.iqc_hard_lock_policies', 'SELECT')
  or has_table_privilege('vietqora_api', 'public.iqc_hard_lock_policies', 'DELETE'),
  false,
  '2) anon/authenticated co 0 quyen va vietqora_api bi thu hoi DELETE tren iqc_hard_lock_policies'
);

select is(
  has_function_privilege('anon', 'app.is_iqc_manager(uuid)', 'EXECUTE')
  or has_function_privilege('authenticated', 'app.is_iqc_manager(uuid)', 'EXECUTE')
  or not has_function_privilege('vietqora_api', 'app.is_iqc_manager(uuid)', 'EXECUTE'),
  false,
  '3) Chi vietqora_api co EXECUTE tren app.is_iqc_manager(uuid)'
);

select is(
  has_function_privilege('anon', 'app.iqc_hard_lock_policies_guard_write()', 'EXECUTE')
  or has_function_privilege('authenticated', 'app.iqc_hard_lock_policies_guard_write()', 'EXECUTE')
  or has_function_privilege('vietqora_api', 'app.iqc_hard_lock_policies_guard_write()', 'EXECUTE'),
  false,
  '4) Ham trigger iqc_hard_lock_policies_guard_write bi thu hoi EXECUTE hoan toan'
);

-- 5-6) Zero-PII CHECK chặn chuỗi HL7 PID| và lý do chỉ có khoảng trắng
select throws_ok(
  $sql$
    insert into public.iqc_hard_lock_policies (tenant_id, enabled, reason, updated_by)
    values ('90000000-0000-4000-8000-00000000000a', false, 'PID|12345|NGUYEN VAN A', '90000000-0000-4000-8000-000000000010')
  $sql$,
  '23514',
  null,
  '5) iqc_hard_lock_policies chan chuoi Zero-PII (PID|)'
);

select throws_ok(
  $sql$
    insert into public.iqc_hard_lock_policies (tenant_id, enabled, reason, updated_by)
    values ('90000000-0000-4000-8000-00000000000a', false, '   ', '90000000-0000-4000-8000-000000000010')
  $sql$,
  '23514',
  null,
  '6) iqc_hard_lock_policies chan ly do rong chi co khoang trang'
);

-- 7-14) Kiểm chứng RLS & RBAC 3 lớp dưới role ứng dụng vietqora_api
create temp table r09 (k text primary key, v text) on commit drop;

do $$
declare
  v_staff_insert_blk boolean := false;
  v_vwr_insert_blk   boolean := false;
  v_qa_insert_ok     boolean := false;
  v_tk_update_ok     boolean := false;
  v_adm_update_ok    boolean := false;
  v_staff_read_val   boolean := null;
  v_staff_update_blk boolean := false;
  v_staff_upd_rows   int     := 0;
  v_b_sees_a         int     := -1;
begin
  execute 'set local role vietqora_api';

  -- LAB_STAFF bị RLS chặn INSERT
  perform set_config('app.current_tenant_id', '90000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   '90000000-0000-4000-8000-000000000013', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  begin
    insert into public.iqc_hard_lock_policies (tenant_id, enabled, reason, updated_by)
    values ('90000000-0000-4000-8000-00000000000a', false, 'KTV thu tat khoa cung', '90000000-0000-4000-8000-000000000013');
  exception when insufficient_privilege then v_staff_insert_blk := true; end;

  -- VIEWER bị RLS chặn INSERT
  perform set_config('app.current_user_id', '90000000-0000-4000-8000-000000000014', true);
  perform set_config('app.is_viewer',       'true', true);

  begin
    insert into public.iqc_hard_lock_policies (tenant_id, enabled, reason, updated_by)
    values ('90000000-0000-4000-8000-00000000000a', false, 'Viewer thu tat khoa cung', '90000000-0000-4000-8000-000000000014');
  exception when insufficient_privilege then v_vwr_insert_blk := true; end;

  -- QA của Lab A được INSERT
  perform set_config('app.current_user_id', '90000000-0000-4000-8000-000000000011', true);
  perform set_config('app.is_viewer',       'false', true);

  insert into public.iqc_hard_lock_policies (tenant_id, enabled, reason, updated_by)
  values ('90000000-0000-4000-8000-00000000000a', false, 'Tam tat trong giai doan chay thu nghiem', '90000000-0000-4000-8000-000000000011');
  v_qa_insert_ok := true;

  -- TRUONG_KHOA của Lab A được UPDATE
  perform set_config('app.current_user_id', '90000000-0000-4000-8000-000000000012', true);

  update public.iqc_hard_lock_policies
  set enabled = true, reason = 'Bat lai sau khi hoan tat hieu chuan', updated_by = '90000000-0000-4000-8000-000000000012'
  where tenant_id = '90000000-0000-4000-8000-00000000000a';
  v_tk_update_ok := found;

  -- LAB_ADMIN của Lab A được UPDATE
  perform set_config('app.current_user_id', '90000000-0000-4000-8000-000000000010', true);

  update public.iqc_hard_lock_policies
  set enabled = false, reason = 'Admin tat tam thoi', updated_by = '90000000-0000-4000-8000-000000000010'
  where tenant_id = '90000000-0000-4000-8000-00000000000a';
  v_adm_update_ok := found;

  -- LAB_STAFF đọc được nhưng bị RLS chặn UPDATE
  perform set_config('app.current_user_id', '90000000-0000-4000-8000-000000000013', true);

  select enabled into v_staff_read_val
  from public.iqc_hard_lock_policies
  where tenant_id = '90000000-0000-4000-8000-00000000000a';

  begin
    update public.iqc_hard_lock_policies
    set enabled = true
    where tenant_id = '90000000-0000-4000-8000-00000000000a';
    get diagnostics v_staff_upd_rows = row_count;
  exception when insufficient_privilege then v_staff_update_blk := true; end;

  -- Cô lập tenant: QA Lab B thấy 0 dòng của Lab A
  perform set_config('app.current_tenant_id', '90000000-0000-4000-8000-00000000000b', true);
  perform set_config('app.current_user_id',   '90000000-0000-4000-8000-000000000015', true);

  select count(*) into v_b_sees_a from public.iqc_hard_lock_policies;

  execute 'reset role';

  insert into r09 values
    ('staff_insert_blk', v_staff_insert_blk::text),
    ('vwr_insert_blk',   v_vwr_insert_blk::text),
    ('qa_insert_ok',     v_qa_insert_ok::text),
    ('tk_update_ok',     v_tk_update_ok::text),
    ('adm_update_ok',    v_adm_update_ok::text),
    ('staff_read_val',   coalesce(v_staff_read_val::text, 'null')),
    ('staff_update_blk', (v_staff_update_blk or v_staff_upd_rows = 0)::text),
    ('b_sees_a',         v_b_sees_a::text);
end;
$$;

select is((select v from r09 where k = 'staff_insert_blk'), 'true',  '7) LAB_STAFF bi RLS chan INSERT iqc_hard_lock_policies (42501)');
select is((select v from r09 where k = 'vwr_insert_blk'),   'true',  '8) VIEWER bi RLS chan INSERT iqc_hard_lock_policies (42501)');
select is((select v from r09 where k = 'qa_insert_ok'),     'true',  '9) QA Lab A duoc phep INSERT chinh sach Hard-Lock');
select is((select v from r09 where k = 'tk_update_ok'),     'true',  '10) TRUONG_KHOA Lab A duoc phep UPDATE chinh sach Hard-Lock');
select is((select v from r09 where k = 'adm_update_ok'),    'true',  '11) LAB_ADMIN Lab A duoc phep UPDATE chinh sach Hard-Lock');
select is((select v from r09 where k = 'staff_read_val'),   'false', '12) LAB_STAFF doc duoc trang thai chinh sach Hard-Lock cua Lab minh');
select is((select v from r09 where k = 'staff_update_blk'), 'true',  '13) LAB_STAFF bi RLS chan UPDATE iqc_hard_lock_policies (42501)');
select is((select v from r09 where k = 'b_sees_a'),         '0',     '14) Co lap tenant: Lab B thay 0 dong chinh sach Hard-Lock cua Lab A');

-- 15) Trigger chặn DELETE cứng ngay cả dưới quyền postgres
select throws_ok(
  $sql$
    delete from public.iqc_hard_lock_policies where tenant_id = '90000000-0000-4000-8000-00000000000a'
  $sql$,
  '42501',
  null,
  '15) Trigger chan DELETE cung tren iqc_hard_lock_policies'
);

select * from finish();

rollback;
