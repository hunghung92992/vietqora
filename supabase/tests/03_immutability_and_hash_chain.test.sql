-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 03: Bất biến Audit/Kho & Khóa Hồ sơ LOCKED / Sample Data
-- Chạy bằng: npx -y supabase test db
-- =============================================================================

begin;

select plan(17);

-- Dữ liệu mồi
insert into public.tenants (id, code, name, status) values
  ('30000000-0000-4000-8000-000000000001', 'T03-LAB', 'Phong xet nghiem T03', 'ACTIVE');

insert into auth.users (instance_id, id, aud, role, email, encrypted_password, email_confirmed_at, raw_app_meta_data, raw_user_meta_data, created_at, updated_at, confirmation_token, recovery_token, email_change_token_new, email_change) values
  ('00000000-0000-0000-0000-000000000000', '30000000-0000-4000-8000-000000000010', 'authenticated', 'authenticated', 't03.qa@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '30000000-0000-4000-8000-000000000011', 'authenticated', 'authenticated', 't03.tk@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role, permission_flags) values
  ('30000000-0000-4000-8000-000000000010', '30000000-0000-4000-8000-000000000001', 't03.qa@vietqora.test', 'QA-T03', 'QA T03', 'QA', '{}'::text[]),
  ('30000000-0000-4000-8000-000000000011', '30000000-0000-4000-8000-000000000001', 't03.tk@vietqora.test', 'TK-T03', 'Truong Khoa T03', 'TRUONG_KHOA', array['REOPEN_LOCKED_PERIOD']);

insert into public.inventory_items (id, tenant_id, sku_code, name, unit) values
  ('30000000-0000-4000-8000-000000000020', '30000000-0000-4000-8000-000000000001', 'SKU-T03', 'Hoa chat T03', 'Hop');

insert into public.inventory_lots (id, tenant_id, item_id, item_name, lot_number, expiry_date, qty_on_hand, qc_status) values
  ('30000000-0000-4000-8000-000000000021', '30000000-0000-4000-8000-000000000001', '30000000-0000-4000-8000-000000000020', 'Hoa chat T03', 'LOT-T03', current_date + 180, 10, 'ACCEPTED');

insert into public.audit_logs (tenant_id, actor_id, module_code, action, prev_hash, current_hash) values
  ('30000000-0000-4000-8000-000000000001', '30000000-0000-4000-8000-000000000010', 'MOD-018', 'TEST_EVENT', repeat('0', 64), repeat('a', 64));

insert into public.inv_stock_transactions (id, tenant_id, lot_id, tx_type, qty_delta, actor_id) values
  ('30000000-0000-4000-8000-000000000022', '30000000-0000-4000-8000-000000000001', '30000000-0000-4000-8000-000000000021', 'IMPORT', 5, '30000000-0000-4000-8000-000000000010');

-- 1-4) CREATE RULE chặn UPDATE/DELETE trên audit_logs & inv_stock_transactions (kể cả dưới role postgres)
create temp table r (k text primary key, v text) on commit drop;

do $$
declare
  v_n int;
  v_action text;
  v_cnt int;
begin
  update public.audit_logs set action = 'TAMPERED' where tenant_id = '30000000-0000-4000-8000-000000000001';
  get diagnostics v_n = row_count;
  select action into v_action from public.audit_logs where tenant_id = '30000000-0000-4000-8000-000000000001' limit 1;
  insert into r values ('audit_upd_rows', v_n::text), ('audit_action', v_action);

  delete from public.audit_logs where tenant_id = '30000000-0000-4000-8000-000000000001';
  get diagnostics v_n = row_count;
  select count(*) into v_cnt from public.audit_logs where tenant_id = '30000000-0000-4000-8000-000000000001';
  insert into r values ('audit_del_rows', v_n::text), ('audit_cnt', v_cnt::text);

  update public.inv_stock_transactions set reason = 'TAMPERED' where id = '30000000-0000-4000-8000-000000000022';
  get diagnostics v_n = row_count;
  insert into r values ('inv_upd_rows', v_n::text);

  delete from public.inv_stock_transactions where id = '30000000-0000-4000-8000-000000000022';
  get diagnostics v_n = row_count;
  select count(*) into v_cnt from public.inv_stock_transactions where id = '30000000-0000-4000-8000-000000000022';
  insert into r values ('inv_del_rows', v_n::text), ('inv_cnt', v_cnt::text);
end;
$$;

