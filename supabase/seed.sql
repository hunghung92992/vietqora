-- =============================================================================
-- VIETQORA v3.0-RS — Seed dữ liệu mẫu LOCAL (Zero-PII tuyệt đối)
-- Chạy tự động sau chuỗi migration M00–M12 khi `npx -y supabase db reset`.
-- CHỈ DÙNG CHO MÔI TRƯỜNG LOCAL / KIỂM THỬ TÍCH HỢP.
--
-- Mật khẩu chung toàn bộ tài khoản mẫu local: VietqoraDemo#2026
--   * Platform (SYSTEM):
--       super@vietqora.local    | Mã NV: SUP001   | SUPER_ADMIN
--   * Lab A (LAB-A — ACTIVE):
--       admin.a@vietqora.local  | Mã NV: LABA-ADM | LAB_ADMIN
--       tk.a@vietqora.local     | Mã NV: LABA-TK  | TRUONG_KHOA
--       qa.a@vietqora.local     | Mã NV: LABA-QA  | QA
--       staff.a@vietqora.local  | Mã NV: LABA-KTV | LAB_STAFF
--       viewer.a@vietqora.local | Mã NV: LABA-VWR | VIEWER
--   * Lab B (LAB-B — ACTIVE):
--       admin.b@vietqora.local  | Mã NV: LABB-ADM | LAB_ADMIN
--       tk.b@vietqora.local     | Mã NV: LABB-TK  | TRUONG_KHOA
--       qa.b@vietqora.local     | Mã NV: LABB-QA  | QA
--       staff.b@vietqora.local  | Mã NV: LABB-KTV | LAB_STAFF
--       viewer.b@vietqora.local | Mã NV: LABB-VWR | VIEWER
-- =============================================================================

do $$
declare
  v_tenant_sys uuid := '00000000-0000-4000-8000-000000000001';
  v_tenant_a   uuid := '11111111-0000-4000-8000-000000000001';
  v_tenant_b   uuid := '22222222-0000-4000-8000-000000000001';

  v_super_id   uuid := '00000000-0000-4000-8000-000000000010';

  v_admin_a    uuid := '11111111-0000-4000-8000-000000000011';
  v_tk_a       uuid := '11111111-0000-4000-8000-000000000012';
  v_qa_a       uuid := '11111111-0000-4000-8000-000000000013';
  v_staff_a    uuid := '11111111-0000-4000-8000-000000000014';
  v_viewer_a   uuid := '11111111-0000-4000-8000-000000000015';

  v_admin_b    uuid := '22222222-0000-4000-8000-000000000011';
  v_tk_b       uuid := '22222222-0000-4000-8000-000000000012';
  v_qa_b       uuid := '22222222-0000-4000-8000-000000000013';
  v_staff_b    uuid := '22222222-0000-4000-8000-000000000014';
  v_viewer_b   uuid := '22222222-0000-4000-8000-000000000015';

  v_eq_a       uuid := '11111111-0000-4000-8000-000000000101';
  v_test_a     uuid := '11111111-0000-4000-8000-000000000102';
  v_lot_a      uuid := '11111111-0000-4000-8000-000000000103';
  v_chain_a    uuid := '11111111-0000-4000-8000-000000000104';
  v_limit_a    uuid := '11111111-0000-4000-8000-000000000105';

  v_eq_b       uuid := '22222222-0000-4000-8000-000000000101';
  v_test_b     uuid := '22222222-0000-4000-8000-000000000102';

  v_pwd_hash   text := crypt('VietqoraDemo#2026', gen_salt('bf'));
  v_rec        record;
