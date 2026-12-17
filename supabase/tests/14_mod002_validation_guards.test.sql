-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 14: M27 MOD-002 Validation Dossiers & Studies Guards
-- =============================================================================

begin;
select plan(48);

insert into public.tenants (id, code, name, status) values
  ('d2000000-0000-4000-8000-00000000000a', 'M27-A', 'M27 Lab A', 'ACTIVE'),
  ('d2000000-0000-4000-8000-00000000000b', 'M27-B', 'M27 Lab B', 'ACTIVE');

insert into auth.users (instance_id, id, aud, role, email, encrypted_password,
  email_confirmed_at, raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
  confirmation_token, recovery_token, email_change_token_new, email_change) values
  ('00000000-0000-0000-0000-000000000000', 'd2100000-0000-4000-8000-000000000001', 'authenticated', 'authenticated', 'm27.staff@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', 'd2100000-0000-4000-8000-000000000002', 'authenticated', 'authenticated', 'm27.approver@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', 'd2100000-0000-4000-8000-000000000003', 'authenticated', 'authenticated', 'm27.reopener@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', 'd2100000-0000-4000-8000-000000000004', 'authenticated', 'authenticated', 'm27.viewer@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', 'd2100000-0000-4000-8000-00000000000b', 'authenticated', 'authenticated', 'm27.labb@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role, permission_flags) values
  ('d2100000-0000-4000-8000-000000000001', 'd2000000-0000-4000-8000-00000000000a', 'm27.staff@vietqora.test',    'M27-STF', 'M27 Staff',    'LAB_STAFF',   '{}'::text[]),
  ('d2100000-0000-4000-8000-000000000002', 'd2000000-0000-4000-8000-00000000000a', 'm27.approver@vietqora.test', 'M27-APR', 'M27 Approver', 'TRUONG_KHOA', array['APPROVE_VALIDATION_DOSSIER']),
  ('d2100000-0000-4000-8000-000000000003', 'd2000000-0000-4000-8000-00000000000a', 'm27.reopener@vietqora.test', 'M27-REO', 'M27 Reopener', 'TRUONG_KHOA', array['REOPEN_LOCKED_PERIOD']),
  ('d2100000-0000-4000-8000-000000000004', 'd2000000-0000-4000-8000-00000000000a', 'm27.viewer@vietqora.test',   'M27-VWR', 'M27 Viewer',   'VIEWER',      '{}'::text[]),
  ('d2100000-0000-4000-8000-00000000000b', 'd2000000-0000-4000-8000-00000000000b', 'm27.labb@vietqora.test',     'M27-B',   'M27 Admin B',  'LAB_ADMIN',   '{}'::text[]);

insert into public.capa_tickets (id, tenant_id, ticket_code, source_type) values
  ('d2400000-0000-4000-8000-00000000000a', 'd2000000-0000-4000-8000-00000000000a', 'M27-CAPA-A', 'ANALYTICAL'),
  ('d2400000-0000-4000-8000-00000000000b', 'd2000000-0000-4000-8000-00000000000b', 'M27-CAPA-B', 'ANALYTICAL');

-- 1-11) Metadata, quyền bảng/hàm và SECURITY DEFINER search_path
select has_column('public', 'validation_dossiers', 'title', 'validation_dossiers có cột title');
select has_column('public', 'validation_dossiers', 'notes', 'validation_dossiers có cột notes');
select has_column('public', 'validation_dossiers', 'reopen_reason', 'validation_dossiers có cột reopen_reason');
select has_column('public', 'validation_dossiers', 'capa_ticket_id', 'validation_dossiers có cột capa_ticket_id');
select has_column('public', 'validation_studies', 'display_order', 'validation_studies có cột display_order');
select has_column('public', 'validation_studies', 'engine_version', 'validation_studies có cột engine_version');
select is(has_table_privilege('vietqora_api', 'public.validation_dossiers', 'DELETE'), false, 'vietqora_api không có DELETE trên validation_dossiers');
select is(has_table_privilege('anon', 'public.validation_dossiers', 'SELECT') or has_table_privilege('authenticated', 'public.validation_studies', 'SELECT'), false, 'anon/authenticated có 0 quyền trên 2 bảng MOD-002');
select is(has_function_privilege('public', 'app.validation_dossiers_guard_lock()', 'EXECUTE') or has_function_privilege('anon', 'app.validation_studies_guard_dossier_locked()', 'EXECUTE'), false, 'public/anon có 0 quyền EXECUTE hàm trigger');
select ok((select prosecdef and proconfig @> array['search_path=pg_catalog, public, app'] from pg_proc where proname = 'validation_dossiers_guard_lock' and pronamespace = 'app'::regnamespace limit 1), 'validation_dossiers_guard_lock SECURITY DEFINER + search_path cố định');
select ok((select prosecdef and proconfig @> array['search_path=pg_catalog, public, app'] from pg_proc where proname = 'validation_studies_guard_dossier_locked' and pronamespace = 'app'::regnamespace limit 1), 'validation_studies_guard_dossier_locked SECURITY DEFINER + search_path cố định');

