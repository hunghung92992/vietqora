-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 04: Khóa VIEWER 2 lớp & Trigger FEFO Kho vật tư
-- Chạy bằng: npx -y supabase test db
-- =============================================================================

begin;
set local time zone 'Asia/Ho_Chi_Minh';

select plan(17);

-- Dữ liệu mồi
insert into public.tenants (id, code, name, status) values
  ('40000000-0000-4000-8000-000000000001', 'T04-LAB', 'Phong xet nghiem T04', 'ACTIVE');

insert into auth.users (instance_id, id, aud, role, email, encrypted_password, email_confirmed_at, raw_app_meta_data, raw_user_meta_data, created_at, updated_at, confirmation_token, recovery_token, email_change_token_new, email_change) values
  ('00000000-0000-0000-0000-000000000000', '40000000-0000-4000-8000-000000000010', 'authenticated', 'authenticated', 't04.staff@vietqora.test',  'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', '40000000-0000-4000-8000-000000000011', 'authenticated', 'authenticated', 't04.viewer@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role) values
  ('40000000-0000-4000-8000-000000000010', '40000000-0000-4000-8000-000000000001', 't04.staff@vietqora.test',  'STF-T04', 'KTV T04',    'LAB_STAFF'),
  ('40000000-0000-4000-8000-000000000011', '40000000-0000-4000-8000-000000000001', 't04.viewer@vietqora.test', 'VWR-T04', 'Viewer T04', 'VIEWER');

insert into public.sop_documents (id, tenant_id, doc_code, title, category, version, status, s3_key, sha256) values
  ('40000000-0000-4000-8000-000000000020', '40000000-0000-4000-8000-000000000001', 'SOP-T04', 'SOP dang hieu luc', 'SOP', 'v2.0', 'ACTIVE', '40000000-0000-4000-8000-000000000001/DOC/v2.pdf', repeat('1', 64)),
  ('40000000-0000-4000-8000-000000000021', '40000000-0000-4000-8000-000000000001', 'SOP-T04', 'SOP nhap',          'SOP', 'v3.0', 'DRAFT',  '40000000-0000-4000-8000-000000000001/DOC/v3.pdf', repeat('2', 64));

insert into public.knowledge_items (id, tenant_id, module_code, title, slug, status, created_by) values
  ('40000000-0000-4000-8000-000000000025', '40000000-0000-4000-8000-000000000001', 'MOD-005', 'Tieu ban mau T04', 't04-slide-1', 'PUBLISHED', '40000000-0000-4000-8000-000000000010');

insert into public.inventory_items (id, tenant_id, sku_code, name, unit, default_open_vial_days) values
  ('40000000-0000-4000-8000-000000000030', '40000000-0000-4000-8000-000000000001', 'GLU-RGT', 'Hoa chat Glucose', 'Hop', 30);

-- 4 lô phục vụ kiểm thử FEFO: ACCEPTED còn hạn, PENDING_ACCEPTANCE, QUARANTINED, ACCEPTED nhưng hết hạn
insert into public.inventory_lots (id, tenant_id, item_id, item_name, lot_number, expiry_date, open_vial_days, qty_on_hand, unit_price, qc_status) values
  ('40000000-0000-4000-8000-000000000031', '40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000030', 'Hoa chat Glucose', 'LOT-OK',   current_date + 180, 30, 10, 500000, 'ACCEPTED'),
  ('40000000-0000-4000-8000-000000000032', '40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000030', 'Hoa chat Glucose', 'LOT-PEND', current_date + 180, 30, 10, 500000, 'PENDING_ACCEPTANCE'),
  ('40000000-0000-4000-8000-000000000033', '40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000030', 'Hoa chat Glucose', 'LOT-QUAR', current_date + 180, 30, 10, 500000, 'QUARANTINED'),
  ('40000000-0000-4000-8000-000000000034', '40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000030', 'Hoa chat Glucose', 'LOT-EXP',  current_date - 1,   30, 10, 500000, 'ACCEPTED');

create temp table r (k text primary key, v text) on commit drop;

-- ===========================================================================
-- PHẦN A: Kiểm thử khóa VIEWER 2 lớp + 2 ngoại lệ tự INSERT
-- ===========================================================================
do $$
declare
  v_sop_visible     int;
  v_eq_ins_blocked  boolean := false;
  v_ev_ins_blocked  boolean := false;
  v_kb_ins_blocked  boolean := false;
  v_ack_self_ok     boolean := false;
  v_ack_other_blk   boolean := false;
  v_cme_self_ok     boolean := false;
  v_cme_other_blk   boolean := false;
  v_spoof_blocked   boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '40000000-0000-4000-8000-000000000001', true);
  perform set_config('app.current_user_id',   '40000000-0000-4000-8000-000000000011', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'true', true);
  perform set_config('app.permission_flags',  '', true);

  -- VIEWER chỉ thấy SOP ACTIVE (1 dòng, không thấy DRAFT)
  select count(*) into v_sop_visible from public.sop_documents;

  -- VIEWER bị chặn INSERT trên equipment, evidence_files, knowledge_items
  begin
    insert into public.equipment (tenant_id, code, name, group_type)
    values ('40000000-0000-4000-8000-000000000001', 'EQ-V', 'May V', 'MAIN_ANALYZER');
  exception when insufficient_privilege then v_eq_ins_blocked := true; end;

  begin
    insert into public.evidence_files (tenant_id, owner_module, owner_id, file_name, mime_type, file_size_bytes, s3_key, sha256, uploaded_by)
    values ('40000000-0000-4000-8000-000000000001', 'MOD-012', '40000000-0000-4000-8000-000000000020', 'a.pdf', 'application/pdf', 100, '40000000-0000-4000-8000-000000000001/MOD-012/a.pdf', repeat('a', 64), '40000000-0000-4000-8000-000000000011');
  exception when insufficient_privilege then v_ev_ins_blocked := true; end;

  begin
    insert into public.knowledge_items (tenant_id, module_code, title, slug, status, created_by)
    values ('40000000-0000-4000-8000-000000000001', 'MOD-010', 'Viewer post', 'viewer-post', 'DRAFT', '40000000-0000-4000-8000-000000000011');
  exception when insufficient_privilege then v_kb_ins_blocked := true; end;

  -- Ngoại lệ 1: VIEWER tự INSERT document_acknowledgements cho chính mình -> ĐƯỢC
  insert into public.document_acknowledgements (tenant_id, target_type, target_id, user_id)
  values ('40000000-0000-4000-8000-000000000001', 'SOP', '40000000-0000-4000-8000-000000000020', '40000000-0000-4000-8000-000000000011');
  v_ack_self_ok := true;

  -- Nhưng cố xác nhận đọc thay người khác -> BỊ CHẶN
  begin
    insert into public.document_acknowledgements (tenant_id, target_type, target_id, user_id)
    values ('40000000-0000-4000-8000-000000000001', 'SOP', '40000000-0000-4000-8000-000000000020', '40000000-0000-4000-8000-000000000010');
  exception when insufficient_privilege then v_ack_other_blk := true; end;

  -- Ngoại lệ 2: VIEWER tự INSERT knowledge_practice_logs cho chính mình -> ĐƯỢC
  insert into public.knowledge_practice_logs (tenant_id, user_id, module_code, item_id, score_pct)
  values ('40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000011', 'MOD-005', '40000000-0000-4000-8000-000000000025', 95.0);
  v_cme_self_ok := true;

  -- Nhưng cố ghi CME thay người khác -> BỊ CHẶN
  begin
    insert into public.knowledge_practice_logs (tenant_id, user_id, module_code, item_id, score_pct)
    values ('40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000010', 'MOD-005', '40000000-0000-4000-8000-000000000025', 80.0);
  exception when insufficient_privilege then v_cme_other_blk := true; end;

  -- Defense-in-depth: ngay cả khi giả mạo GUC app.is_viewer = 'false', role DB VIEWER vẫn bị chặn!
  perform set_config('app.is_viewer', 'false', true);
  begin
    insert into public.equipment (tenant_id, code, name, group_type)
    values ('40000000-0000-4000-8000-000000000001', 'EQ-SPOOF', 'May Spoof', 'MAIN_ANALYZER');
  exception when insufficient_privilege then v_spoof_blocked := true; end;

  execute 'reset role';
  insert into r values
    ('sop_visible',    v_sop_visible::text),
    ('eq_ins_blocked', v_eq_ins_blocked::text),
    ('ev_ins_blocked', v_ev_ins_blocked::text),
    ('kb_ins_blocked', v_kb_ins_blocked::text),
    ('ack_self_ok',    v_ack_self_ok::text),
    ('ack_other_blk',  v_ack_other_blk::text),
    ('cme_self_ok',    v_cme_self_ok::text),
    ('cme_other_blk',  v_cme_other_blk::text),
    ('spoof_blocked',  v_spoof_blocked::text);
