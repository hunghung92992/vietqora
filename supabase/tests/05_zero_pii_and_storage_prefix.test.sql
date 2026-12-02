-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 05: Zero-PII (LIS), Khóa Prefix S3 & Chống FK chéo Lab
-- Chạy bằng: npx -y supabase test db
-- =============================================================================

begin;

select plan(11);

-- Dữ liệu mồi: 2 Lab độc lập
insert into public.tenants (id, code, name, status) values
  ('50000000-0000-4000-8000-00000000000a', 'T05-LAB-A', 'Phong xet nghiem 05A', 'ACTIVE'),
  ('50000000-0000-4000-8000-00000000000b', 'T05-LAB-B', 'Phong xet nghiem 05B', 'ACTIVE');

insert into auth.users (instance_id, id, aud, role, email, encrypted_password, email_confirmed_at, raw_app_meta_data, raw_user_meta_data, created_at, updated_at, confirmation_token, recovery_token, email_change_token_new, email_change) values
  ('00000000-0000-0000-0000-000000000000', '50000000-0000-4000-8000-00000000001a', 'authenticated', 'authenticated', 't05.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', '50000000-0000-4000-8000-00000000001b', 'authenticated', 'authenticated', 't05.b@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role) values
  ('50000000-0000-4000-8000-00000000001a', '50000000-0000-4000-8000-00000000000a', 't05.a@vietqora.test', 'U-05A', 'User 05A', 'QA'),
  ('50000000-0000-4000-8000-00000000001b', '50000000-0000-4000-8000-00000000000b', 't05.b@vietqora.test', 'U-05B', 'User 05B', 'QA');

insert into public.equipment (id, tenant_id, code, name, group_type, protocol) values
  ('50000000-0000-4000-8000-00000000002a', '50000000-0000-4000-8000-00000000000a', 'AU480-A', 'Beckman AU480 A', 'MAIN_ANALYZER', 'ASTM_1394'),
  ('50000000-0000-4000-8000-00000000002b', '50000000-0000-4000-8000-00000000000b', 'AU480-B', 'Beckman AU480 B', 'MAIN_ANALYZER', 'ASTM_1394');

insert into public.test_catalogs (id, tenant_id, code, name) values
  ('50000000-0000-4000-8000-00000000003a', '50000000-0000-4000-8000-00000000000a', 'GLU', 'Glucose');

insert into public.qc_lots (id, tenant_id, lot_number, name, level, closed_expiry_date) values
  ('50000000-0000-4000-8000-00000000004a', '50000000-0000-4000-8000-00000000000a', 'QC-05A', 'QC Multi L1', 'L1', current_date + 365);

insert into public.knowledge_items (id, tenant_id, module_code, title, slug, status, created_by) values
  ('50000000-0000-4000-8000-00000000005b', '50000000-0000-4000-8000-00000000000b', 'MOD-005', 'Slide rieng Lab B', 't05-slide-b', 'PUBLISHED', '50000000-0000-4000-8000-00000000001b');

-- ===========================================================================
-- 1-4) Zero-PII trên lis_device_messages
-- ===========================================================================
select throws_ok(
  $sql$
    insert into public.lis_device_messages (tenant_id, equipment_id, raw_payload)
    values (
      '50000000-0000-4000-8000-00000000000a',
      '50000000-0000-4000-8000-00000000002a',
      E'H|\\^&|||AU480\rP|1||BN001||NGUYEN^VAN^A||19900101|M\rR|1|^^^GLU|5.5\rL|1|N'
    )
  $sql$,
  '23514',
  null,
  'Zero-PII: chan khung tin ASTM chua phan doan \rP|'
);

select throws_ok(
  $sql$
    insert into public.lis_device_messages (tenant_id, equipment_id, raw_payload)
    values (
      '50000000-0000-4000-8000-00000000000a',
      '50000000-0000-4000-8000-00000000002a',
      'P|1||BN002||TRAN^THI^B'
    )
  $sql$,
  '23514',
  null,
  'Zero-PII: chan khung tin bat dau bang P|'
);

select throws_ok(
  $sql$
    insert into public.lis_device_messages (tenant_id, equipment_id, raw_payload)
    values (
      '50000000-0000-4000-8000-00000000000a',
      '50000000-0000-4000-8000-00000000002a',
      E'MSH|^~\\&|COBAS|LAB|||20261202||ORU^R01\rPID|1||CCCD123456||LE^VAN^C\rOBX|1|NM|GLU||5.5'
    )
  $sql$,
  '23514',
  null,
  'Zero-PII: chan khung tin HL7 chua phan doan PID|'
);

select lives_ok(
  $sql$
    insert into public.lis_device_messages (tenant_id, equipment_id, raw_payload)
    values (
      '50000000-0000-4000-8000-00000000000a',
      '50000000-0000-4000-8000-00000000002a',
      E'H|\\^&|||AU480\rO|1|QC-L1-26A||^^^GLU\rR|1|^^^GLU|5.52|mmol/L\rL|1|N'
    )
  $sql$,
  'Zero-PII: cho phep khung tin QC sach khong chua P| / PID|'
);

