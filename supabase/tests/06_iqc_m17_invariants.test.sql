-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 06: Toàn vẹn M17 (IQC Core, Immutability & Locks)
-- Chạy bằng: npx -y supabase test db
-- =============================================================================

begin;
set local time zone 'Asia/Ho_Chi_Minh';

select plan(30);

-- Dữ liệu mồi: 2 Lab độc lập
insert into public.tenants (id, code, name, status) values
  ('60000000-0000-4000-8000-00000000000a', 'T06-LAB-A', 'Phong xet nghiem 06A', 'ACTIVE'),
  ('60000000-0000-4000-8000-00000000000b', 'T06-LAB-B', 'Phong xet nghiem 06B', 'ACTIVE');

insert into auth.users (instance_id, id, aud, role, email, encrypted_password, email_confirmed_at, raw_app_meta_data, raw_user_meta_data, created_at, updated_at, confirmation_token, recovery_token, email_change_token_new, email_change) values
  ('00000000-0000-0000-0000-000000000000', '60000000-0000-4000-8000-000000000010', 'authenticated', 'authenticated', 't06.qa@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000000', '60000000-0000-4000-8000-000000000011', 'authenticated', 'authenticated', 't06.tk@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role, permission_flags) values
  ('60000000-0000-4000-8000-000000000010', '60000000-0000-4000-8000-00000000000a', 't06.qa@vietqora.test', 'QA-T06', 'QA T06', 'QA', '{}'::text[]),
  ('60000000-0000-4000-8000-000000000011', '60000000-0000-4000-8000-00000000000a', 't06.tk@vietqora.test', 'TK-T06', 'Truong Khoa T06', 'TRUONG_KHOA', array['REOPEN_LOCKED_PERIOD']);

insert into public.equipment (id, tenant_id, code, name, department, group_type) values
  ('60000000-0000-4000-8000-000000000020', '60000000-0000-4000-8000-00000000000a', 'EQ-T06', 'May sinh hoa T06', 'BIOCHEMISTRY', 'MAIN_ANALYZER');

insert into public.test_catalogs (id, tenant_id, code, name, department, data_type, tea_percent) values
  ('60000000-0000-4000-8000-000000000030', '60000000-0000-4000-8000-00000000000a', 'GLU-T06', 'Glucose T06', 'BIOCHEMISTRY', 'QUANT', 10.0),
  ('60000000-0000-4000-8000-000000000031', '60000000-0000-4000-8000-00000000000a', 'UR-T06',  'Urine Dipstick', 'URINALYSIS', 'SEMI_QUANT', null);

insert into public.qc_lots (id, tenant_id, lot_number, name, department, level, closed_expiry_date) values
  ('60000000-0000-4000-8000-000000000040', '60000000-0000-4000-8000-00000000000a', 'LOT-T06-1', 'QC L1 T06', 'BIOCHEMISTRY', 'L1', date '2027-12-31'),
  ('60000000-0000-4000-8000-000000000041', '60000000-0000-4000-8000-00000000000a', 'LOT-T06-2', 'QC L2 T06', 'URINALYSIS',   'L1', date '2027-12-31');

insert into public.iqc_chains (id, tenant_id, equipment_id, test_id, qc_lot_id, level_no) values
  ('60000000-0000-4000-8000-000000000050', '60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000020', '60000000-0000-4000-8000-000000000030', '60000000-0000-4000-8000-000000000040', 1),
  ('60000000-0000-4000-8000-000000000051', '60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000020', '60000000-0000-4000-8000-000000000031', '60000000-0000-4000-8000-000000000041', 1);

-- ===========================================================================
-- 1-4) Quyền bảng & hàm M17 (REVOKE DELETE & REVOKE EXECUTE FROM PUBLIC/anon/auth)
-- ===========================================================================
select is(
  has_table_privilege('vietqora_api', 'public.iqc_runs', 'DELETE')
  or has_table_privilege('vietqora_api', 'public.iqc_violations', 'DELETE'),
  false,
  '1) vietqora_api bi thu hoi quyen DELETE tren iqc_runs va iqc_violations'
);