end;
$$;

-- ===========================================================================
-- PHẦN B: Kiểm thử Trigger FEFO trên inv_stock_transactions
-- ===========================================================================
do $$
declare
  v_pend_blocked boolean := false;
  v_quar_blocked boolean := false;
  v_exp_blocked  boolean := false;
  v_neg_blocked  boolean := false;
  v_bal_after    numeric(12,2);
  v_lot_qty      numeric(12,2);
  v_open_date    date;
  v_open_expiry  date;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '40000000-0000-4000-8000-000000000001', true);
  perform set_config('app.current_user_id',   '40000000-0000-4000-8000-000000000010', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  -- 1) Chặn xuất lô PENDING_ACCEPTANCE
  begin
    insert into public.inv_stock_transactions (tenant_id, lot_id, tx_type, qty_delta, actor_id)
    values ('40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000032', 'EXPORT', -1, '40000000-0000-4000-8000-000000000010');
  exception when raise_exception then v_pend_blocked := true; end;

  -- 2) Chặn xuất lô QUARANTINED
  begin
    insert into public.inv_stock_transactions (tenant_id, lot_id, tx_type, qty_delta, actor_id)
    values ('40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000033', 'EXPORT', -1, '40000000-0000-4000-8000-000000000010');
  exception when raise_exception then v_quar_blocked := true; end;

  -- 3) Chặn xuất lô hết HSD
  begin
    insert into public.inv_stock_transactions (tenant_id, lot_id, tx_type, qty_delta, actor_id)
    values ('40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000034', 'EXPORT', -1, '40000000-0000-4000-8000-000000000010');
  exception when raise_exception then v_exp_blocked := true; end;

  -- 4) Chặn xuất âm kho (tồn 10, xuất 11)
  begin
    insert into public.inv_stock_transactions (tenant_id, lot_id, tx_type, qty_delta, actor_id)
    values ('40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000031', 'EXPORT', -11, '40000000-0000-4000-8000-000000000010');
  exception when raise_exception then v_neg_blocked := true; end;

  -- 5) Xuất hợp lệ trên lô ACCEPTED còn hạn (10 - 3 = 7)
  insert into public.inv_stock_transactions (tenant_id, lot_id, tx_type, qty_delta, actor_id)
  values ('40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000031', 'EXPORT', -3, '40000000-0000-4000-8000-000000000010')
  returning balance_after into v_bal_after;

  -- 6) Mở nắp OPEN_VIAL tự cập nhật open_date & open_expiry_date (+30 ngày)
  insert into public.inv_stock_transactions (tenant_id, lot_id, tx_type, qty_delta, actor_id)
  values ('40000000-0000-4000-8000-000000000001', '40000000-0000-4000-8000-000000000031', 'OPEN_VIAL', 0, '40000000-0000-4000-8000-000000000010');

  select qty_on_hand, open_date, open_expiry_date
    into v_lot_qty, v_open_date, v_open_expiry
  from public.inventory_lots
  where id = '40000000-0000-4000-8000-000000000031';

  execute 'reset role';
  insert into r values
    ('pend_blocked', v_pend_blocked::text),
    ('quar_blocked', v_quar_blocked::text),
    ('exp_blocked',  v_exp_blocked::text),
    ('neg_blocked',  v_neg_blocked::text),
    ('bal_after',    v_bal_after::text),
    ('lot_qty',      v_lot_qty::text),
    ('open_date_ok', (v_open_date = current_date)::text),
    ('open_exp_ok',  (v_open_expiry = current_date + 30)::text);