-- 12-21) Composite FK chéo tenant, Zero-PII (kể cả multiline JSONB & CCCD ngăn cách) & không dương tính giả
select throws_ok($sql$
  insert into public.validation_dossiers (tenant_id, dossier_code, target_type, created_by)
  values ('d2000000-0000-4000-8000-00000000000a', 'VAL-XUSR', 'METHOD', 'd2100000-0000-4000-8000-00000000000b')
$sql$, '23503', null, 'FK kép created_by chéo tenant bị chặn');

select throws_ok($sql$
  insert into public.validation_dossiers (tenant_id, dossier_code, target_type, approved_by)
  values ('d2000000-0000-4000-8000-00000000000a', 'VAL-XAPR', 'METHOD', 'd2100000-0000-4000-8000-00000000000b')
$sql$, '23503', null, 'FK kép approved_by chéo tenant bị chặn');

select throws_ok($sql$
  insert into public.validation_dossiers (tenant_id, dossier_code, target_type, capa_ticket_id)
  values ('d2000000-0000-4000-8000-00000000000a', 'VAL-XCAPA', 'METHOD', 'd2400000-0000-4000-8000-00000000000b')
$sql$, '23503', null, 'FK kép capa_ticket_id chéo tenant bị chặn');

select throws_ok($sql$
  insert into public.validation_dossiers (tenant_id, dossier_code, title, target_type)
  values ('d2000000-0000-4000-8000-00000000000a', 'VAL-PII1', 'BN 0912345678', 'METHOD')
$sql$, '23514', null, 'Zero-PII chặn SĐT VN trên title');

select throws_ok($sql$
  insert into public.validation_dossiers (tenant_id, dossier_code, target_type, notes)
  values ('d2000000-0000-4000-8000-00000000000a', 'VAL-PII2', 'METHOD', 'CCCD 079 095 001 234')
$sql$, '23514', null, 'Zero-PII chặn CCCD ngăn cách trên notes');

select throws_ok($sql$
  insert into public.validation_dossiers (tenant_id, dossier_code, target_type, reopen_reason)
  values ('d2000000-0000-4000-8000-00000000000a', 'VAL-PII3', 'METHOD', 'PID|1||BN001')
$sql$, '23514', null, 'Zero-PII chặn HL7 PID| trên reopen_reason');

select throws_ok($sql$
  insert into public.validation_dossiers (tenant_id, dossier_code, target_type, notes)
  values ('d2000000-0000-4000-8000-00000000000a', 'VAL-PII4', 'METHOD', E'line1\rP|1|BN')
$sql$, '23514', null, 'Zero-PII chặn ASTM \rP| trên notes');

