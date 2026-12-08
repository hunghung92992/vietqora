-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 08: Toàn vẹn M18 Gói 2A
-- (RLS/FORCE RLS 6 bảng mới, Cô lập Tenant, Chốt sổ tháng bất biến,
--  Hard-Lock & Lịch sử bất biến, Tách chiết [code]/D1..Dn & A1..An,
--  Vòng đời ống USED, IQC Định tính đã duyệt & Zero-PII)
-- Chạy bằng: npx -y supabase test db --local
-- =============================================================================

begin;
set local time zone 'Asia/Ho_Chi_Minh';

select plan(36);

-- Dữ liệu mồi độc lập: 2 Lab ACTIVE
insert into public.tenants (id, code, name, status) values
  ('80000000-0000-4000-8000-00000000000a', 'T08-LAB-A', 'Phong xet nghiem 08A', 'ACTIVE'),
  ('80000000-0000-4000-8000-00000000000b', 'T08-LAB-B', 'Phong xet nghiem 08B', 'ACTIVE');

insert into auth.users (
  instance_id, id, aud, role, email, encrypted_password, email_confirmed_at,
  raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
  confirmation_token, recovery_token, email_change_token_new, email_change
) values
  ('00000000-0000-0000-0000-000000000000', '80000000-0000-4000-8000-000000000010', 'authenticated', 'authenticated', 't08.qa.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '80000000-0000-4000-8000-000000000011', 'authenticated', 'authenticated', 't08.vwr.a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', '80000000-0000-4000-8000-000000000012', 'authenticated', 'authenticated', 't08.qa.b@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role, permission_flags) values
  ('80000000-0000-4000-8000-000000000010', '80000000-0000-4000-8000-00000000000a', 't08.qa.a@vietqora.test', 'QA-08A', 'QA Lab 08A', 'QA', array['EMERGENCY_UNLOCK_HARDLOCK']),
  ('80000000-0000-4000-8000-000000000011', '80000000-0000-4000-8000-00000000000a', 't08.vwr.a@vietqora.test', 'VWR-08A', 'Viewer Lab 08A', 'VIEWER', '{}'::text[]),
  ('80000000-0000-4000-8000-000000000012', '80000000-0000-4000-8000-00000000000b', 't08.qa.b@vietqora.test', 'QA-08B', 'QA Lab 08B', 'QA', array['EMERGENCY_UNLOCK_HARDLOCK']);

insert into public.equipment (id, tenant_id, code, name, department, group_type) values
  ('80000000-0000-4000-8000-000000000020', '80000000-0000-4000-8000-00000000000a', 'EQ-08A', 'May 08A', 'BIOCHEMISTRY', 'MAIN_ANALYZER'),
  ('80000000-0000-4000-8000-000000000021', '80000000-0000-4000-8000-00000000000a', 'EQ-08A-2', 'May 08A-2', 'BIOCHEMISTRY', 'MAIN_ANALYZER'),
  ('80000000-0000-4000-8000-00000000002b', '80000000-0000-4000-8000-00000000000b', 'EQ-08B', 'May 08B', 'BIOCHEMISTRY', 'MAIN_ANALYZER');

insert into public.test_catalogs (id, tenant_id, code, name, department, data_type, tea_percent) values
  ('80000000-0000-4000-8000-000000000030', '80000000-0000-4000-8000-00000000000a', 'GLU-08A', 'Glucose 08A', 'BIOCHEMISTRY', 'QUANT', 10.0),
  ('80000000-0000-4000-8000-00000000003b', '80000000-0000-4000-8000-00000000000b', 'GLU-08B', 'Glucose 08B', 'BIOCHEMISTRY', 'QUANT', 10.0);

insert into public.qc_lots (id, tenant_id, lot_number, name, department, level, closed_expiry_date) values
  ('80000000-0000-4000-8000-000000000040', '80000000-0000-4000-8000-00000000000a', 'LOT-08A', 'QC L1 08A', 'BIOCHEMISTRY', 'L1', date '2027-12-31'),
  ('80000000-0000-4000-8000-00000000004b', '80000000-0000-4000-8000-00000000000b', 'LOT-08B', 'QC L1 08B', 'BIOCHEMISTRY', 'L1', date '2027-12-31');

