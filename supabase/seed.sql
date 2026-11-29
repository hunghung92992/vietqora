-- =============================================================================
-- VIETQORA — Seed dữ liệu demo cho Supabase LOCAL (chạy sau migration khi
-- `npx supabase db reset`). KHÔNG dùng cho môi trường thật.
--
-- Tài khoản đăng nhập local:
--   qc.demo@vietqora.local / VietqoraDemo#2026  (ADMIN của Lab demo, LAB-04)
--
-- Dữ liệu IQC: 1 khu vực IQC, Glucose trên Cobas c503, vật liệu QC 2 mức,
-- 1 lô, khoảng kiểm soát EFFECTIVE, 20 lượt chạy (2 mức/lượt) gồm vài điểm
-- vượt ±2SD / ±3SD. Trạng thái đánh giá để PENDING — API sẽ đánh giá Westgard
-- (CALC-003) khi người dùng bấm "Đánh giá" hoặc nhập điểm mới.
-- =============================================================================

do $$
declare
  v_tenant   uuid := '11111111-0000-4000-8000-000000000001';
  v_user     uuid := '11111111-0000-4000-8000-000000000002';
  v_lab      uuid := '11111111-0000-4000-8000-000000000003';
  v_analyte  uuid := '11111111-0000-4000-8000-000000000004';
  v_instr    uuid := '11111111-0000-4000-8000-000000000005';
  v_method   uuid := '11111111-0000-4000-8000-000000000006';
  v_material uuid := '11111111-0000-4000-8000-000000000007';
  v_lot      uuid := '11111111-0000-4000-8000-000000000008';
  v_chain    uuid := '11111111-0000-4000-8000-000000000009';
  v_limit1   uuid := '11111111-0000-4000-8000-00000000000a';
  v_limit2   uuid := '11111111-0000-4000-8000-00000000000b';
  v_run      uuid;
  v_day      int;
  v_l1       double precision[] := array[
    5.48, 5.54, 5.42, 5.61, 5.39, 5.52, 5.75, 5.47, 5.58, 5.74,
    5.77, 5.49, 5.44, 5.53, 5.87, 5.51, 5.46, 5.21, 5.55, 5.49];
  v_l2       double precision[] := array[
    15.10, 14.82, 15.31, 15.05, 14.71, 15.22, 15.18, 14.95, 15.41, 15.62,
    15.08, 14.66, 14.90, 15.12, 15.35, 14.30, 15.02, 15.19, 14.88, 15.06];