select is((select v from r where k = 'audit_upd_rows'), '0', 'CREATE RULE: UPDATE audit_logs anh huong 0 dong');
select is((select v from r where k = 'audit_action'), 'TEST_EVENT', 'Du lieu audit_logs khong bi sua doi');
select is((select v from r where k = 'audit_del_rows'), '0', 'CREATE RULE: DELETE audit_logs anh huong 0 dong');
select is((select v from r where k = 'audit_cnt'), '1', 'Ban ghi audit_logs van con nguyen ven');
select is((select v from r where k = 'inv_upd_rows'), '0', 'CREATE RULE: UPDATE inv_stock_transactions anh huong 0 dong');
select is((select v from r where k = 'inv_del_rows'), '0', 'CREATE RULE: DELETE inv_stock_transactions anh huong 0 dong');
select is((select v from r where k = 'inv_cnt'), '1', 'Ban ghi inv_stock_transactions van con nguyen ven');

-- 8) Kiểm tra vietqora_api gọi UPDATE/DELETE audit_logs bị chặn (0 dòng & không có quyền UPDATE/DELETE)
do $$
declare
  v_upd_rows int := -1;
  v_del_rows int := -1;
  v_no_priv  boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '30000000-0000-4000-8000-000000000001', true);
  perform set_config('app.current_user_id',   '30000000-0000-4000-8000-000000000010', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  v_no_priv := not has_table_privilege('vietqora_api', 'public.audit_logs', 'UPDATE')
               and not has_table_privilege('vietqora_api', 'public.audit_logs', 'DELETE');

  update public.audit_logs set action = 'X' where tenant_id = '30000000-0000-4000-8000-000000000001';
  get diagnostics v_upd_rows = row_count;

  delete from public.audit_logs where tenant_id = '30000000-0000-4000-8000-000000000001';
  get diagnostics v_del_rows = row_count;

  execute 'reset role';
  insert into r values ('api_audit_immutable', (v_no_priv and v_upd_rows = 0 and v_del_rows = 0)::text);
end;
$$;

select is((select v from r where k = 'api_audit_immutable'), 'true', 'vietqora_api khong co quyen va UPDATE/DELETE audit_logs tac dong 0 dong');

-- 9-11) validation_dossiers: chặn chốt khi còn study is_sample_data = true, cho chốt khi false, và khóa bất biến sau LOCKED
insert into public.validation_dossiers (id, tenant_id, dossier_code, target_type, status) values
  ('30000000-0000-4000-8000-000000000030', '30000000-0000-4000-8000-000000000001', 'VAL-2026-001', 'METHOD', 'REVIEW');

insert into public.validation_studies (id, tenant_id, dossier_id, protocol_code, is_sample_data) values
  ('30000000-0000-4000-8000-000000000031', '30000000-0000-4000-8000-000000000001', '30000000-0000-4000-8000-000000000030', 'EP15-A3', true);

select throws_ok(
  $sql$
    update public.validation_dossiers
    set status = 'LOCKED', integrity_hash = repeat('b', 64)
    where id = '30000000-0000-4000-8000-000000000030'
  $sql$,
  'P0001',
  null,
  'Chan chot validation_dossiers sang LOCKED khi con study is_sample_data = true'
);

-- Chuyển study sang dữ liệu thật -> chốt LOCKED thành công
update public.validation_studies
set is_sample_data = false
where id = '30000000-0000-4000-8000-000000000031';

update public.validation_dossiers
set status = 'LOCKED', integrity_hash = repeat('b', 64)
where id = '30000000-0000-4000-8000-000000000030';

select is(
  (select status from public.validation_dossiers where id = '30000000-0000-4000-8000-000000000030'),
  'LOCKED',
  'Chot validation_dossiers thanh cong sau khi xoa co is_sample_data'
);

-- Khi đã LOCKED: QA (không có cờ REOPEN_LOCKED_PERIOD) không sửa được hồ sơ hay study con
do $$
declare
  v_dossier_blocked boolean := false;
  v_study_blocked   boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '30000000-0000-4000-8000-000000000001', true);
  perform set_config('app.current_user_id',   '30000000-0000-4000-8000-000000000010', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  begin
    update public.validation_dossiers set overall_verdict = 'FAIL'
    where id = '30000000-0000-4000-8000-000000000030';
  exception when insufficient_privilege then
    v_dossier_blocked := true;
  end;

  begin
    update public.validation_studies set verdict = 'FAIL'
    where id = '30000000-0000-4000-8000-000000000031';
  exception when insufficient_privilege then
    v_study_blocked := true;
  end;

  execute 'reset role';
  insert into r values
    ('val_locked_blocked', v_dossier_blocked::text),
    ('val_study_blocked', v_study_blocked::text);
end;
$$;

select is((select v from r where k = 'val_locked_blocked'), 'true', 'Trigger chan sua validation_dossiers khi da LOCKED');
select is((select v from r where k = 'val_study_blocked'), 'true', 'Trigger chan sua validation_studies khi ho so cha da LOCKED');

-- 13-17) Khóa bất biến trên capa_tickets, capa_actions, iso2429_cabinets, eqa_rounds và sop_documents (OBSOLETE)
insert into public.capa_tickets (id, tenant_id, ticket_code, source_type, status, closed_at) values
  ('30000000-0000-4000-8000-000000000040', '30000000-0000-4000-8000-000000000001', 'SKPH-2026-001', 'IQC', 'CLOSED', now());