end;
$$;

-- Assertions (17 tests)
select is((select v from r where k = 'sop_visible'),    '1',    'VIEWER chi thay SOP trang thai ACTIVE');
select is((select v from r where k = 'eq_ins_blocked'), 'true', 'VIEWER bi chan INSERT equipment');
select is((select v from r where k = 'ev_ins_blocked'), 'true', 'VIEWER bi chan INSERT evidence_files');
select is((select v from r where k = 'kb_ins_blocked'), 'true', 'VIEWER bi chan INSERT knowledge_items');
select is((select v from r where k = 'ack_self_ok'),    'true', 'VIEWER duoc tu INSERT document_acknowledgements cho chinh minh');
select is((select v from r where k = 'ack_other_blk'),  'true', 'VIEWER bi chan xac nhan doc thay nguoi khac');
select is((select v from r where k = 'cme_self_ok'),    'true', 'VIEWER duoc tu INSERT knowledge_practice_logs cho chinh minh');
select is((select v from r where k = 'cme_other_blk'),  'true', 'VIEWER bi chan ghi CME thay nguoi khac');
select is((select v from r where k = 'spoof_blocked'),  'true', 'Gia mao GUC app.is_viewer=false van bi role DB VIEWER chan');

select is((select v from r where k = 'pend_blocked'), 'true', 'FEFO chan xuat lo PENDING_ACCEPTANCE');
select is((select v from r where k = 'quar_blocked'), 'true', 'FEFO chan xuat lo QUARANTINED');
select is((select v from r where k = 'exp_blocked'),  'true', 'FEFO chan xuat lo het HSD');
select is((select v from r where k = 'neg_blocked'),  'true', 'FEFO chan xuat am kho');
select is((select v from r where k = 'bal_after'),    '7.00', 'Xuat hop le tinh dung balance_after = 7.00');
select is((select v from r where k = 'lot_qty'),      '7.00', 'Trigger cap nhat dung inventory_lots.qty_on_hand = 7.00');
select is((select v from r where k = 'open_date_ok'), 'true', 'OPEN_VIAL tu dong dat open_date = CURRENT_DATE');
select is((select v from r where k = 'open_exp_ok'),  'true', 'OPEN_VIAL tu dong tinh open_expiry_date (+30 ngay)');

select * from finish();

rollback;