insert into public.iqc_chains (id, tenant_id, equipment_id, test_id, qc_lot_id, level_no) values
  ('80000000-0000-4000-8000-000000000050', '80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-000000000020', '80000000-0000-4000-8000-000000000030', '80000000-0000-4000-8000-000000000040', 1),
  ('80000000-0000-4000-8000-00000000005b', '80000000-0000-4000-8000-00000000000b', '80000000-0000-4000-8000-00000000002b', '80000000-0000-4000-8000-00000000003b', '80000000-0000-4000-8000-00000000004b', 1);

insert into public.iqc_control_limits (id, tenant_id, chain_id, effective_from, target_mean, target_sd) values
  ('80000000-0000-4000-8000-000000000060', '80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-000000000050', date '2026-10-01', 100.0, 2.0);

-- ===========================================================================
-- 1-5) Phủ RLS, FORCE RLS, quyền bảng & hàm app.* của 6 bảng M18 mới
-- ===========================================================================
select is(
  (
    select count(*)::integer
    from pg_class c
    join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relname in (
        'iqc_hard_lock_events',
        'iqc_aliquot_batches',
        'iqc_aliquot_comparisons',
        'iqc_aliquot_tubes',
        'iqc_qualitative_records',
        'iqc_qualitative_readings'
      )
      and c.relrowsecurity
      and c.relforcerowsecurity
  ),
  6,
  '1) 6/6 bang moi M18 bat ca ENABLE va FORCE ROW LEVEL SECURITY'
);

select is(
  (
    select count(*)::integer
    from pg_class c
    join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relname in (
        'iqc_hard_lock_events',
        'iqc_aliquot_batches',
        'iqc_aliquot_comparisons',
        'iqc_aliquot_tubes',
        'iqc_qualitative_records',
        'iqc_qualitative_readings'
      )
      and (
        has_table_privilege('anon', c.oid, 'SELECT')
        or has_table_privilege('authenticated', c.oid, 'SELECT')
      )
  ),
  0,
  '2) anon/authenticated co 0 quyen tren 6 bang M18 moi'
);

select is(
  has_table_privilege('vietqora_api', 'public.iqc_month_locks', 'DELETE')
  or has_table_privilege('vietqora_api', 'public.iqc_sigma_snapshots', 'DELETE')
  or has_table_privilege('vietqora_api', 'public.iqc_hard_lock_events', 'UPDATE')
  or has_table_privilege('vietqora_api', 'public.iqc_hard_lock_events', 'DELETE')
  or has_table_privilege('vietqora_api', 'public.iqc_aliquot_tubes', 'DELETE')
  or has_table_privilege('vietqora_api', 'public.iqc_aliquot_batches', 'DELETE')
  or has_table_privilege('vietqora_api', 'public.iqc_aliquot_comparisons', 'DELETE'),
  false,
  '3) Thu hoi quyen DELETE/UPDATE bat bien tren bang chot so, Hard-Lock va tach chiet'
);

select is(
  (
    select count(*)::integer
    from pg_proc p
    join pg_namespace n on n.oid = p.pronamespace
    where n.nspname = 'app'
      and p.proname in (
        'iqc_guard_month_lock_write',
        'iqc_guard_sigma_snapshot_write',
        'iqc_schedules_guard_write',
        'iqc_aliquot_tubes_guard_write',
        'iqc_qualitative_records_guard_write',
        'iqc_qual_readings_guard_approved'
      )
      and (
        has_function_privilege('anon', p.oid, 'EXECUTE')
        or has_function_privilege('authenticated', p.oid, 'EXECUTE')
        or has_function_privilege('vietqora_api', p.oid, 'EXECUTE')
      )
  ),
  0,
  '4) Toan bo 6 ham trigger app.* M18 bi thu hoi EXECUTE voi anon/authenticated/vietqora_api'
);

