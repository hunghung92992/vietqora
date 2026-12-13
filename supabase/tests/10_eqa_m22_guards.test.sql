-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 10: M22 EQA hardening
-- =============================================================================

begin;
select plan(36);

insert into public.tenants (id, code, name, status) values
  ('a2000000-0000-4000-8000-00000000000a', 'M22-A', 'M22 Lab A', 'ACTIVE'),
  ('a2000000-0000-4000-8000-00000000000b', 'M22-B', 'M22 Lab B', 'ACTIVE');

insert into auth.users (instance_id, id, aud, role, email, encrypted_password,
  email_confirmed_at, raw_app_meta_data, raw_user_meta_data, created_at, updated_at,
  confirmation_token, recovery_token, email_change_token_new, email_change) values
  ('00000000-0000-0000-0000-000000000000', 'a2100000-0000-4000-8000-00000000000a', 'authenticated', 'authenticated', 'm22a@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', ''),
  ('00000000-0000-0000-0000-000000000000', 'a2100000-0000-4000-8000-00000000000b', 'authenticated', 'authenticated', 'm22b@vietqora.test', 'x', now(), '{}'::jsonb, '{}'::jsonb, now(), now(), '', '', '', '');

insert into public.users (id, tenant_id, email, employee_code, full_name, role) values
  ('a2100000-0000-4000-8000-00000000000a', 'a2000000-0000-4000-8000-00000000000a', 'm22a@vietqora.test', 'M22-A', 'M22 A', 'LAB_ADMIN'),
  ('a2100000-0000-4000-8000-00000000000b', 'a2000000-0000-4000-8000-00000000000b', 'm22b@vietqora.test', 'M22-B', 'M22 B', 'LAB_ADMIN');

insert into public.equipment (id, tenant_id, code, name, group_type)
values ('a2200000-0000-4000-8000-00000000000a', 'a2000000-0000-4000-8000-00000000000a', 'M22-EQA', 'M22 analyzer', 'MAIN_ANALYZER');
insert into public.test_catalogs (id, tenant_id, code, name)
values ('a2300000-0000-4000-8000-00000000000a', 'a2000000-0000-4000-8000-00000000000a', 'M22-GLU', 'M22 glucose');
insert into public.capa_tickets (id, tenant_id, ticket_code, source_type)
values ('a2400000-0000-4000-8000-00000000000a', 'a2000000-0000-4000-8000-00000000000a', 'M22-CAPA-1', 'EQA');
insert into public.eqa_programs (id, tenant_id, provider_name, program_name, program_code, cycle_year)
values
  ('a2500000-0000-4000-8000-00000000000a', 'a2000000-0000-4000-8000-00000000000a', 'VEQAS', 'M22 program', 'M22-P', 2026),
  ('a2500000-0000-4000-8000-00000000000b', 'a2000000-0000-4000-8000-00000000000b', 'VEQAS', 'M22 program B', 'M22-P', 2026);
insert into public.eqa_rounds (id, tenant_id, program_id, program_name, round_code, due_date, phase)
values
  ('a2600000-0000-4000-8000-00000000000a', 'a2000000-0000-4000-8000-00000000000a', 'a2500000-0000-4000-8000-00000000000a', 'M22 program', 'M22-R1', current_date, 'PHASE_B_EVAL'),
  ('a2600000-0000-4000-8000-00000000000b', 'a2000000-0000-4000-8000-00000000000b', 'a2500000-0000-4000-8000-00000000000b', 'M22 program B', 'M22-R1', current_date, 'PHASE_B_EVAL');

