-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 15: M28 Phân công Người thực hiện Đợt EQA (eqa_rounds)
-- =============================================================================

begin;
select plan(18);

insert into public.tenants (id, code, name, status) values
  ('a2800000-0000-4000-8000-00000000000a', 'M28-A', 'M28 Lab A', 'ACTIVE'),
  ('a2800000-0000-4000-8000-00000000000b', 'M28-B', 'M28 Lab B', 'ACTIVE');

insert into auth.users (instance_id, id, aud, role, email, encrypted_password,
  email_confirmed_at, raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
  confirmation_token, recovery_token, email_change_token_new, email_change) values
  ('00000000-0000-0000-0000-000000000000', 'a2810000-0000-4000-8000-000000000001', 'authenticated', 'authenticated', 'm28tk@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000002', 'a2810000-0000-4000-8000-000000000002', 'authenticated', 'authenticated', 'm28ktv@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-000000000003', 'a2810000-0000-4000-8000-000000000003', 'authenticated', 'authenticated', 'm28vwr@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-4000-8000-00000000000b', 'a2810000-0000-4000-8000-00000000000b', 'authenticated', 'authenticated', 'm28b@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role, is_active) values
  ('a2810000-0000-4000-8000-000000000001', 'a2800000-0000-4000-8000-00000000000a', 'm28tk@vietqora.test',  'M28-TK',  'Truong khoa M28 A', 'TRUONG_KHOA', true),
  ('a2810000-0000-4000-8000-000000000002', 'a2800000-0000-4000-8000-00000000000a', 'm28ktv@vietqora.test', 'M28-KTV', 'KTV M28 A',         'LAB_STAFF',   true),
  ('a2810000-0000-4000-8000-000000000003', 'a2800000-0000-4000-8000-00000000000a', 'm28vwr@vietqora.test', 'M28-VWR', 'Viewer M28 A',      'VIEWER',      true),
  ('a2810000-0000-4000-8000-00000000000b', 'a2800000-0000-4000-8000-00000000000b', 'm28b@vietqora.test',   'M28-B',   'Staff M28 B',       'LAB_ADMIN',   true);

insert into public.eqa_programs (id, tenant_id, provider_name, program_name, program_code, cycle_year) values
  ('a2850000-0000-4000-8000-000000000001', 'a2800000-0000-4000-8000-00000000000a', 'VEQAS', 'Hóa sinh M28',  'M28-BIO', 2026),
  ('a2850000-0000-4000-8000-000000000002', 'a2800000-0000-4000-8000-00000000000a', 'VEQAS', 'Huyết học M28', 'M28-HEM', 2026),
  ('a2850000-0000-4000-8000-00000000000b', 'a2800000-0000-4000-8000-00000000000b', 'VEQAS', 'Hóa sinh B',    'M28-B',   2026);

-- 1..5: Schema cột, FK kép và partial index
select has_column('public', 'eqa_rounds', 'assigned_to', 'eqa_rounds có cột assigned_to');
select has_column('public', 'eqa_rounds', 'assigned_by', 'eqa_rounds có cột assigned_by');
select has_column('public', 'eqa_rounds', 'assigned_at', 'eqa_rounds có cột assigned_at');
select is(
  (select count(*) from pg_constraint where conname in ('eqa_rounds_assigned_to_fkey', 'eqa_rounds_assigned_by_fkey')),
  2::bigint,
  'FK kép (tenant_id, assigned_to) và (tenant_id, assigned_by) tồn tại'
);
select ok(
  exists (select 1 from pg_indexes where schemaname = 'public' and indexname = 'idx_eqa_rounds_tenant_assigned_to'),
  'partial index idx_eqa_rounds_tenant_assigned_to tồn tại'
);

-- 6..7: FK kép chặn gán nhân sự khác Lab (23503)
select throws_ok($sql$
  insert into public.eqa_rounds (tenant_id, program_id, program_name, round_code, due_date, phase, assigned_to, assigned_by, assigned_at)
  values ('a2800000-0000-4000-8000-00000000000a', 'a2850000-0000-4000-8000-000000000001', 'Hóa sinh M28', 'M28-X1', current_date, 'PHASE_A_SUBMIT',
          'a2810000-0000-4000-8000-00000000000b', 'a2810000-0000-4000-8000-000000000001', now())
$sql$, '23503', null, 'FK kép chặn gán assigned_to thuộc Lab khác');

select throws_ok($sql$
  insert into public.eqa_rounds (tenant_id, program_id, program_name, round_code, due_date, phase, assigned_to, assigned_by, assigned_at)
  values ('a2800000-0000-4000-8000-00000000000a', 'a2850000-0000-4000-8000-000000000001', 'Hóa sinh M28', 'M28-X2', current_date, 'PHASE_A_SUBMIT',
          'a2810000-0000-4000-8000-000000000002', 'a2810000-0000-4000-8000-00000000000b', now())
$sql$, '23503', null, 'FK kép chặn gán assigned_by thuộc Lab khác');

-- 8..10: 1 nhân viên được gán đồng thời nhiều chương trình trong cùng 1 đợt hợp lệ
select lives_ok($sql$
  insert into public.eqa_rounds (id, tenant_id, program_id, program_name, round_code, due_date, phase, assigned_to, assigned_by, assigned_at)
  values ('a2860000-0000-4000-8000-000000000001', 'a2800000-0000-4000-8000-00000000000a', 'a2850000-0000-4000-8000-000000000001', 'Hóa sinh M28', 'EQA-2026-D01', current_date, 'PHASE_A_SUBMIT',
          'a2810000-0000-4000-8000-000000000002', 'a2810000-0000-4000-8000-000000000001', now())
$sql$, 'Gán KTV cho chương trình 1 trong đợt EQA-2026-D01 thành công');

select lives_ok($sql$
  insert into public.eqa_rounds (id, tenant_id, program_id, program_name, round_code, due_date, phase, assigned_to, assigned_by, assigned_at)
  values ('a2860000-0000-4000-8000-000000000002', 'a2800000-0000-4000-8000-00000000000a', 'a2850000-0000-4000-8000-000000000002', 'Huyết học M28', 'EQA-2026-D01', current_date, 'PHASE_B_EVAL',
          'a2810000-0000-4000-8000-000000000002', 'a2810000-0000-4000-8000-000000000001', now())
$sql$, 'Gán cùng 1 KTV cho chương trình 2 trong cùng đợt EQA-2026-D01 thành công');

select is(
  (select count(*) from public.eqa_rounds where tenant_id = 'a2800000-0000-4000-8000-00000000000a' and assigned_to = 'a2810000-0000-4000-8000-000000000002'),
  2::bigint,
  '1 nhân viên xuất hiện đồng thời trên 2 chương trình cùng đợt'
);

-- 11..12: Đợt LOCKED và VOID chặn thay đổi assigned_to (42501)
update public.eqa_rounds set phase = 'LOCKED' where id = 'a2860000-0000-4000-8000-000000000002';
select throws_ok($sql$
  update public.eqa_rounds set assigned_to = 'a2810000-0000-4000-8000-000000000001'
   where id = 'a2860000-0000-4000-8000-000000000002'
$sql$, '42501', null, 'Đợt LOCKED chặn thay đổi assigned_to');

insert into public.eqa_rounds (id, tenant_id, program_id, program_name, round_code, due_date, phase)
values ('a2860000-0000-4000-8000-000000000003', 'a2800000-0000-4000-8000-00000000000a', 'a2850000-0000-4000-8000-000000000001', 'Hóa sinh M28', 'EQA-2026-VOID', current_date, 'PHASE_A_SUBMIT');
update public.eqa_rounds set phase = 'VOID'
 where id = 'a2860000-0000-4000-8000-000000000003';
select throws_ok($sql$
  update public.eqa_rounds set assigned_to = 'a2810000-0000-4000-8000-000000000002'
   where id = 'a2860000-0000-4000-8000-000000000003'
$sql$, '42501', null, 'Đợt VOID chặn thay đổi assigned_to');

-- 13..14: Trigger DB chặn gán VIEWER (23514) & cố định search_path SECURITY DEFINER
select throws_ok($sql$
  update public.eqa_rounds set assigned_to = 'a2810000-0000-4000-8000-000000000003'
   where id = 'a2860000-0000-4000-8000-000000000001'
$sql$, '23514', null, 'Trigger chặn gán tài khoản VIEWER làm người thực hiện');

select ok(
  (select prosecdef and (proconfig @> array['search_path=pg_catalog, public, app'])
     from pg_proc where proname = 'eqa_rounds_assigned_to_guard' and pronamespace = 'app'::regnamespace limit 1),
  'app.eqa_rounds_assigned_to_guard là SECURITY DEFINER với search_path cố định'
);

-- 13..16: Kiểm tra RLS dưới SET LOCAL ROLE vietqora_api (cross-tenant & VIEWER bị chặn)
create temp table m28_rls (k text primary key, v text) on commit drop;

do $$
declare
  v_cross_ins_blocked  boolean := false;
  v_cross_visible      bigint  := -1;
  v_viewer_ins_blocked boolean := false;
  v_viewer_upd_blocked boolean := false;
begin
  execute 'set local role vietqora_api';

  -- Lab B không thể nhìn thấy hoặc chèn đợt vào Lab A
  perform set_config('app.current_tenant_id', 'a2800000-0000-4000-8000-00000000000b', true);
  perform set_config('app.current_user_id',   'a2810000-0000-4000-8000-00000000000b', true);
  perform set_config('app.is_super',          'false', true);

  begin
    insert into public.eqa_rounds (tenant_id, program_id, program_name, round_code, due_date, phase, assigned_to)
    values ('a2800000-0000-4000-8000-00000000000a', 'a2850000-0000-4000-8000-000000000001', 'Hóa sinh M28', 'M28-RLS-CROSS', current_date, 'PHASE_A_SUBMIT', 'a2810000-0000-4000-8000-000000000002');
  exception when insufficient_privilege then
    v_cross_ins_blocked := true;
  end;

  select count(*) into v_cross_visible
    from public.eqa_rounds
   where id = 'a2860000-0000-4000-8000-000000000001';

  -- VIEWER Lab A bị chặn INSERT/UPDATE eqa_rounds dưới vietqora_api
  perform set_config('app.current_tenant_id', 'a2800000-0000-4000-8000-00000000000a', true);
  perform set_config('app.current_user_id',   'a2810000-0000-4000-8000-000000000003', true);
  perform set_config('app.is_super',          'false', true);

  begin
    insert into public.eqa_rounds (tenant_id, program_id, program_name, round_code, due_date, phase, assigned_to)
    values ('a2800000-0000-4000-8000-00000000000a', 'a2850000-0000-4000-8000-000000000001', 'Hóa sinh M28', 'M28-VWR-INS', current_date, 'PHASE_A_SUBMIT', 'a2810000-0000-4000-8000-000000000002');
  exception when insufficient_privilege then
    v_viewer_ins_blocked := true;
  end;

  begin
    update public.eqa_rounds
       set assigned_to = 'a2810000-0000-4000-8000-000000000001'
     where id = 'a2860000-0000-4000-8000-000000000001';
    if not found then
      v_viewer_upd_blocked := true;
    end if;
  exception when insufficient_privilege then
    v_viewer_upd_blocked := true;
  end;

  execute 'reset role';

  insert into m28_rls values
    ('cross_ins_blocked',  v_cross_ins_blocked::text),
    ('cross_visible',      v_cross_visible::text),
    ('viewer_ins_blocked', v_viewer_ins_blocked::text),
    ('viewer_upd_blocked', v_viewer_upd_blocked::text);
end $$;

select is((select v from m28_rls where k = 'cross_ins_blocked'),  'true', 'RLS vietqora_api chặn Lab B insert đợt vào Lab A');
select is((select v from m28_rls where k = 'cross_visible'),      '0',    'RLS vietqora_api ẩn hoàn toàn đợt Lab A khỏi Lab B');
select is((select v from m28_rls where k = 'viewer_ins_blocked'), 'true', 'RLS vietqora_api chặn VIEWER insert eqa_rounds');
select is((select v from m28_rls where k = 'viewer_upd_blocked'), 'true', 'RLS vietqora_api chặn VIEWER update assigned_to');

select * from finish();
rollback;