select ok(app.validation_text_is_zero_pii('Mở lại ngày 09/12/2026 14:30 — u_c=0.09433981132056604 ref d2500000-0000-4000-8000-000000000001'), 'Không dương tính giả với ngày giờ VN, float64 và UUID');
select ok(app.validation_text_is_zero_pii('slope=84.912345678'), 'Không dương tính giả với float64 dạng 84.9xxxxxxxx');
select is(app.validation_text_is_zero_pii('{"raw":"MSH|^~\\&|LIS\\rPID|1||BN001"}'), false, 'Chặn HL7 \\rPID| đa dòng đã escape trong JSONB');
select is(app.validation_text_is_zero_pii('{"raw":"H|\\^&|\\nP|1||BN001"}'), false, 'Chặn ASTM \\nP| đa dòng đã escape trong JSONB');
select is(app.validation_text_is_zero_pii('LH 091.234.5678'), false, 'Zero-PII chặn SĐT VN ngăn cách bằng dấu chấm (3-3-4)');
select is(app.validation_text_is_zero_pii('LH 09.12.34.56.78'), false, 'Zero-PII chặn SĐT VN ngăn cách bằng dấu chấm (2-2-2-2-2)');
select is(app.validation_text_is_zero_pii('CCCD 079.095.001.234'), false, 'Zero-PII chặn CCCD 12 số ngăn cách bằng dấu chấm');

-- 22-40) Hành vi thật dưới SET LOCAL ROLE vietqora_api
create temp table t14 (k text primary key, v text) on commit drop;
grant insert on t14 to vietqora_api;