select is(
  (
    select count(*)::integer
    from pg_proc p
    join pg_namespace n on n.oid = p.pronamespace
    where n.nspname = 'app'
      and p.proname in (
        'iqc_snapshot_limit_tea',
        'iqc_control_limits_guard_in_use',
        'lock_iqc_operations',
        '_iqc_period_is_locked_internal',
        'iqc_period_is_locked',
        'iqc_guard_month_lock_write',
        'iqc_guard_sigma_snapshot_write',
        'iqc_guard_department_locked',
        'iqc_guard_run_write',
        'iqc_guard_violation_write'
      )
      and (
        has_function_privilege('anon', p.oid, 'EXECUTE')
        or has_function_privilege('authenticated', p.oid, 'EXECUTE')
      )
  ),
  0,
  '2) anon/authenticated co 0 quyen EXECUTE tren toan bo 10 ham M17 trong schema app'
);

select is(
  (
    select count(*)::integer
    from pg_proc p
    join pg_namespace n on n.oid = p.pronamespace
    where n.nspname = 'app'
      and p.proname in (
        'iqc_snapshot_limit_tea',
        'iqc_control_limits_guard_in_use',
        '_iqc_period_is_locked_internal',
        'iqc_guard_month_lock_write',
        'iqc_guard_sigma_snapshot_write',
        'iqc_guard_department_locked',
        'iqc_guard_run_write',
        'iqc_guard_violation_write'
      )
      and has_function_privilege('vietqora_api', p.oid, 'EXECUTE')
  ),
  0,
  '3) vietqora_api khong goi truc tiep duoc cac ham trigger/internal M17'
);

select is(
  has_function_privilege('vietqora_api', 'app.lock_iqc_operations(uuid)', 'EXECUTE')
  and has_function_privilege('vietqora_api', 'app.iqc_period_is_locked(uuid, uuid, timestamptz)', 'EXECUTE'),
  true,
  '4) vietqora_api duoc cap quyen EXECUTE tren lock_iqc_operations va iqc_period_is_locked'
);

-- ===========================================================================
-- 5-6) Chống lạm dụng hàm app.* chéo tenant dưới role vietqora_api
-- ===========================================================================
create temp table r (k text primary key, v text) on commit drop;

do $$
declare
  v_lock_other_blk   boolean := false;
  v_period_other_blk boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '60000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   '60000000-0000-4000-8000-000000000010', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  begin
    perform app.lock_iqc_operations('60000000-0000-4000-8000-00000000000b');
  exception when insufficient_privilege then v_lock_other_blk := true; end;

  begin
    perform app.iqc_period_is_locked(
      '60000000-0000-4000-8000-00000000000b',
      '60000000-0000-4000-8000-000000000050',
      timestamptz '2026-10-15 10:00:00+07'
    );
  exception when insufficient_privilege then v_period_other_blk := true; end;

  execute 'reset role';
  insert into r values
    ('lock_other_blk',   v_lock_other_blk::text),
    ('period_other_blk', v_period_other_blk::text);
end;
$$;

select is((select v from r where k = 'lock_other_blk'),   'true', '5) lock_iqc_operations chan khoa cheo tenant (42501)');
select is((select v from r where k = 'period_other_blk'), 'true', '6) iqc_period_is_locked chan do trang thai khoa cheo tenant (42501)');

-- ===========================================================================
-- 7-12) Ràng buộc iqc_control_limits (step_target, NaN/Inf, snapshot TEa, guard in-use)
-- ===========================================================================
select throws_ok(
  $sql$
    insert into public.iqc_control_limits (tenant_id, chain_id, effective_from, target_mean, target_sd, step_target)
    values ('60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000050', date '2026-10-01', 100, 2, '{"levels":["-","+"],"expected":"-","tolerance_steps":0}'::jsonb)
  $sql$,
  '23514',
  null,
  '7) iqc_limit_target_kind chan moc vua co Mean/SD vua co step_target'
);

select throws_ok(
  $sql$
    insert into public.iqc_control_limits (tenant_id, chain_id, effective_from, step_target)
    values ('60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000051', date '2026-10-01', '{}'::jsonb)
  $sql$,
  '23514',
  null,
  '8) iqc_limit_target_kind chan step_target rong {}'
);

select throws_ok(
  $sql$
    insert into public.iqc_control_limits (tenant_id, chain_id, effective_from, target_mean, target_sd)
    values ('60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000050', date '2026-10-01', 100, 'NaN'::float8)
  $sql$,
  '23514',
  null,
  '9) iqc_limit_target_kind chan target_sd = NaN'
);

insert into public.iqc_control_limits (id, tenant_id, chain_id, effective_from, target_mean, target_sd) values
  ('60000000-0000-4000-8000-000000000060', '60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000050', date '2026-10-01', 100.0, 2.0);