-- ===========================================================================
-- 5-9) Chốt sổ tháng bất biến, chặn NaN/Inf trên sigma snapshots, chặn ghi iqc_runs sau chốt
-- ===========================================================================
insert into public.iqc_month_locks (id, tenant_id, department, period_ym, status, locked_by, locked_at, integrity_hash) values
  ('80000000-0000-4000-8000-0000000000a0', '80000000-0000-4000-8000-00000000000a', 'BIOCHEMISTRY', '2026-10', 'OPEN', null, null, null);

select throws_ok(
  $sql$ delete from public.iqc_month_locks where id = '80000000-0000-4000-8000-0000000000a0' $sql$,
  '42501',
  null,
  '5) Trigger chan DELETE cung iqc_month_locks ngay ca khi dang OPEN'
);

update public.iqc_month_locks
set status = 'LOCKED', locked_by = '80000000-0000-4000-8000-000000000010', locked_at = now()
where id = '80000000-0000-4000-8000-0000000000a0';

select throws_ok(
  $sql$
    insert into public.iqc_runs (tenant_id, equipment_id, test_id, qc_lot_id, chain_id, control_limit_id, level_no, value, z_score, status, source, measured_at)
    values ('80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-000000000020', '80000000-0000-4000-8000-000000000030', '80000000-0000-4000-8000-000000000040', '80000000-0000-4000-8000-000000000050', '80000000-0000-4000-8000-000000000060', 1, 100.0, 0.0, 'PASS', 'MANUAL', timestamptz '2026-10-20 09:00:00+07')
  $sql$,
  'P0001',
  null,
  '6) Chan ghi iqc_runs vao ky thang da chot so'
);

select throws_ok(
  $sql$
    insert into public.iqc_sigma_snapshots (tenant_id, chain_id, period_ym, n_points, sigma_val)
    values ('80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-000000000050', '2026-10', 20, 'NaN'::float8)
  $sql$,
  '23514',
  null,
  '7) iqc_sigma_snapshots chan gia tri NaN'
);

select throws_ok(
  $sql$
    insert into public.iqc_sigma_snapshots (tenant_id, chain_id, period_ym, n_points, sigma_val)
    values ('80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-000000000050', '2026-10', 20, 'Infinity'::float8)
  $sql$,
  '23514',
  null,
  '8) iqc_sigma_snapshots chan gia tri Infinity'
);

insert into public.iqc_sigma_snapshots (id, tenant_id, chain_id, period_ym, n_points, sigma_val, sigma_reason) values
  ('80000000-0000-4000-8000-0000000000a5', '80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-000000000050', '2026-10', 20, null, 'MISSING_TEA');

select throws_ok(
  $sql$ delete from public.iqc_sigma_snapshots where id = '80000000-0000-4000-8000-0000000000a5' $sql$,
  '42501',
  null,
  '9) Trigger chan DELETE cung iqc_sigma_snapshots'
);

-- ===========================================================================
-- 10-15) Ràng buộc iqc_schedules & iqc_hard_lock_events bất biến
-- ===========================================================================
select throws_ok(
  $sql$
    insert into public.iqc_schedules (tenant_id, equipment_id, chain_id)
    values ('80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-000000000021', '80000000-0000-4000-8000-000000000050')
  $sql$,
  '23514',
  null,
  '10) iqc_schedules chan equipment_id khong khop iqc_chains'
);

select throws_ok(
  $sql$
    insert into public.iqc_schedules (tenant_id, equipment_id, chain_id, hard_lock_enabled, hard_lock_active)
    values ('80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-000000000020', '80000000-0000-4000-8000-000000000050', true, true)
  $sql$,
  '23514',
  null,
  '11) iqc_schedules chan hard_lock_active=true khi thieu hard_locked_at'
);