begin
  -- Tài khoản Supabase Auth (GoTrue) — mật khẩu bcrypt bằng pgcrypto.
  insert into auth.users (
    instance_id, id, aud, role, email, encrypted_password,
    email_confirmed_at, raw_app_meta_data, raw_user_meta_data,
    created_at, updated_at, confirmation_token, recovery_token,
    email_change_token_new, email_change
  ) values (
    '00000000-0000-0000-0000-000000000000', v_user, 'authenticated', 'authenticated',
    'qc.demo@vietqora.local', crypt('VietqoraDemo#2026', gen_salt('bf')),
    now(), '{"provider":"email","providers":["email"]}'::jsonb,
    '{"full_name":"KTV Nội kiểm (Demo)"}'::jsonb,
    now(), now(), '', '', '', ''
  ) on conflict (id) do nothing;

  insert into auth.identities (
    id, user_id, provider_id, identity_data, provider,
    last_sign_in_at, created_at, updated_at
  ) values (
    v_user, v_user, v_user::text,
    jsonb_build_object('sub', v_user::text, 'email', 'qc.demo@vietqora.local', 'email_verified', true),
    'email', now(), now(), now()
  ) on conflict do nothing;

  insert into public.saas_tenants (id, lab_code, lab_name, status, subscription_plan)
  values (v_tenant, 'demo-lab', 'Khoa Xét nghiệm Demo', 'LAB-04', 'FREE')
  on conflict (id) do nothing;

  insert into public.iam_users (id, tenant_id, email, role_code)
  values (v_user, v_tenant, 'qc.demo@vietqora.local', 'ADMIN')
  on conflict (id) do nothing;

  insert into public.iam_member_permissions (
    tenant_id, user_id, module_code, can_view, can_create, can_update,
    can_delete, can_approve, can_export
  ) values (v_tenant, v_user, 'MOD-003', true, true, true, true, true, true)
  on conflict (tenant_id, user_id, module_code) do nothing;

  insert into public.iqc_labs (id, tenant_id, name)
  values (v_lab, v_tenant, 'Hóa sinh — Khu vực 1')
  on conflict (id) do nothing;

  insert into public.iqc_analytes (id, tenant_id, lab_id, code, name, unit, tea_pct, allowable_cv_pct, quality_source)
  values (v_analyte, v_tenant, v_lab, 'GLU', 'Glucose', 'mmol/L', 6.9, 2.9, 'CLIA 2024')
  on conflict (id) do nothing;

  insert into public.iqc_instruments (id, tenant_id, lab_id, code, name, manufacturer)
  values (v_instr, v_tenant, v_lab, 'C503-01', 'Cobas c503 #01', 'Roche')
  on conflict (id) do nothing;

  insert into public.iqc_methods (id, tenant_id, lab_id, name, principle)
  values (v_method, v_tenant, v_lab, 'Hexokinase', 'UV')
  on conflict (id) do nothing;

  insert into public.iqc_qc_materials (id, tenant_id, lab_id, name, manufacturer, levels_count)
  values (v_material, v_tenant, v_lab, 'PreciControl ClinChem Multi', 'Roche', 2)
  on conflict (id) do nothing;

  insert into public.iqc_qc_lots (id, tenant_id, qc_material_id, lot_code, opened_date, closed_expiry_date, open_expiry_date, status)
  values (v_lot, v_tenant, v_material, 'QC-GLU-26A', date '2026-11-01', date '2027-06-30', date '2026-12-01', 'OPENED')
  on conflict (id) do nothing;

  insert into public.iqc_chains (id, tenant_id, lab_id, analyte_id, instrument_id, method_id, qc_material_id, display_color)
  values (v_chain, v_tenant, v_lab, v_analyte, v_instr, v_method, v_material, '#0f4c81')
  on conflict (id) do nothing;

  insert into public.iqc_control_limits (id, tenant_id, chain_id, lot_id, level_no, mfg_mean, mean, sd, effective_from, status)
  values
    (v_limit1, v_tenant, v_chain, v_lot, 1, 5.50, 5.50, 0.11, date '2026-11-01', 'EFFECTIVE'),
    (v_limit2, v_tenant, v_chain, v_lot, 2, 15.00, 15.00, 0.30, date '2026-11-01', 'EFFECTIVE')
  on conflict (id) do nothing;

  -- 20 lượt chạy liên tiếp từ 2026-11-10.
  for v_day in 1..20 loop
    insert into public.iqc_runs (tenant_id, lab_id, run_date, run_index, entered_by)
    values (v_tenant, v_lab, date '2026-11-09' + v_day, 1, v_user)
    on conflict (lab_id, run_date, run_index) do nothing;

    select id into v_run from public.iqc_runs
    where lab_id = v_lab and run_date = date '2026-11-09' + v_day and run_index = 1;

    insert into public.iqc_measurements (
      tenant_id, run_id, chain_id, lot_id, control_limit_id, level_no,
      measured_value, sdi, eval_status, created_by
    ) values
      (v_tenant, v_run, v_chain, v_lot, v_limit1, 1, v_l1[v_day], (v_l1[v_day] - 5.50) / 0.11, 'PENDING', v_user),
      (v_tenant, v_run, v_chain, v_lot, v_limit2, 2, v_l2[v_day], (v_l2[v_day] - 15.00) / 0.30, 'PENDING', v_user)
    on conflict do nothing;
  end loop;
end;
$$;