insert into public.iqc_control_limits (id, tenant_id, chain_id, effective_from, step_target) values
  ('60000000-0000-4000-8000-000000000061', '60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000051', date '2026-10-01', '{"levels":["-","Tr","1+"],"expected":"Tr","tolerance_steps":1}'::jsonb);

select is(
  (select tea_percent from public.iqc_control_limits where id = '60000000-0000-4000-8000-000000000060'),
  10.0::double precision,
  '10) Trigger iqc_snapshot_limit_tea chup dung tea_percent = 10.0 cho moc QUANT'
);

select is(
  (select tea_percent is null from public.iqc_control_limits where id = '60000000-0000-4000-8000-000000000061'),
  true,
  '11) Moc step_target luon giu tea_percent IS NULL'
);

-- Chèn 1 điểm PASS không có violation và 1 điểm REJECT có violation (tháng 2026-10 giờ VN)
insert into public.iqc_runs (id, tenant_id, batch_id, equipment_id, test_id, qc_lot_id, chain_id, control_limit_id, level_no, value, z_score, status, source, measured_at, actor_id) values
  ('60000000-0000-4000-8000-000000000070', '60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-00000000007a', '60000000-0000-4000-8000-000000000020', '60000000-0000-4000-8000-000000000030', '60000000-0000-4000-8000-000000000040', '60000000-0000-4000-8000-000000000050', '60000000-0000-4000-8000-000000000060', 1, 100.0, 0.0, 'PASS', 'MANUAL', timestamptz '2026-10-15 08:00:00+07', '60000000-0000-4000-8000-000000000010'),
  ('60000000-0000-4000-8000-000000000071', '60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-00000000007b', '60000000-0000-4000-8000-000000000020', '60000000-0000-4000-8000-000000000030', '60000000-0000-4000-8000-000000000040', '60000000-0000-4000-8000-000000000050', '60000000-0000-4000-8000-000000000060', 1, 107.0, 3.5, 'REJECT', 'MANUAL', timestamptz '2026-10-15 09:00:00+07', '60000000-0000-4000-8000-000000000010');

insert into public.iqc_violations (id, tenant_id, run_id, chain_id, rule_code, severity, scope) values
  ('60000000-0000-4000-8000-000000000080', '60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000071', '60000000-0000-4000-8000-000000000050', '1-3s', 'REJECT', 'WITHIN_LEVEL');

select throws_ok(
  $sql$
    update public.iqc_control_limits
    set tea_percent = 15.0
    where id = '60000000-0000-4000-8000-000000000060'
  $sql$,
  '42501',
  null,
  '12) iqc_control_limits_guard_in_use chan sua tea_percent khi moc da co diem IQC'
);

select throws_ok(
  $sql$
    update public.iqc_control_limits
    set chain_id = '60000000-0000-4000-8000-000000000051'
    where id = '60000000-0000-4000-8000-000000000060'
  $sql$,
  '42501',
  null,
  '13) iqc_control_limits_guard_in_use chan doi chain_id khi moc da co diem IQC'
);

select throws_ok(
  $sql$
    update public.iqc_control_limits
    set effective_to = date '2026-10-14'
    where id = '60000000-0000-4000-8000-000000000060'
  $sql$,
  '42501',
  null,
  '14) iqc_control_limits_guard_in_use chan rut ngan effective_to truoc ngay chay IQC'
);

-- ===========================================================================
-- 15-21) Bất biến iqc_runs & iqc_violations (kể cả kỳ mở) + capa_iqc_batch_unique
-- ===========================================================================
select throws_ok(
  $sql$
    delete from public.iqc_runs where id = '60000000-0000-4000-8000-000000000070'
  $sql$,
  '42501',
  null,
  '15) Trigger chan DELETE tren diem IQC PASS khong co violation (42501)'
);

select throws_ok(
  $sql$
    update public.iqc_runs set value = 101.0 where id = '60000000-0000-4000-8000-000000000070'
  $sql$,
  '42501',
  null,
  '16) Trigger chan UPDATE cot do luong (value) ngay ca khi ky dang mo'
);

select throws_ok(
  $sql$
    update public.iqc_runs set measured_at = timestamptz '2026-11-01 08:00:00+07' where id = '60000000-0000-4000-8000-000000000070'
  $sql$,
  '42501',
  null,
  '17) Trigger chan UPDATE doi measured_at cua diem IQC'
);