do $$
declare
  v_ok   boolean;
  v_cnt  int;
  v_hash text;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', 'd2000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   'd2100000-0000-4000-8000-000000000001', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  insert into public.validation_dossiers (id, tenant_id, dossier_code, title, target_type, status, capa_ticket_id, created_by)
  values ('d2500000-0000-4000-8000-000000000001', 'd2000000-0000-4000-8000-00000000000a', 'VAL-M27-01', 'XNGTSD Glucose AU480', 'METHOD', 'REVIEW', 'd2400000-0000-4000-8000-00000000000a', 'd2100000-0000-4000-8000-000000000001');

  -- LAB_STAFF bị chặn giả mạo metadata phê duyệt/hash ở DRAFT/REVIEW
  v_ok := false;
  begin
    update public.validation_dossiers
       set approved_by = 'd2100000-0000-4000-8000-000000000002', integrity_hash = repeat('b', 64)
     where id = 'd2500000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('staff_forge_meta_blocked', v_ok::text);

  -- 22) Chặn chốt hồ sơ 0 study
  perform set_config('app.current_user_id',  'd2100000-0000-4000-8000-000000000002', true);
  perform set_config('app.permission_flags', 'APPROVE_VALIDATION_DOSSIER', true);
  v_ok := false;
  begin
    update public.validation_dossiers
       set status = 'LOCKED', integrity_hash = repeat('a', 64), overall_verdict = 'PASS',
           approved_by = 'd2100000-0000-4000-8000-000000000002', approved_at = now()
     where id = 'd2500000-0000-4000-8000-000000000001';
  exception when raise_exception then v_ok := true; end;
  insert into t14 values ('lock_0_study', v_ok::text);

  -- 23) Chặn chốt hồ sơ còn study is_sample_data = true
  insert into public.validation_studies (id, tenant_id, dossier_id, protocol_code, is_sample_data, verdict, display_order, engine_version)
  values ('d2600000-0000-4000-8000-000000000001', 'd2000000-0000-4000-8000-00000000000a', 'd2500000-0000-4000-8000-000000000001', 'EP15_A3', true, 'PASS', 1, 'vietqora-calc-engine/0.1.0');

  v_ok := false;
  begin
    update public.validation_dossiers
       set status = 'LOCKED', integrity_hash = repeat('a', 64), overall_verdict = 'PASS',
           approved_by = 'd2100000-0000-4000-8000-000000000002', approved_at = now()
     where id = 'd2500000-0000-4000-8000-000000000001';
  exception when raise_exception then v_ok := true; end;
  insert into t14 values ('lock_sample_data', v_ok::text);

  update public.validation_studies set is_sample_data = false where id = 'd2600000-0000-4000-8000-000000000001';

  -- 24-26) Chặn thiếu hash, thiếu metadata duyệt, và thiếu cờ APPROVE_VALIDATION_DOSSIER
  v_ok := false;
  begin
    update public.validation_dossiers set status = 'LOCKED', overall_verdict = 'PASS', approved_by = 'd2100000-0000-4000-8000-000000000002', approved_at = now()
     where id = 'd2500000-0000-4000-8000-000000000001';
  exception when raise_exception then v_ok := true; end;
  insert into t14 values ('lock_no_hash', v_ok::text);

  v_ok := false;
  begin
    update public.validation_dossiers set status = 'LOCKED', integrity_hash = repeat('a', 64)
     where id = 'd2500000-0000-4000-8000-000000000001';
  exception when raise_exception then v_ok := true; end;
  insert into t14 values ('lock_no_meta', v_ok::text);

  perform set_config('app.current_user_id',  'd2100000-0000-4000-8000-000000000001', true);
  perform set_config('app.permission_flags', '', true);
  v_ok := false;
  begin
    update public.validation_dossiers set status = 'LOCKED', integrity_hash = repeat('a', 64), overall_verdict = 'PASS', approved_by = 'd2100000-0000-4000-8000-000000000002', approved_at = now()
     where id = 'd2500000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('lock_no_flag', v_ok::text);

  -- 27) Hồ sơ APPROVED: LAB_STAFF bị chặn sửa dossier lẫn study con
  perform set_config('app.current_user_id',  'd2100000-0000-4000-8000-000000000002', true);
  perform set_config('app.permission_flags', 'APPROVE_VALIDATION_DOSSIER', true);
  update public.validation_dossiers set status = 'APPROVED', overall_verdict = 'PASS', approved_by = 'd2100000-0000-4000-8000-000000000002', approved_at = now()
   where id = 'd2500000-0000-4000-8000-000000000001';

  perform set_config('app.current_user_id',  'd2100000-0000-4000-8000-000000000001', true);
  perform set_config('app.permission_flags', '', true);
  v_ok := false;
  begin
    update public.validation_dossiers set title = 'Tamper Approved' where id = 'd2500000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('approved_staff_blocked', v_ok::text);

  v_ok := false;
  begin
    update public.validation_studies set verdict = 'FAIL' where id = 'd2600000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('approved_study_blocked', v_ok::text);

  -- 28) Approver chốt LOCKED hợp lệ
  perform set_config('app.current_user_id',  'd2100000-0000-4000-8000-000000000002', true);
  perform set_config('app.permission_flags', 'APPROVE_VALIDATION_DOSSIER', true);
  update public.validation_dossiers set status = 'LOCKED', integrity_hash = repeat('a', 64)
   where id = 'd2500000-0000-4000-8000-000000000001';
  insert into t14 values ('lock_ok', (select status from public.validation_dossiers where id = 'd2500000-0000-4000-8000-000000000001'));

  -- 29-31) Bất biến sau LOCKED: chặn UPDATE dossier, INSERT/DELETE study
  v_ok := false;
  begin
    update public.validation_dossiers set title = 'Tamper' where id = 'd2500000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('locked_upd_dossier', v_ok::text);

  v_ok := false;
  begin
    insert into public.validation_studies (tenant_id, dossier_id, protocol_code)
    values ('d2000000-0000-4000-8000-00000000000a', 'd2500000-0000-4000-8000-000000000001', 'EP06_ED2');
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('locked_ins_study', v_ok::text);

  v_ok := false;
  begin
    delete from public.validation_studies where id = 'd2600000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('locked_del_study', v_ok::text);

  -- 32-35) Reopen: chặn thiếu cờ, chặn lý do rỗng, thành công & tự xóa integrity_hash cũ
  v_ok := false;
  begin
    update public.validation_dossiers set status = 'REVIEW', reopen_reason = 'Bo sung so lieu'
     where id = 'd2500000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('reopen_no_flag', v_ok::text);

  perform set_config('app.current_user_id',  'd2100000-0000-4000-8000-000000000003', true);
  perform set_config('app.permission_flags', 'REOPEN_LOCKED_PERIOD', true);
  v_ok := false;
  begin
    update public.validation_dossiers set status = 'REVIEW', reopen_reason = '   '
     where id = 'd2500000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('reopen_blank_reason', v_ok::text);

  update public.validation_dossiers set status = 'REVIEW', reopen_reason = 'Mo lai de cap nhat EP06'
   where id = 'd2500000-0000-4000-8000-000000000001'
   returning integrity_hash into v_hash;
  insert into t14 values ('reopen_ok', (select status from public.validation_dossiers where id = 'd2500000-0000-4000-8000-000000000001'));
  insert into t14 values ('reopen_clears_hash', (v_hash is null)::text);

  -- REJECTED: Approver từ chối; LAB_STAFF bị chặn hạ trạng thái lẫn sửa study con
  perform set_config('app.current_user_id',  'd2100000-0000-4000-8000-000000000002', true);
  perform set_config('app.permission_flags', 'APPROVE_VALIDATION_DOSSIER', true);
  update public.validation_dossiers set status = 'REJECTED' where id = 'd2500000-0000-4000-8000-000000000001';

  perform set_config('app.current_user_id',  'd2100000-0000-4000-8000-000000000001', true);
  perform set_config('app.permission_flags', '', true);
  v_ok := false;
  begin
    update public.validation_dossiers set status = 'DRAFT' where id = 'd2500000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('rejected_staff_blocked', v_ok::text);

  v_ok := false;
  begin
    update public.validation_studies set verdict = 'FAIL' where id = 'd2600000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('rejected_study_blocked', v_ok::text);

  -- 36-37) Cross-tenant Lab B thấy 0 dòng và bị chặn chèn study vào hồ sơ Lab A (chống oracle)
  perform set_config('app.current_tenant_id', 'd2000000-0000-4000-8000-00000000000b', true);
  perform set_config('app.current_user_id',   'd2100000-0000-4000-8000-00000000000b', true);
  perform set_config('app.permission_flags',  '', true);
  select count(*) into v_cnt from public.validation_dossiers where id = 'd2500000-0000-4000-8000-000000000001';
  insert into t14 values ('cross_tenant_zero', (v_cnt = 0)::text);

  v_ok := false;
  begin
    insert into public.validation_studies (tenant_id, dossier_id, protocol_code)
    values ('d2000000-0000-4000-8000-00000000000a', 'd2500000-0000-4000-8000-000000000001', 'EP06_ED2');
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('cross_tenant_oracle_blocked', v_ok::text);

  -- 38) VIEWER chỉ đọc
  perform set_config('app.current_tenant_id', 'd2000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   'd2100000-0000-4000-8000-000000000004', true);
  perform set_config('app.is_viewer',         'true', true);
  select count(*) into v_cnt from public.validation_dossiers where id = 'd2500000-0000-4000-8000-000000000001';
  v_ok := false;
  begin
    insert into public.validation_dossiers (tenant_id, dossier_code, target_type)
    values ('d2000000-0000-4000-8000-00000000000a', 'VAL-VWR', 'METHOD');
  exception when insufficient_privilege then v_ok := true; end;
  execute 'reset role';
  insert into t14 values ('viewer_ro', (v_cnt = 1 and v_ok)::text);

  -- 39-40) Trigger chặn hard DELETE & TRUNCATE (kể cả dưới postgres)
  v_ok := false;
  begin
    delete from public.validation_dossiers where id = 'd2500000-0000-4000-8000-000000000001';
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('forbid_delete', v_ok::text);

  v_ok := false;
  begin
    truncate public.validation_dossiers cascade;
  exception when insufficient_privilege then v_ok := true; end;
  insert into t14 values ('forbid_truncate', v_ok::text);