begin
  -- ---------------------------------------------------------------------------
  -- 1) Tạo 3 tenant: Platform SYSTEM + 2 Lab ACTIVE độc lập (LAB-A, LAB-B)
  -- ---------------------------------------------------------------------------
  insert into public.tenants (
    id, code, name, organization_name, status, plan_code, max_users, storage_quota_gb,
    settings_json, owner_user_id, approved_by, approved_at
  )
  values
    (v_tenant_sys, 'SYSTEM', 'VietQora Platform Administration', null, 'ACTIVE', 'PERPETUAL', 100, 500,
      '{"auto_lock_minutes":30,"require_2fa":false}'::jsonb, v_super_id, v_super_id, now()),
    (v_tenant_a,   'LAB-A',  'Khoa Xét nghiệm', 'Bệnh viện Đa khoa A', 'ACTIVE', 'PRO_1Y', 50, 100,
      '{"auto_lock_minutes":30,"hospital_name":"Bệnh viện Đa khoa A","department_name":"Khoa Xét nghiệm","sop_footer":"XN.QTQL — Lab A"}'::jsonb, v_admin_a, v_super_id, now()),
    (v_tenant_b,   'LAB-B',  'Khoa Xét nghiệm', 'Bệnh viện Chuyên khoa B', 'ACTIVE', 'TRIAL_6M', 30, 50,
      '{"auto_lock_minutes":30,"hospital_name":"Bệnh viện Chuyên khoa B","department_name":"Khoa Xét nghiệm","sop_footer":"XN.QTQL — Lab B"}'::jsonb, v_admin_b, v_super_id, now())
  on conflict (id) do nothing;

  -- ---------------------------------------------------------------------------
  -- 2) Tạo 11 tài khoản trong auth.users + auth.identities + public.users (1-1)
  -- ---------------------------------------------------------------------------
  for v_rec in
    select *
    from (values
      -- Platform SUPER_ADMIN
      (v_super_id, v_tenant_sys, 'super@vietqora.local',    'SUP001',   'Quan tri vien He thong',    'SUPER_ADMIN',
        array['VIEW_INVENTORY_FINANCIAL','EMERGENCY_UNLOCK_HARDLOCK','REOPEN_LOCKED_PERIOD','APPROVE_VALIDATION_DOSSIER','MANAGE_LIS_BRIDGE_SANDBOX','EXPORT_RAW_BI_DATA','VIEW_EXPORT_AUDIT_LOGS']::text[],
        '{"iso2429_chapters":[1,2,3,4,5,6,7,8,9,10,11,12],"knowledge_mods":["MOD-005","MOD-006","MOD-007","MOD-008","MOD-009","MOD-010"],"documents_editor":true}'::jsonb),

      -- Lab A (đủ 5 vai trò)
      (v_admin_a,  v_tenant_a,   'admin.a@vietqora.local',  'LABA-ADM', 'Quan tri Lab A',            'LAB_ADMIN',
        array['VIEW_INVENTORY_FINANCIAL','EMERGENCY_UNLOCK_HARDLOCK','REOPEN_LOCKED_PERIOD','APPROVE_VALIDATION_DOSSIER','MANAGE_LIS_BRIDGE_SANDBOX','EXPORT_RAW_BI_DATA','VIEW_EXPORT_AUDIT_LOGS']::text[],
        '{"iso2429_chapters":[1,2,3,4,5,6,7,8,9,10,11,12],"knowledge_mods":["MOD-005","MOD-006","MOD-007","MOD-008","MOD-009","MOD-010"],"documents_editor":true}'::jsonb),
      (v_tk_a,     v_tenant_a,   'tk.a@vietqora.local',     'LABA-TK',  'Truong khoa XN Lab A',      'TRUONG_KHOA',
        array['VIEW_INVENTORY_FINANCIAL','REOPEN_LOCKED_PERIOD','APPROVE_VALIDATION_DOSSIER','VIEW_EXPORT_AUDIT_LOGS']::text[],
        '{"iso2429_chapters":[1,2,3,4,5,6,7,8,9,10,11,12],"knowledge_mods":[],"documents_editor":true}'::jsonb),
      (v_qa_a,     v_tenant_a,   'qa.a@vietqora.local',     'LABA-QA',  'Quan ly Chat luong Lab A',  'QA',
        array['EMERGENCY_UNLOCK_HARDLOCK','VIEW_EXPORT_AUDIT_LOGS']::text[],
        '{"iso2429_chapters":[1,2,3,4,5,6,7,8,9,10,11,12],"knowledge_mods":["MOD-005","MOD-006"],"documents_editor":true}'::jsonb),
      (v_staff_a,  v_tenant_a,   'staff.a@vietqora.local',  'LABA-KTV', 'Ky thuat vien Lab A',       'LAB_STAFF',
        '{}'::text[],
        '{}'::jsonb),
      (v_viewer_a, v_tenant_a,   'viewer.a@vietqora.local', 'LABA-VWR', 'Thanh tra / Chi xem Lab A', 'VIEWER',
        '{}'::text[],
        '{}'::jsonb),

      -- Lab B (đủ 5 vai trò)
      (v_admin_b,  v_tenant_b,   'admin.b@vietqora.local',  'LABB-ADM', 'Quan tri Lab B',            'LAB_ADMIN',
        array['VIEW_INVENTORY_FINANCIAL','EMERGENCY_UNLOCK_HARDLOCK','REOPEN_LOCKED_PERIOD','APPROVE_VALIDATION_DOSSIER','MANAGE_LIS_BRIDGE_SANDBOX','EXPORT_RAW_BI_DATA','VIEW_EXPORT_AUDIT_LOGS']::text[],
        '{"iso2429_chapters":[1,2,3,4,5,6,7,8,9,10,11,12],"knowledge_mods":["MOD-005","MOD-006","MOD-007","MOD-008","MOD-009","MOD-010"],"documents_editor":true}'::jsonb),
      (v_tk_b,     v_tenant_b,   'tk.b@vietqora.local',     'LABB-TK',  'Truong khoa XN Lab B',      'TRUONG_KHOA',
        array['VIEW_INVENTORY_FINANCIAL','REOPEN_LOCKED_PERIOD','APPROVE_VALIDATION_DOSSIER','VIEW_EXPORT_AUDIT_LOGS']::text[],
        '{"iso2429_chapters":[1,2,3,4,5,6,7,8,9,10,11,12],"knowledge_mods":[],"documents_editor":true}'::jsonb),
      (v_qa_b,     v_tenant_b,   'qa.b@vietqora.local',     'LABB-QA',  'Quan ly Chat luong Lab B',  'QA',
        array['EMERGENCY_UNLOCK_HARDLOCK','VIEW_EXPORT_AUDIT_LOGS']::text[],
        '{"iso2429_chapters":[1,2,3,4,5,6],"knowledge_mods":["MOD-008"],"documents_editor":true}'::jsonb),
      (v_staff_b,  v_tenant_b,   'staff.b@vietqora.local',  'LABB-KTV', 'Ky thuat vien Lab B',       'LAB_STAFF',
        '{}'::text[],
        '{}'::jsonb),
      (v_viewer_b, v_tenant_b,   'viewer.b@vietqora.local', 'LABB-VWR', 'Thanh tra / Chi xem Lab B', 'VIEWER',
        '{}'::text[],
        '{}'::jsonb)
    ) as t(uid, tid, email, emp_code, full_name, role_name, flags, scopes)
  loop
    insert into auth.users (
      instance_id, id, aud, role, email, encrypted_password,
      email_confirmed_at, raw_app_meta_data, raw_user_meta_data,
      created_at, updated_at, confirmation_token, recovery_token,
      email_change_token_new, email_change
    ) values (
      '00000000-0000-0000-0000-000000000000',
      v_rec.uid,
      'authenticated',
      'authenticated',
      v_rec.email,
      v_pwd_hash,
      now(),
      '{"provider":"email","providers":["email"]}'::jsonb,
      jsonb_build_object('full_name', v_rec.full_name, 'employee_code', v_rec.emp_code),
      now(), now(), '', '', '', ''
    ) on conflict (id) do nothing;

    insert into auth.identities (
      id, user_id, provider_id, identity_data, provider,
      last_sign_in_at, created_at, updated_at
    ) values (
      v_rec.uid,
      v_rec.uid,
      v_rec.uid::text,
      jsonb_build_object('sub', v_rec.uid::text, 'email', v_rec.email, 'email_verified', true),
      'email', now(), now(), now()
    ) on conflict do nothing;

    insert into public.users (
      id, tenant_id, email, employee_code, full_name, role,
      permission_flags, scoped_permissions, is_active
    ) values (
      v_rec.uid,
      v_rec.tid,
      v_rec.email,
      v_rec.emp_code,
      v_rec.full_name,
      v_rec.role_name,
      v_rec.flags,
      v_rec.scopes,
      true
    ) on conflict (id) do nothing;
  end loop;

  -- ---------------------------------------------------------------------------
  -- 3) Dữ liệu nghiệp vụ khởi đầu tối thiểu (0 PII bệnh nhân)
  -- ---------------------------------------------------------------------------
  insert into public.equipment (id, tenant_id, code, name, department, group_type, model, protocol, status)
  values
    (v_eq_a, v_tenant_a, 'C503-A01', 'Cobas c503 #01 (Lab A)', 'BIOCHEMISTRY', 'MAIN_ANALYZER', 'Cobas c503', 'ASTM_1394', 'ACTIVE'),
    (v_eq_b, v_tenant_b, 'AU480-B01', 'Beckman AU480 #01 (Lab B)', 'BIOCHEMISTRY', 'MAIN_ANALYZER', 'AU480', 'ASTM_1394', 'ACTIVE')
  on conflict (id) do nothing;

  insert into public.test_catalogs (id, tenant_id, code, name, department, data_type, unit, tea_percent)
  values
    (v_test_a, v_tenant_a, 'GLU', 'Glucose', 'BIOCHEMISTRY', 'QUANT', 'mmol/L', 6.9),
    (v_test_b, v_tenant_b, 'GLU', 'Glucose', 'BIOCHEMISTRY', 'QUANT', 'mmol/L', 6.9)
  on conflict (id) do nothing;

  insert into public.qc_lots (id, tenant_id, lot_number, name, department, manufacturer, level, closed_expiry_date, open_date, open_expiry_date)
  values
    (v_lot_a, v_tenant_a, 'QC-GLU-26A', 'PreciControl ClinChem Multi L1', 'BIOCHEMISTRY', 'Roche', 'L1', date '2027-06-30', date '2026-11-15', date '2027-01-15')
  on conflict (id) do nothing;

  insert into public.iqc_chains (id, tenant_id, equipment_id, test_id, qc_lot_id, level_no, method_name)
  values
    (v_chain_a, v_tenant_a, v_eq_a, v_test_a, v_lot_a, 1, 'Hexokinase UV')
  on conflict (id) do nothing;

  insert into public.iqc_control_limits (id, tenant_id, chain_id, effective_from, target_mean, target_sd, source_type, created_by)
  values
    (v_limit_a, v_tenant_a, v_chain_a, date '2026-11-01', 5.50, 0.11, 'LAB_ESTABLISHED', v_qa_a)
  on conflict (id) do nothing;

  -- Kho Tri thức 2 tầng: 1 bản Global + 1 bản nội bộ Lab A + 1 bản nội bộ Lab B
  insert into public.knowledge_items (id, tenant_id, module_code, title, slug, status, is_pinned, require_ack, content_json, created_by, published_at)
  values
    ('00000000-0000-4000-8000-000000000901', null,       'MOD-008', 'Quyet dinh 2429/QD-BYT — Tieu chi danh gia muc chat luong PXN', 'qd-2429-byt-global', 'PUBLISHED', true,  true,  '{"summary":"Van ban chuan toan he thong"}'::jsonb, v_super_id, now()),
    ('11111111-0000-4000-8000-000000000901', v_tenant_a, 'MOD-010', 'Huong dan van hanh noi kiem IQC tai Lab A',                     'huong-dan-iqc-lab-a','PUBLISHED', false, false, '{"summary":"Tai lieu noi bo Lab A"}'::jsonb,      v_qa_a,     now()),
    ('22222222-0000-4000-8000-000000000901', v_tenant_b, 'MOD-010', 'Huong dan van hanh noi kiem IQC tai Lab B',                     'huong-dan-iqc-lab-b','PUBLISHED', false, false, '{"summary":"Tai lieu noi bo Lab B"}'::jsonb,      v_qa_b,     now())
  on conflict (id) do nothing;

  -- ---------------------------------------------------------------------------
  -- 4) Bucket Supabase Storage riêng tư cho Kho bằng chứng (`vietqora-evidence`)
  -- ---------------------------------------------------------------------------
  insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
  values (
    'vietqora-evidence',
    'vietqora-evidence',
    false,
    52428800, -- 50 MiB
    array[
      'application/pdf',
      'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
      'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
      'image/png',
      'image/jpeg',
      'image/webp',
      'text/csv',
      'model/gltf-binary',
      'video/mp4',
      'video/webm',
      'audio/mpeg',
      'audio/wav',
      'audio/ogg',
      'audio/mp4',
      'audio/webm'
    ]::text[]
  )
  on conflict (id) do update
  set public = excluded.public,
      file_size_limit = excluded.file_size_limit,
      allowed_mime_types = excluded.allowed_mime_types;
end;
$$;