select lives_ok(
  $sql$
    update public.iqc_runs set corrective_note = 'Kiem tra lai thuoc thu' where id = '60000000-0000-4000-8000-000000000071'
  $sql$,
  '18) Cho phep cap nhat corrective_note trong ky dang mo'
);

select throws_ok(
  $sql$
    delete from public.iqc_violations where id = '60000000-0000-4000-8000-000000000080'
  $sql$,
  '42501',
  null,
  '19) Trigger chan DELETE tren iqc_violations (42501)'
);

select throws_ok(
  $sql$
    update public.iqc_violations set rule_code = '1-2s', severity = 'WARNING' where id = '60000000-0000-4000-8000-000000000080'
  $sql$,
  '42501',
  null,
  '20) Trigger chan sua rule_code/severity tren iqc_violations'
);

-- capa_iqc_batch_unique: chặn trùng iqc_batch_id, nhưng cho phép 2 phiếu khác batch cùng equipment_id
insert into public.capa_tickets (id, tenant_id, ticket_code, source_type, source_ref_id, part_a_json, created_by) values
  ('60000000-0000-4000-8000-000000000090', '60000000-0000-4000-8000-00000000000a', 'SKPH-T06-001', 'IQC', '60000000-0000-4000-8000-000000000020', '{"iqc_batch_id":"60000000-0000-4000-8000-00000000007b","equipment_id":"60000000-0000-4000-8000-000000000020"}'::jsonb, '60000000-0000-4000-8000-000000000010');

select throws_ok(
  $sql$
    insert into public.capa_tickets (tenant_id, ticket_code, source_type, source_ref_id, part_a_json, created_by)
    values ('60000000-0000-4000-8000-00000000000a', 'SKPH-T06-DUP', 'IQC', '60000000-0000-4000-8000-00000000007b', '{"iqc_batch_id":"60000000-0000-4000-8000-00000000007b"}'::jsonb, '60000000-0000-4000-8000-000000000010')
  $sql$,
  '23505',
  null,
  '21) capa_iqc_batch_unique chan tao 2 phieu SKPH cho cung iqc_batch_id'
);

select lives_ok(
  $sql$
    insert into public.capa_tickets (tenant_id, ticket_code, source_type, source_ref_id, part_a_json, created_by)
    values ('60000000-0000-4000-8000-00000000000a', 'SKPH-T06-002', 'IQC', '60000000-0000-4000-8000-000000000020', '{"iqc_batch_id":"60000000-0000-4000-8000-00000000007c","equipment_id":"60000000-0000-4000-8000-000000000020"}'::jsonb, '60000000-0000-4000-8000-000000000010')
  $sql$,
  '22) capa_iqc_batch_unique cho phep 2 phieu SKPH khac iqc_batch_id tren cung thiet bi'
);

-- ===========================================================================
-- 23-30) Khóa kỳ theo giờ VN, chặn đổi department lách khóa, và REOPEN_LOCKED_PERIOD
-- ===========================================================================
insert into public.iqc_month_locks (id, tenant_id, department, period_ym, status, locked_by, locked_at) values
  ('60000000-0000-4000-8000-0000000000a0', '60000000-0000-4000-8000-00000000000a', 'BIOCHEMISTRY', '2026-10', 'LOCKED', '60000000-0000-4000-8000-000000000011', now());

select throws_ok(
  $sql$
    insert into public.iqc_runs (tenant_id, equipment_id, test_id, qc_lot_id, chain_id, control_limit_id, level_no, value, z_score, status, source, measured_at)
    values ('60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000020', '60000000-0000-4000-8000-000000000030', '60000000-0000-4000-8000-000000000040', '60000000-0000-4000-8000-000000000050', '60000000-0000-4000-8000-000000000060', 1, 100.0, 0.0, 'PASS', 'MANUAL', timestamptz '2026-10-31 16:59:59+00')
  $sql$,
  'P0001',
  null,
  '23) Chan INSERT vao ky 2026-10 da khoa (2026-10-31 23:59:59+07)'
);

select lives_ok(
  $sql$
    insert into public.iqc_runs (tenant_id, equipment_id, test_id, qc_lot_id, chain_id, control_limit_id, level_no, value, z_score, status, source, measured_at)
    values ('60000000-0000-4000-8000-00000000000a', '60000000-0000-4000-8000-000000000020', '60000000-0000-4000-8000-000000000030', '60000000-0000-4000-8000-000000000040', '60000000-0000-4000-8000-000000000050', '60000000-0000-4000-8000-000000000060', 1, 100.0, 0.0, 'PASS', 'MANUAL', timestamptz '2026-10-31 17:00:00+00')
  $sql$,
  '24) Cho phep INSERT o moc 2026-11-01 00:00:00+07 (2026-10-31 17:00:00Z)'
);