end;
$$;

select is((select v from t14 where k = 'staff_forge_meta_blocked'),    'true',   'LAB_STAFF bị chặn giả mạo approved_by/integrity_hash ở REVIEW');
select is((select v from t14 where k = 'lock_0_study'),                'true',   'Chặn chốt hồ sơ 0 study');
select is((select v from t14 where k = 'lock_sample_data'),            'true',   'Chặn chốt hồ sơ còn is_sample_data = true');
select is((select v from t14 where k = 'lock_no_hash'),                'true',   'Chặn chốt hồ sơ thiếu integrity_hash');
select is((select v from t14 where k = 'lock_no_meta'),                'true',   'Chặn chốt hồ sơ thiếu approved_by/approved_at/overall_verdict');
select is((select v from t14 where k = 'lock_no_flag'),                'true',   'Chặn chốt hồ sơ thiếu cờ APPROVE_VALIDATION_DOSSIER');
select is((select v from t14 where k = 'approved_staff_blocked'),      'true',   'LAB_STAFF bị chặn sửa hồ sơ đã APPROVED');
select is((select v from t14 where k = 'approved_study_blocked'),      'true',   'LAB_STAFF bị chặn sửa study con thuộc hồ sơ APPROVED');
select is((select v from t14 where k = 'lock_ok'),                     'LOCKED', 'Approver chốt LOCKED thành công khi đủ điều kiện');
select is((select v from t14 where k = 'locked_upd_dossier'),          'true',   'Chặn UPDATE validation_dossiers sau LOCKED');
select is((select v from t14 where k = 'locked_ins_study'),            'true',   'Chặn INSERT validation_studies thuộc hồ sơ LOCKED');
select is((select v from t14 where k = 'locked_del_study'),            'true',   'Chặn DELETE validation_studies thuộc hồ sơ LOCKED');
select is((select v from t14 where k = 'reopen_no_flag'),              'true',   'Chặn mở lại LOCKED khi thiếu REOPEN_LOCKED_PERIOD');
select is((select v from t14 where k = 'reopen_blank_reason'),         'true',   'Chặn mở lại LOCKED khi reopen_reason rỗng');
select is((select v from t14 where k = 'reopen_ok'),                   'REVIEW', 'Mở lại LOCKED thành công với cờ và reopen_reason');
select is((select v from t14 where k = 'reopen_clears_hash'),          'true',   'Mở lại LOCKED tự xóa integrity_hash cũ chống tái dùng hash');
select is((select v from t14 where k = 'rejected_staff_blocked'),      'true',   'LAB_STAFF bị chặn lật hồ sơ REJECTED về DRAFT');
select is((select v from t14 where k = 'rejected_study_blocked'),      'true',   'LAB_STAFF bị chặn sửa study con thuộc hồ sơ REJECTED');
select is((select v from t14 where k = 'cross_tenant_zero'),           'true',   'Cross-tenant: Lab B thấy 0 hồ sơ của Lab A');
select is((select v from t14 where k = 'cross_tenant_oracle_blocked'), 'true',   'Chặn cross-tenant study INSERT oracle dưới SECURITY DEFINER');
select is((select v from t14 where k = 'viewer_ro'),                   'true',   'VIEWER đọc được nhưng bị chặn ghi');
select is((select v from t14 where k = 'forbid_delete'),               'true',   'Trigger chặn hard DELETE trên validation_dossiers');
select is((select v from t14 where k = 'forbid_truncate'),             'true',   'Trigger chặn TRUNCATE trên validation_dossiers');

select * from finish();
rollback;