insert into public.iqc_schedules (
  id, tenant_id, equipment_id, chain_id, frequency, hard_lock_enabled,
  hard_lock_active, hard_locked_at, hard_lock_trigger, hard_lock_reason, hard_locked_by
) values (
  '80000000-0000-4000-8000-0000000000b0', '80000000-0000-4000-8000-00000000000a',
  '80000000-0000-4000-8000-000000000020', '80000000-0000-4000-8000-000000000050',
  'DAILY', true, true, now(), 'MANUAL', 'Khoa cung kiem tra dinh ky', '80000000-0000-4000-8000-000000000010'
);

insert into public.iqc_hard_lock_events (
  id, tenant_id, schedule_id, equipment_id, chain_id, event_type, reason, actor_id
) values (
  '80000000-0000-4000-8000-0000000000b1', '80000000-0000-4000-8000-00000000000a',
  '80000000-0000-4000-8000-0000000000b0', '80000000-0000-4000-8000-000000000020',
  '80000000-0000-4000-8000-000000000050', 'LOCKED_MANUAL', 'Khoa cung kiem tra dinh ky',
  '80000000-0000-4000-8000-000000000010'
);

select throws_ok(
  $sql$ update public.iqc_schedules set is_active = false where id = '80000000-0000-4000-8000-0000000000b0' $sql$,
  'P0001',
  null,
  '12) Chan tat lich IQC (is_active=false) khi dang bat Hard-Lock'
);

select throws_ok(
  $sql$ delete from public.iqc_schedules where id = '80000000-0000-4000-8000-0000000000b0' $sql$,
  '42501',
  null,
  '13) Chan xoa cung lich IQC dang bat Hard-Lock / co lich su Hard-Lock'
);

select throws_ok(
  $sql$ update public.iqc_hard_lock_events set reason = 'Sua gia mao' where id = '80000000-0000-4000-8000-0000000000b1' $sql$,
  '55000',
  null,
  '14) iqc_hard_lock_events chan UPDATE (bat bien append-only)'
);

select throws_ok(
  $sql$ delete from public.iqc_hard_lock_events where id = '80000000-0000-4000-8000-0000000000b1' $sql$,
  '55000',
  null,
  '15) iqc_hard_lock_events chan DELETE cung'
);

-- ===========================================================================
-- 16-23) Tách chiết mẫu nội kiểm: format D1..Dn / A1..An, unique tenant, vòng đời USED
-- ===========================================================================
insert into public.iqc_aliquot_batches (
  id, tenant_id, batch_code, eqa_provider, eqa_round_code, eqa_result_date,
  retest_reagent_name, aliquot_date, performed_by,
  centrifuge_rpm, centrifuge_minutes, aliquot_volume_ul, storage_temp_c
) values (
  '80000000-0000-4000-8000-0000000000c0', '80000000-0000-4000-8000-00000000000a',
  'TC-20261208-001', 'VEQAS', 'EQA-HIV-2026-04', date '2026-12-01',
  'Alere Determine HIV-1/2', date '2026-12-08', '80000000-0000-4000-8000-000000000010',
  3000, 10.0, 200.0, -20.0
);

insert into public.iqc_aliquot_comparisons (
  id, tenant_id, batch_id, eqa_sample_code, sample_role, provider_result, retest_result,
  positive_tube_count, negative_tube_count
) values
  ('80000000-0000-4000-8000-0000000000c1', '80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-0000000000c0', 'EQA01', 'POSITIVE', 'REACTIVE', 'REACTIVE', 2, 0),
  ('80000000-0000-4000-8000-0000000000c2', '80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-0000000000c0', 'EQA02', 'NEGATIVE', 'NON_REACTIVE', 'NON_REACTIVE', 0, 2);

select throws_ok(
  $sql$
    insert into public.iqc_aliquot_tubes (tenant_id, batch_id, comparison_id, eqa_sample_code, control_type, seq_no, tube_code)
    values ('80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-0000000000c0', '80000000-0000-4000-8000-0000000000c1', 'EQA01', 'POSITIVE', 1, 'EQA01/A1')
  $sql$,
  '23514',
  null,
  '16) tube_code chan sai tien to D/A (POSITIVE phai la /D1)'
);