select throws_ok(
  $sql$
    update public.test_catalogs set department = 'TEMP_BYPASS' where id = '60000000-0000-4000-8000-000000000030'
  $sql$,
  'P0001',
  null,
  '25) Chan doi test_catalogs.department de lach khoa ky IQC'
);

select throws_ok(
  $sql$
    update public.qc_lots set department = 'TEMP_BYPASS' where id = '60000000-0000-4000-8000-000000000040'
  $sql$,
  'P0001',
  null,
  '26) Chan doi qc_lots.department de lach khoa ky IQC'
);

select throws_ok(
  $sql$
    update public.iqc_violations set resolved_at = now() where id = '60000000-0000-4000-8000-000000000080'
  $sql$,
  'P0001',
  null,
  '27) Chan sua iqc_violations khi diem IQC cha thuoc ky da khoa'
);

-- Đóng dấu month_locked_at khi chốt sổ -> ĐƯỢC; sửa kèm corrective_note -> BỊ CHẶN
select lives_ok(
  $sql$
    update public.iqc_runs set month_locked_at = now() where id = '60000000-0000-4000-8000-000000000070'
  $sql$,
  '28) Cho phep dong dau month_locked_at khi chot so ma khong doi cot khac'
);

-- Kiểm tra REOPEN_LOCKED_PERIOD: QA (không có cờ) bị chặn, Trưởng khoa (có cờ) mở khóa được!
do $$
declare
  v_qa_reopen_run_blk    boolean := false;
  v_qa_reopen_lock_blk   boolean := false;
  v_tk_reopen_tamper_blk boolean := false;
  v_tk_reopen_ok         boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', '60000000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   '60000000-0000-4000-8000-000000000010', true);
  perform set_config('app.is_super',          'false', true);
  perform set_config('app.is_viewer',         'false', true);
  perform set_config('app.permission_flags',  '', true);

  begin
    update public.iqc_runs set month_locked_at = null where id = '60000000-0000-4000-8000-000000000070';
  exception when raise_exception or insufficient_privilege then v_qa_reopen_run_blk := true; end;

  begin
    update public.iqc_month_locks set status = 'REOPENED' where id = '60000000-0000-4000-8000-0000000000a0';
  exception when insufficient_privilege then v_qa_reopen_lock_blk := true; end;

  -- Chuyển sang Trưởng khoa có cờ REOPEN_LOCKED_PERIOD
  perform set_config('app.current_user_id',  '60000000-0000-4000-8000-000000000011', true);
  perform set_config('app.permission_flags', 'REOPEN_LOCKED_PERIOD', true);

  -- Không được phép sửa kèm corrective_note trong cùng lệnh xóa month_locked_at
  begin
    update public.iqc_runs set month_locked_at = null, corrective_note = 'Tamper' where id = '60000000-0000-4000-8000-000000000070';
  exception when raise_exception or insufficient_privilege then v_tk_reopen_tamper_blk := true; end;

  -- Mở khóa hợp lệ: xóa dấu month_locked_at rồi chuyển iqc_month_locks -> REOPENED
  update public.iqc_runs set month_locked_at = null where id = '60000000-0000-4000-8000-000000000070';
  update public.iqc_month_locks set status = 'REOPENED' where id = '60000000-0000-4000-8000-0000000000a0';
  v_tk_reopen_ok := true;

  execute 'reset role';
  insert into r values
    ('qa_reopen_blk',        (v_qa_reopen_run_blk and v_qa_reopen_lock_blk)::text),
    ('tk_reopen_clean_flow', (v_tk_reopen_tamper_blk and v_tk_reopen_ok)::text);
end;
$$;

select is((select v from r where k = 'qa_reopen_blk'),        'true', '29) QA khong co co REOPEN_LOCKED_PERIOD bi chan mo khoa iqc_runs va iqc_month_locks');
select is((select v from r where k = 'tk_reopen_clean_flow'), 'true', '30) Co REOPEN_LOCKED_PERIOD mo khoa sach (phoi hop M17+M05) va van chan sua kem cot khac');

select * from finish();

rollback;