-- ===========================================================================
-- 5-9) Khóa Prefix {tenant_id}/ & chống Path Traversal trên evidence_files
-- ===========================================================================
select throws_ok(
  $sql$
    insert into public.evidence_files
      (tenant_id, owner_module, owner_id, file_name, mime_type, file_size_bytes, s3_key, sha256, uploaded_by)
    values (
      '50000000-0000-4000-8000-00000000000a', 'MOD-012', '50000000-0000-4000-8000-00000000002a',
      'doc.pdf', 'application/pdf', 1024,
      '50000000-0000-4000-8000-00000000000b/MOD-012/doc.pdf',
      repeat('d', 64), '50000000-0000-4000-8000-00000000001a'
    )
  $sql$,
  '23514',
  null,
  'evidence_files: chan s3_key mang prefix tenant khac'
);

select throws_ok(
  $sql$
    insert into public.evidence_files
      (tenant_id, owner_module, owner_id, file_name, mime_type, file_size_bytes, s3_key, sha256, uploaded_by)
    values (
      '50000000-0000-4000-8000-00000000000a', 'MOD-012', '50000000-0000-4000-8000-00000000002a',
      'doc.pdf', 'application/pdf', 1024,
      '50000000-0000-4000-8000-00000000000a/../50000000-0000-4000-8000-00000000000b/doc.pdf',
      repeat('d', 64), '50000000-0000-4000-8000-00000000001a'
    )
  $sql$,
  '23514',
  null,
  'evidence_files: chan Path Traversal (..)'
);

select throws_ok(
  $sql$
    insert into public.evidence_files
      (tenant_id, owner_module, owner_id, file_name, mime_type, file_size_bytes, s3_key, sha256, uploaded_by)
    values (
      '50000000-0000-4000-8000-00000000000a', 'MOD-012', '50000000-0000-4000-8000-00000000002a',
      'doc.pdf', 'application/pdf', 1024,
      E'50000000-0000-4000-8000-00000000000a/MOD-012\\evil.pdf',
      repeat('d', 64), '50000000-0000-4000-8000-00000000001a'
    )
  $sql$,
  '23514',
  null,
  'evidence_files: chan ky tu backslash trong s3_key'
);

select throws_ok(
  $sql$
    insert into public.evidence_files
      (tenant_id, owner_module, owner_id, file_name, mime_type, file_size_bytes, s3_key, sha256, uploaded_by)
    values (
      '50000000-0000-4000-8000-00000000000a', 'MOD-012', '50000000-0000-4000-8000-00000000002a',
      'doc.pdf', 'application/pdf', 1024,
      '50000000-0000-4000-8000-00000000000a//MOD-012/doc.pdf',
      repeat('d', 64), '50000000-0000-4000-8000-00000000001a'
    )
  $sql$,
  '23514',
  null,
  'evidence_files: chan dau gach cheo kep (//) trong s3_key'
);

select lives_ok(
  $sql$
    insert into public.evidence_files
      (tenant_id, owner_module, owner_id, file_name, mime_type, file_size_bytes, s3_key, sha256, uploaded_by)
    values (
      '50000000-0000-4000-8000-00000000000a', 'MOD-012', '50000000-0000-4000-8000-00000000002a',
      'bien-ban.pdf', 'application/pdf', 2048,
      '50000000-0000-4000-8000-00000000000a/MOD-012/50000000-0000-4000-8000-00000000002a/bien-ban.pdf',
      repeat('e', 64), '50000000-0000-4000-8000-00000000001a'
    )
  $sql$,
  'evidence_files: cho phep s3_key hop le dung prefix {tenant_id}/'
);

-- ===========================================================================
-- 10-11) Chống tham chiếu chéo Lab bằng FK kép & Trigger
-- ===========================================================================
select throws_ok(
  $sql$
    insert into public.iqc_chains (tenant_id, equipment_id, test_id, qc_lot_id, level_no)
    values (
      '50000000-0000-4000-8000-00000000000a',
      '50000000-0000-4000-8000-00000000002b', -- thiết bị của Lab B!
      '50000000-0000-4000-8000-00000000003a',
      '50000000-0000-4000-8000-00000000004a',
      1
    )
  $sql$,
  '23503',
  null,
  'FK kep chan iqc_chains cua Lab A tham chieu thiet bi cua Lab B'
);

select throws_ok(
  $sql$
    insert into public.knowledge_practice_logs (tenant_id, user_id, module_code, item_id, score_pct)
    values (
      '50000000-0000-4000-8000-00000000000a',
      '50000000-0000-4000-8000-00000000001a',
      'MOD-005',
      '50000000-0000-4000-8000-00000000005b', -- slide nội bộ của Lab B!
      90.0
    )
  $sql$,
  '42501',
  null,
  'Trigger chan knowledge_practice_logs cua Lab A tro toi bai noi bo Lab B'
);

select * from finish();

rollback;