insert into public.iqc_aliquot_tubes (id, tenant_id, batch_id, comparison_id, eqa_sample_code, control_type, seq_no, tube_code, volume_ul) values
  ('80000000-0000-4000-8000-0000000000d1', '80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-0000000000c0', '80000000-0000-4000-8000-0000000000c1', 'EQA01', 'POSITIVE', 1, 'EQA01/D1', 200.0),
  ('80000000-0000-4000-8000-0000000000d2', '80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-0000000000c0', '80000000-0000-4000-8000-0000000000c2', 'EQA02', 'NEGATIVE', 1, 'EQA02/A1', 200.0);

select throws_ok(
  $sql$
    insert into public.iqc_aliquot_tubes (tenant_id, batch_id, comparison_id, eqa_sample_code, control_type, seq_no, tube_code)
    values ('80000000-0000-4000-8000-00000000000a', '80000000-0000-4000-8000-0000000000c0', '80000000-0000-4000-8000-0000000000c1', 'EQA01', 'POSITIVE', 1, 'EQA01/D1')
  $sql$,
  '23505',
  null,
  '17) Chan trung tube_code trong cung tenant (23505)'
);

-- Tenant B được phép dùng cùng tube_code EQA01/D1 độc lập hoàn toàn
insert into public.iqc_aliquot_batches (
  id, tenant_id, batch_code, eqa_provider, eqa_round_code, retest_reagent_name, aliquot_date, performed_by
) values (
  '80000000-0000-4000-8000-0000000000cb', '80000000-0000-4000-8000-00000000000b',
  'TC-20261208-001', 'VEQAS', 'EQA-HIV-2026-04', 'Determine HIV', date '2026-12-08', '80000000-0000-4000-8000-000000000012'
);

select lives_ok(
  $sql$
    insert into public.iqc_aliquot_tubes (id, tenant_id, batch_id, eqa_sample_code, control_type, seq_no, tube_code)
    values ('80000000-0000-4000-8000-0000000000db', '80000000-0000-4000-8000-00000000000b', '80000000-0000-4000-8000-0000000000cb', 'EQA01', 'POSITIVE', 1, 'EQA01/D1')
  $sql$,
  '18) Tenant khac duoc phep sinh cung ma ong EQA01/D1 doc lap'
);

select throws_ok(
  $sql$ delete from public.iqc_aliquot_tubes where id = '80000000-0000-4000-8000-0000000000d1' $sql$,
  '42501',
  null,
  '19) Trigger chan DELETE cung ong mau tach chiet'
);

-- Đánh dấu USED rồi chặn quay ngược AVAILABLE
update public.iqc_aliquot_tubes
set status = 'USED', used_at = now(), used_by = '80000000-0000-4000-8000-000000000010'
where id = '80000000-0000-4000-8000-0000000000d1';

select throws_ok(
  $sql$ update public.iqc_aliquot_tubes set status = 'AVAILABLE' where id = '80000000-0000-4000-8000-0000000000d1' $sql$,
  '42501',
  null,
  '20) Ong USED khong the chuyen nguoc ve AVAILABLE'
);

-- Chặn DISCARDED -> USED
update public.iqc_aliquot_tubes set status = 'DISCARDED' where id = '80000000-0000-4000-8000-0000000000d2';

select throws_ok(
  $sql$ update public.iqc_aliquot_tubes set status = 'USED', used_at = now() where id = '80000000-0000-4000-8000-0000000000d2' $sql$,
  '42501',
  null,
  '21) Ong DISCARDED khong the chuyen sang USED'
);

