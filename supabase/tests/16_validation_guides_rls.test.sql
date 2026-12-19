-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 16: M29 validation_protocol_guides (RLS & Zero-PII)
-- =============================================================================

begin;
select plan(15);

insert into public.tenants(id, code, name, status) values
  ('16000000-0000-4000-8000-000000000001', 'T16-A', 'Lab guide A', 'ACTIVE'),
  ('16000000-0000-4000-8000-000000000002', 'T16-B', 'Lab guide B', 'ACTIVE');

insert into auth.users(
  instance_id, id, aud, role, email, encrypted_password, email_confirmed_at,
  raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
  confirmation_token, recovery_token, email_change_token_new, email_change
) values
  ('00000000-0000-4000-8000-000000000001', '26000000-0000-4000-8000-000000000001', 'authenticated', 'authenticated', 'gadmin@t16.test',  'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000002', '26000000-0000-4000-8000-000000000002', 'authenticated', 'authenticated', 'gviewer@t16.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000003', '26000000-0000-4000-8000-000000000003', 'authenticated', 'authenticated', 'gstaff@t16.test',  'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000004', '26000000-0000-4000-8000-000000000004', 'authenticated', 'authenticated', 'geditor@t16.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000005', '26000000-0000-4000-8000-000000000005', 'authenticated', 'authenticated', 'gqa@t16.test',     'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000006', '26000000-0000-4000-8000-000000000006', 'authenticated', 'authenticated', 'gsuper@t16.test',  'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users(id, tenant_id, email, employee_code, full_name, role, scoped_permissions) values
  ('26000000-0000-4000-8000-000000000001', '16000000-0000-4000-8000-000000000001', 'gadmin@t16.test',  'T16ADM', 'Admin',  'LAB_ADMIN',   '{}'),
  ('26000000-0000-4000-8000-000000000002', '16000000-0000-4000-8000-000000000001', 'gviewer@t16.test', 'T16VWR', 'Viewer', 'VIEWER',      '{}'),
  ('26000000-0000-4000-8000-000000000003', '16000000-0000-4000-8000-000000000001', 'gstaff@t16.test',  'T16STF', 'Staff',  'LAB_STAFF',   '{}'),
  ('26000000-0000-4000-8000-000000000004', '16000000-0000-4000-8000-000000000001', 'geditor@t16.test', 'T16EDT', 'Editor', 'LAB_STAFF',   '{"validation_guide_editor":true}'),
  ('26000000-0000-4000-8000-000000000005', '16000000-0000-4000-8000-000000000001', 'gqa@t16.test',     'T16QA',  'QA',     'QA',          '{}'),
  ('26000000-0000-4000-8000-000000000006', '16000000-0000-4000-8000-000000000002', 'gsuper@t16.test',  'T16SUP', 'Super',  'SUPER_ADMIN', '{}');

insert into public.validation_protocol_guides(
  id, tenant_id, protocol_code, section_ref, sample_prep_title,
  principles_json, records_to_keep_json, video_title, video_duration_hint, updated_by
) values (
  '36000000-0000-4000-8000-000000000002', '16000000-0000-4000-8000-000000000001',
  'EP15_A3', 'CLSI EP15-A3', 'Chuẩn bị mẫu', '["Mẫu tổng hợp"]', '["Kết quả QC"]',
  'Hướng dẫn tổng hợp', '5 phút', '26000000-0000-4000-8000-000000000001'
);

insert into public.evidence_files(
  id, tenant_id, owner_module, owner_id, slot_code, file_name, mime_type,
  file_size_bytes, s3_key, sha256, uploaded_by
) values (
  '36000000-0000-4000-8000-000000000001', '16000000-0000-4000-8000-000000000001',
  'MOD-002', '36000000-0000-4000-8000-000000000002', 'VALIDATION_GUIDE_VIDEO',
  'guide.mp4', 'video/mp4', 12,
  '16000000-0000-4000-8000-000000000001/MOD-002/36000000-0000-4000-8000-000000000001.mp4',
  repeat('a', 64), '26000000-0000-4000-8000-000000000001'
);

update public.validation_protocol_guides
   set video_source_type = 'UPLOAD',
       video_file_id = '36000000-0000-4000-8000-000000000001'
 where tenant_id = '16000000-0000-4000-8000-000000000001';

-- 1..2: FORCE RLS & chặn anon
select ok(
  (select relrowsecurity and relforcerowsecurity from pg_class where oid = 'public.validation_protocol_guides'::regclass),
  'FORCE RLS được bật'
);
select is(has_table_privilege('anon', 'public.validation_protocol_guides', 'SELECT'), false, 'anon không có quyền trực tiếp');

-- 3..6: VIEWER đọc được nhưng bị chặn INSERT/UPDATE/DELETE
do $$
declare v_read int; v_del int;
begin
  perform set_config('app.current_tenant_id', '16000000-0000-4000-8000-000000000001', true);
  perform set_config('app.current_user_id', '26000000-0000-4000-8000-000000000002', true);
  perform set_config('app.is_viewer', 'true', true);
  perform set_config('app.is_super', 'false', true);
  perform set_config('app.permission_flags', '', true);
  set local role vietqora_api;
  select count(*)::int into v_read from public.validation_protocol_guides;
  delete from public.validation_protocol_guides where protocol_code = 'EP15_A3';
  get diagnostics v_del = row_count;
  reset role;
  perform set_config('test.m29_vwr_read', v_read::text, true);
  perform set_config('test.m29_vwr_del', v_del::text, true);
end $$;
select is(current_setting('test.m29_vwr_read')::int, 1, 'VIEWER đọc được guide trong Lab mình');
select is(current_setting('test.m29_vwr_del')::int, 0, 'VIEWER không DELETE được guide');
select throws_ok(
  $sql$
    set local role vietqora_api;
    insert into public.validation_protocol_guides(tenant_id,protocol_code,section_ref,sample_prep_title,principles_json,records_to_keep_json,video_title,video_duration_hint,updated_by)
    values('16000000-0000-4000-8000-000000000001','EP06_ED2','ref','prep','["p"]','["r"]','v','5','26000000-0000-4000-8000-000000000002');
  $sql$,
  '42501', null, 'VIEWER không INSERT được'
);
select throws_ok(
  $sql$
    set local role vietqora_api;
    update public.validation_protocol_guides set section_ref='blocked' where protocol_code='EP15_A3';
  $sql$,
  '42501', null, 'VIEWER không UPDATE được'
);

-- 7: Cross-tenant Lab B không đọc được Lab A
do $$
declare v_cross int;
begin
  perform set_config('app.current_tenant_id', '16000000-0000-4000-8000-000000000002', true);
  perform set_config('app.current_user_id', '26000000-0000-4000-8000-000000000001', true);
  perform set_config('app.is_viewer', 'false', true);
  perform set_config('app.is_super', 'false', true);
  set local role vietqora_api;
  select count(*)::int into v_cross from public.validation_protocol_guides where id = '36000000-0000-4000-8000-000000000002';
  reset role;
  perform set_config('test.m29_cross', v_cross::text, true);
end $$;
select is(current_setting('test.m29_cross')::int, 0, 'Lab B không đọc được guide của Lab A');

-- 8: LAB_STAFF không có cờ biên tập bị chặn INSERT
select set_config('app.current_tenant_id', '16000000-0000-4000-8000-000000000001', true);
select set_config('app.current_user_id', '26000000-0000-4000-8000-000000000003', true);
select set_config('app.is_viewer', 'false', true);
select set_config('app.is_super', 'false', true);
select throws_ok(
  $sql$
    set local role vietqora_api;
    insert into public.validation_protocol_guides(tenant_id,protocol_code,section_ref,sample_prep_title,principles_json,records_to_keep_json,video_title,video_duration_hint,updated_by)
    values('16000000-0000-4000-8000-000000000001','EP06_ED2','ref','prep','["p"]','["r"]','v','5','26000000-0000-4000-8000-000000000003');
  $sql$,
  '42501', null, 'LAB_STAFF không cờ không INSERT được'
);

-- 9..11: LAB_STAFF có cờ validation_guide_editor INSERT / Zero-PII / DELETE
do $$
declare v_ins int;
begin
  perform set_config('app.current_user_id', '26000000-0000-4000-8000-000000000004', true);
  set local role vietqora_api;
  insert into public.validation_protocol_guides(tenant_id, protocol_code, section_ref, sample_prep_title, principles_json, records_to_keep_json, video_title, video_duration_hint, updated_by)
    values('16000000-0000-4000-8000-000000000001', 'EP06_ED2', 'ref', 'prep', '["p"]', '["r"]', 'v', '5', '26000000-0000-4000-8000-000000000004');
  select count(*)::int into v_ins from public.validation_protocol_guides where protocol_code = 'EP06_ED2';
  reset role;
  perform set_config('test.m29_ed_ins', v_ins::text, true);
end $$;
select is(current_setting('test.m29_ed_ins')::int, 1, 'LAB_STAFF được ủy quyền INSERT');
select throws_ok(
  $sql$
    set local role vietqora_api;
    update public.validation_protocol_guides set section_ref='Patient PID|1||' where protocol_code='EP06_ED2';
  $sql$,
  '23514', null, 'Zero-PII ngăn nội dung định danh'
);
do $$
declare v_rem int;
begin
  set local role vietqora_api;
  delete from public.validation_protocol_guides where protocol_code = 'EP06_ED2';
  select count(*)::int into v_rem from public.validation_protocol_guides where protocol_code = 'EP06_ED2';
  reset role;
  perform set_config('test.m29_ed_del', v_rem::text, true);
end $$;
select is(current_setting('test.m29_ed_del')::int, 0, 'LAB_STAFF được ủy quyền DELETE');

-- 12: Xóa guide gắn video_file_id không xóa evidence_files
do $$
declare v_ev int;
begin
  perform set_config('app.current_user_id', '26000000-0000-4000-8000-000000000001', true);
  set local role vietqora_api;
  delete from public.validation_protocol_guides where protocol_code = 'EP15_A3';
  select count(*)::int into v_ev from public.evidence_files where id = '36000000-0000-4000-8000-000000000001';
  reset role;
  perform set_config('test.m29_ev', v_ev::text, true);
end $$;
select is(current_setting('test.m29_ev')::int, 1, 'xóa guide không xóa tệp bằng chứng đã gắn');

-- 13..14: QA ghi & xóa được guide
do $$
declare v_qa_ins int; v_qa_rem int;
begin
  perform set_config('app.current_user_id', '26000000-0000-4000-8000-000000000005', true);
  set local role vietqora_api;
  insert into public.validation_protocol_guides(tenant_id, protocol_code, section_ref, sample_prep_title, principles_json, records_to_keep_json, video_title, video_duration_hint, updated_by)
    values('16000000-0000-4000-8000-000000000001', 'EP17_A2', 'ref', 'prep', '["p"]', '["r"]', 'v', '5', '26000000-0000-4000-8000-000000000005');
  select count(*)::int into v_qa_ins from public.validation_protocol_guides where protocol_code = 'EP17_A2';
  delete from public.validation_protocol_guides where protocol_code = 'EP17_A2';
  select count(*)::int into v_qa_rem from public.validation_protocol_guides where protocol_code = 'EP17_A2';
  reset role;
  perform set_config('test.m29_qa_ins', v_qa_ins::text, true);
  perform set_config('test.m29_qa_rem', v_qa_rem::text, true);
end $$;
select is(current_setting('test.m29_qa_ins')::int, 1, 'QA được ghi guide');
select is(current_setting('test.m29_qa_rem')::int, 0, 'QA được xóa guide');

-- 15: SUPER_ADMIN vào Lab qua Super Lab Switcher ghi được guide
do $$
declare v_sup int;
begin
  perform set_config('app.current_user_id', '26000000-0000-4000-8000-000000000006', true);
  perform set_config('app.is_super', 'true', true);
  set local role vietqora_api;
  insert into public.validation_protocol_guides(tenant_id, protocol_code, section_ref, sample_prep_title, principles_json, records_to_keep_json, video_title, video_duration_hint, updated_by)
    values('16000000-0000-4000-8000-000000000001', 'EP09C', 'ref', 'prep', '["p"]', '["r"]', 'v', '5', '26000000-0000-4000-8000-000000000006');
  select count(*)::int into v_sup from public.validation_protocol_guides where protocol_code = 'EP09C';
  reset role;
  perform set_config('test.m29_sup', v_sup::text, true);
end $$;
select is(current_setting('test.m29_sup')::int, 1, 'SUPER_ADMIN vào Lab qua Super Lab Switcher ghi được guide');

select * from finish();
rollback;