insert into public.iso2429_cabinets (id, tenant_id, fiscal_year, status) values
  ('30000000-0000-4000-8000-000000000050', '30000000-0000-4000-8000-000000000001', 2026, 'LOCKED');

insert into public.eqa_programs (id, tenant_id, provider_name, program_name) values
  ('30000000-0000-4000-8000-000000000060', '30000000-0000-4000-8000-000000000001', 'VEQAS', 'Hoa sinh');

insert into public.eqa_rounds (id, tenant_id, program_id, program_name, round_code, due_date, phase) values
  ('30000000-0000-4000-8000-000000000061', '30000000-0000-4000-8000-000000000001', '30000000-0000-4000-8000-000000000060', 'Hoa sinh', 'R-2026-01', current_date, 'PHASE_A_SUBMIT');
update public.eqa_rounds set phase = 'LOCKED'
 where id = '30000000-0000-4000-8000-000000000061';

insert into public.sop_documents (id, tenant_id, doc_code, title, category, version, status, s3_key, sha256) values
  ('30000000-0000-4000-8000-000000000070', '30000000-0000-4000-8000-000000000001', 'XN.QTQL.001', 'SOP cu', 'SOP', 'v1.0', 'OBSOLETE', '30000000-0000-4000-8000-000000000001/DOC/sop.pdf', repeat('c', 64));

do $$
declare
  v_capa_blocked  boolean := false;
  v_act_blocked   boolean := false;
  v_cab_blocked   boolean := false;
  v_eqa_blocked   boolean := false;
  v_sop_blocked   boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '30000000-0000-4000-8000-000000000001', true);
  perform set_config('app.current_user_id',   '30000000-0000-4000-8000-000000000010', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  begin
    update public.capa_tickets set risk_level = 'LOW' where id = '30000000-0000-4000-8000-000000000040';
  exception when insufficient_privilege then v_capa_blocked := true; end;

  begin
    insert into public.capa_actions (tenant_id, capa_id, action_type, description)
    values ('30000000-0000-4000-8000-000000000001', '30000000-0000-4000-8000-000000000040', 'CORRECTIVE', 'Them hanh dong sau khi dong');
  exception when insufficient_privilege then v_act_blocked := true; end;

  begin
    update public.iso2429_cabinets set total_score = 200 where id = '30000000-0000-4000-8000-000000000050';
  exception when insufficient_privilege then v_cab_blocked := true; end;

  begin
    update public.eqa_rounds set round_code = 'TAMPER' where id = '30000000-0000-4000-8000-000000000061';
  exception when insufficient_privilege then v_eqa_blocked := true; end;

  begin
    update public.sop_documents set title = 'Sua ban het hieu luc' where id = '30000000-0000-4000-8000-000000000070';
  exception when insufficient_privilege then v_sop_blocked := true; end;

  execute 'reset role';
  insert into r values
    ('capa_blocked', v_capa_blocked::text),
    ('act_blocked',  v_act_blocked::text),
    ('cab_blocked',  v_cab_blocked::text),
    ('eqa_blocked',  v_eqa_blocked::text),
    ('sop_blocked',  v_sop_blocked::text);
end;
$$;

select is((select v from r where k = 'capa_blocked'), 'true', 'Trigger chan sua capa_tickets khi da dong (closed_at IS NOT NULL)');
select is((select v from r where k = 'act_blocked'),  'true', 'Trigger chan them capa_actions vao phieu CAPA da dong');
select is((select v from r where k = 'cab_blocked'),  'true', 'Trigger chan sua iso2429_cabinets khi da LOCKED');
select is((select v from r where k = 'eqa_blocked'),  'true', 'Trigger chan sua eqa_rounds khi phase = LOCKED');
select is((select v from r where k = 'sop_blocked'),  'true', 'Trigger Obsolete Lock chan sua sop_documents trang thai OBSOLETE');

select * from finish();

rollback;