select throws_ok(
  $sql$
    insert into public.iqc_aliquot_batches (tenant_id, batch_code, eqa_provider, eqa_round_code, retest_reagent_name, aliquot_date, performed_by)
    values ('80000000-0000-4000-8000-00000000000a', 'TC-PII-001', 'PID|NGUYEN VAN A', 'R1', 'Kit', date '2026-12-08', '80000000-0000-4000-8000-000000000010')
  $sql$,
  '23514',
  null,
  '22) Zero-PII CHECK chan PID| trong iqc_aliquot_batches'
);

-- ===========================================================================
-- 23-29) Phiếu IQC Định tính (Vạch C/T), Zero-PII, khóa sau APPROVED & cho gắn CAPA 1 lần khi FAIL
-- ===========================================================================
select throws_ok(
  $sql$
    insert into public.iqc_qualitative_records (
      tenant_id, record_code, performed_date, reagent_name, reagent_lot, reagent_expiry_date,
      control_source, conclusion, performed_by
    ) values (
      '80000000-0000-4000-8000-00000000000a', 'QUAL-PII-01', date '2026-12-08',
      'Test nhanh HIV', 'LOT01', date '2027-06-01', 'PID|123456', 'PASS',
      '80000000-0000-4000-8000-000000000010'
    )
  $sql$,
  '23514',
  null,
  '23) Zero-PII CHECK chan PID| trong control_source phieu dinh tinh'
);

-- Composite FK chặn gắn ống của Tenant B vào phiếu của Tenant A
select throws_ok(
  $sql$
    insert into public.iqc_qualitative_records (
      tenant_id, record_code, performed_date, reagent_name, reagent_lot, reagent_expiry_date,
      control_source, positive_aliquot_tube_id, conclusion, performed_by
    ) values (
      '80000000-0000-4000-8000-00000000000a', 'QUAL-X-01', date '2026-12-08',
      'Test nhanh HIV', 'LOT01', date '2027-06-01', 'Mau ngoai kiem VEQAS',
      '80000000-0000-4000-8000-0000000000db', 'PASS',
      '80000000-0000-4000-8000-000000000010'
    )
  $sql$,
  '23503',
  null,
  '24) Composite FK chan gan ong tach chiet cua tenant khac vao phieu dinh tinh'
);

insert into public.iqc_qualitative_records (
  id, tenant_id, record_code, performed_date, department, reagent_name, reagent_lot,
  reagent_expiry_date, control_source, positive_control_code, positive_aliquot_tube_id,
  conclusion, approval_status, performed_by, reviewed_by, reviewed_at
) values (
  '80000000-0000-4000-8000-0000000000e0', '80000000-0000-4000-8000-00000000000a',
  'QUAL-20261208-001', date '2026-12-08', 'IMMUNOLOGY', 'Determine HIV-1/2', 'LOT-HIV-09',
  date '2027-08-31', 'Mau ngoai kiem VEQAS tach chiet', 'EQA01/D1',
  '80000000-0000-4000-8000-0000000000d1', 'FAIL', 'DRAFT',
  '80000000-0000-4000-8000-000000000010', null, null
);

insert into public.iqc_qualitative_readings (
  id, tenant_id, record_id, line_order, control_type, control_code,
  control_line_c, test_line_t, observed_result, expected_result, is_pass
) values (
  '80000000-0000-4000-8000-0000000000e1', '80000000-0000-4000-8000-00000000000a',
  '80000000-0000-4000-8000-0000000000e0', 1, 'POSITIVE', 'EQA01/D1',
  'ABSENT', 'NEGATIVE', 'INVALID', 'POSITIVE', false
);

-- Duyệt phiếu -> khóa bất biến sửa/xóa record & readings
update public.iqc_qualitative_records
set approval_status = 'APPROVED', reviewed_by = '80000000-0000-4000-8000-000000000010', reviewed_at = now()
where id = '80000000-0000-4000-8000-0000000000e0';

select throws_ok(
  $sql$ delete from public.iqc_qualitative_records where id = '80000000-0000-4000-8000-0000000000e0' $sql$,
  '42501',
  null,
  '25) Trigger chan DELETE cung phieu dinh tinh da APPROVED'
);