select has_column('public', 'eqa_results', 'sample_code', 'eqa_results có sample_code');
select col_not_null('public', 'eqa_results', 'sample_code', 'sample_code NOT NULL');
select is((select column_default from information_schema.columns where table_schema = 'public' and table_name = 'eqa_results' and column_name = 'sample_code'), '''S1''::character varying', 'sample_code default S1');
select has_column('public', 'eqa_results', 'assigned_value', 'eqa_results có assigned_value');
select has_column('public', 'eqa_results', 'u_ref', 'eqa_results có u_ref');
select has_column('public', 'eqa_results', 'qualitative_expected', 'eqa_results có qualitative_expected');
select has_column('public', 'eqa_results', 'qualitative_reported', 'eqa_results có qualitative_reported');
select has_column('public', 'eqa_results', 'unit', 'eqa_results có unit');
select has_column('public', 'eqa_rounds', 'received_date', 'eqa_rounds có received_date');
select has_column('public', 'eqa_rounds', 'analyzed_date', 'eqa_rounds có analyzed_date');
select has_column('public', 'eqa_rounds', 'report_received_date', 'eqa_rounds có report_received_date');
select has_column('public', 'eqa_programs', 'plan_meta_json', 'eqa_programs có plan_meta_json');
select is((select column_default from information_schema.columns where table_schema = 'public' and table_name = 'eqa_programs' and column_name = 'plan_meta_json'), '''{}''::jsonb', 'plan_meta_json default {}');
select ok(exists (select 1 from pg_indexes where schemaname = 'public' and indexname = 'eqa_results_tenant_round_sample_test_peer_key'), 'unique 5-key index tồn tại');
select ok(exists (select 1 from pg_indexes where schemaname = 'public' and indexname = 'idx_eqa_results_chart'), 'index biểu đồ tồn tại');
select ok(exists (select 1 from pg_indexes where schemaname = 'public' and indexname = 'idx_eqa_results_mu_bias'), 'index kéo u_bias tồn tại');
select is((select count(*) from pg_constraint where conname in ('eqa_results_equipment_fkey', 'eqa_results_capa_ticket_fkey')), 2::bigint, 'FK equipment và CAPA cùng tenant tồn tại');
select is(has_table_privilege('vietqora_api', 'public.eqa_rounds', 'DELETE'), false, 'vietqora_api không có DELETE eqa_rounds');
select is(has_table_privilege('vietqora_api', 'public.eqa_results', 'DELETE'), false, 'vietqora_api không có DELETE eqa_results');

select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000b', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S1', 5.5, 5.5, .1)
$sql$, '23503', null, 'FK round chéo tenant bị chặn');
select lives_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, peer_tier)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S1', 5.5, 5.5, .1, 'ALL_METHODS')
$sql$, 'S1 hợp lệ trong round A');
select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, peer_tier)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S1', 5.5, 5.5, .1, 'ALL_METHODS')
$sql$, '23505', null, 'duplicate 5-key bị chặn');
select lives_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, peer_tier)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S2', 5.5, 5.5, .1, 'ALL_METHODS')
$sql$, 'S2 độc lập trong cùng round');
select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, note)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'P|1', 5.5, 5.5, .1, 'clean')
$sql$, '23514', null, 'sample_code Zero-PII bị chặn');
select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, note)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S3', 5.5, 5.5, .1, 'PID|1')
$sql$, '23514', null, 'note Zero-PII bị chặn');

select lives_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, assigned_value, unit, qualitative_reported)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S6', 5.5, 5.5, .1, -2.5, 'mmol/L', '1/80')
$sql$, 'unit/qualitative slash và assigned âm được chấp nhận');
select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, unit)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S7', 5.5, 5.5, .1, 'mmol|L')
$sql$, '23514', null, 'unit pipe vẫn bị chặn');
select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, unit)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S8', 5.5, 5.5, .1, E'mmol\nL')
$sql$, '23514', null, 'unit control char vẫn bị chặn');

select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, qualitative_expected)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S4', 5.5, 5.5, .1, 'PID|1')
$sql$, '23514', null, 'qualitative_expected Zero-PII bị chặn');
select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd, qualitative_reported)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S5', 5.5, 5.5, .1, 'P|1')
$sql$, '23514', null, 'qualitative_reported Zero-PII bị chặn');

select lives_ok($sql$
  update public.eqa_rounds set phase = 'LOCKED' where id = 'a2600000-0000-4000-8000-00000000000a'
$sql$, 'round có thể chuyển LOCKED trước khi test reopen');
select throws_ok($sql$
  update public.eqa_rounds set phase = 'VOID' where id = 'a2600000-0000-4000-8000-00000000000a'
$sql$, '42501', null, 'phase LOCKED/VOID được guard');

select throws_ok($sql$
  update public.eqa_rounds set phase = 'PHASE_B_EVAL', reopen_reason = 'Mo lai dot EQA de sua so lieu' where id = 'a2600000-0000-4000-8000-00000000000a'
$sql$, '42501', null, 'LOCKED không reopen thiếu cờ');
select throws_ok($sql$
  insert into public.eqa_results (tenant_id, round_id, test_id, equipment_id, sample_code, lab_value, peer_mean, peer_sd)
  values ('a2000000-0000-4000-8000-00000000000a', 'a2600000-0000-4000-8000-00000000000a', 'a2300000-0000-4000-8000-00000000000a', 'a2200000-0000-4000-8000-00000000000a', 'S9', 5.5, 5.5, .1)
$sql$, '42501', null, 'kết quả không insert khi round LOCKED');

select ok((select prosecdef from pg_proc where proname = 'eqa_rounds_guard_locked' and pronamespace = 'app'::regnamespace limit 1), 'round guard SECURITY DEFINER');
select ok((select proconfig @> array['search_path=pg_catalog, public, app'] from pg_proc where proname = 'eqa_rounds_guard_locked' and pronamespace = 'app'::regnamespace limit 1), 'round guard cố định search_path');

select * from finish();
rollback;