select throws_ok(
  $sql$ update public.iqc_qualitative_records set conclusion = 'PASS' where id = '80000000-0000-4000-8000-0000000000e0' $sql$,
  '42501',
  null,
  '26) Trigger chan sua ket luan phieu dinh tinh da APPROVED'
);

select throws_ok(
  $sql$ update public.iqc_qualitative_readings set is_pass = true where id = '80000000-0000-4000-8000-0000000000e1' $sql$,
  '42501',
  null,
  '27) Trigger chan sua dong doc Vach C/T khi phieu cha da APPROVED'
);

select throws_ok(
  $sql$ delete from public.iqc_qualitative_readings where id = '80000000-0000-4000-8000-0000000000e1' $sql$,
  '42501',
  null,
  '28) Trigger chan xoa dong doc Vach C/T khi phieu cha da APPROVED'
);

-- Cho phép gắn capa_ticket_id lần đầu khi phiếu APPROVED có conclusion = 'FAIL', và chặn đổi lại
insert into public.capa_tickets (id, tenant_id, ticket_code, source_type, source_ref_id, part_a_json, created_by) values
  ('80000000-0000-4000-8000-0000000000f0', '80000000-0000-4000-8000-00000000000a', 'SKPH-T08-001', 'IQC', '80000000-0000-4000-8000-0000000000e0', '{"iqc_qualitative_record_id":"80000000-0000-4000-8000-0000000000e0"}'::jsonb, '80000000-0000-4000-8000-000000000010');

select lives_ok(
  $sql$ update public.iqc_qualitative_records set capa_ticket_id = '80000000-0000-4000-8000-0000000000f0' where id = '80000000-0000-4000-8000-0000000000e0' $sql$,
  '29) Cho phep gan capa_ticket_id lan dau cho phieu FAIL da APPROVED'
);

select throws_ok(
  $sql$ update public.iqc_qualitative_records set capa_ticket_id = null where id = '80000000-0000-4000-8000-0000000000e0' $sql$,
  '42501',
  null,
  '30) Chan go bo capa_ticket_id sau khi da lien ket'
);

-- 35) H3 regression: Chan doi record_id cua dong doc Vach C/T ra khoi phieu da APPROVED
insert into public.iqc_qualitative_records (
  id, tenant_id, record_code, performed_date, department, reagent_name, reagent_lot,
  reagent_expiry_date, control_source, conclusion, approval_status, performed_by
) values (
  '80000000-0000-4000-8000-0000000000e9', '80000000-0000-4000-8000-00000000000a',
  'QUAL-20261208-DRAFT', date '2026-12-08', 'IMMUNOLOGY', 'Determine HIV-1/2', 'LOT-HIV-09',
  date '2027-08-31', 'Mau ngoai kiem VEQAS', 'PASS', 'DRAFT',
  '80000000-0000-4000-8000-000000000010'
);

select throws_ok(
  $sql$ update public.iqc_qualitative_readings set record_id = '80000000-0000-4000-8000-0000000000e9' where id = '80000000-0000-4000-8000-0000000000e1' $sql$,
  '42501',
  null,
  '35) Trigger chan tach dong doc Vach C/T ra khoi phieu APPROVED bang UPDATE record_id'
);

-- 36) H5 regression: Chan them phieu dinh tinh vao ky thang da LOCKED (BIOCHEMISTRY 2026-10)
select throws_ok(
  $sql$
    insert into public.iqc_qualitative_records (
      tenant_id, record_code, performed_date, department, reagent_name, reagent_lot,
      reagent_expiry_date, control_source, conclusion, performed_by
    ) values (
      '80000000-0000-4000-8000-00000000000a', 'QUAL-LOCKED-MONTH', date '2026-10-15',
      'BIOCHEMISTRY', 'Kit Locked', 'LOT-L', date '2027-08-31', 'Mau chung', 'PASS',
      '80000000-0000-4000-8000-000000000010'
    )
  $sql$,
  'P0001',
  null,
  '36) Trigger chan INSERT phieu IQC dinh tinh vao ky thang da chot so LOCKED'
);

-- ===========================================================================
-- 31-34) Kiểm chứng RLS cô lập tenant & khóa ghi VIEWER dưới role vietqora_api
-- ===========================================================================
create temp table r08 (k text primary key, v text) on commit drop;

do $$
declare
  v_b_sees_a_events   int;
  v_b_sees_a_qual     int;
  v_b_sees_a_tubes    int;
  v_a_sees_own_all    int;
  v_vwr_insert_blk    boolean := false;
  v_vwr_update_blk    boolean := false;
  v_vwr_update_rows   int     := 0;
begin
  execute 'set local role vietqora_api';

  -- Ngữ cảnh Lab B
  perform set_config('app.current_tenant_id', '80000000-0000-4000-8000-00000000000b', true);
  perform set_config('app.current_user_id',   '80000000-0000-4000-8000-000000000012', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  select count(*) into v_b_sees_a_events from public.iqc_hard_lock_events where id = '80000000-0000-4000-8000-0000000000b1';
  select count(*) into v_b_sees_a_qual   from public.iqc_qualitative_records where id = '80000000-0000-4000-8000-0000000000e0';
  select count(*) into v_b_sees_a_tubes  from public.iqc_aliquot_tubes where id = '80000000-0000-4000-8000-0000000000d1';

  -- Ngữ cảnh Lab A (QA)
  perform set_config('app.current_tenant_id', '80000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   '80000000-0000-4000-8000-000000000010', true);
  select
    (select count(*) from public.iqc_hard_lock_events)
    + (select count(*) from public.iqc_aliquot_batches)
    + (select count(*) from public.iqc_aliquot_tubes)
    + (select count(*) from public.iqc_qualitative_records)
    + (select count(*) from public.iqc_qualitative_readings)
  into v_a_sees_own_all;

  -- Ngữ cảnh Lab A (VIEWER)
  perform set_config('app.current_user_id', '80000000-0000-4000-8000-000000000011', true);
  perform set_config('app.is_viewer',       'true', true);

  begin
    insert into public.iqc_aliquot_batches (
      tenant_id, batch_code, eqa_provider, eqa_round_code, retest_reagent_name, aliquot_date, performed_by
    ) values (
      '80000000-0000-4000-8000-00000000000a', 'TC-VWR-BLOCK', 'VEQAS', 'R2', 'Kit', date '2026-12-08', '80000000-0000-4000-8000-000000000011'
    );
  exception when insufficient_privilege then v_vwr_insert_blk := true; end;

  begin
    update public.iqc_aliquot_batches set process_notes = 'viewer-hack'
    where id = '80000000-0000-4000-8000-0000000000c0';
    get diagnostics v_vwr_update_rows = row_count;
  exception when insufficient_privilege then v_vwr_update_blk := true; end;

  execute 'reset role';
  insert into r08 values
    ('b_sees_a',        (v_b_sees_a_events + v_b_sees_a_qual + v_b_sees_a_tubes)::text),
    ('a_sees_own_all',  v_a_sees_own_all::text),
    ('vwr_insert_blk',  v_vwr_insert_blk::text),
    ('vwr_update_blk',  (v_vwr_update_blk or v_vwr_update_rows = 0)::text);
end;
$$;

select is((select v from r08 where k = 'b_sees_a'),        '0',    '31) Lab B thay 0 ban ghi Hard-Lock/Aliquot/Dinh tinh cua Lab A qua RLS');
select is((select v from r08 where k = 'a_sees_own_all'),  '7',    '32) Lab A doc du 7 ban ghi cua chinh minh tren cac bang M18');
select is((select v from r08 where k = 'vwr_insert_blk'),  'true', '33) VIEWER bi RLS chan INSERT vao bang M18 (42501)');
select is((select v from r08 where k = 'vwr_update_blk'),  'true', '34) VIEWER bi RLS chan UPDATE tren bang M18 (42501 / 0 dong)');

select * from finish();

rollback;
