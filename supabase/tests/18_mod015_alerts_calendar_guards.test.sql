-- VIETQORA M31 — pgTAP behavioral & metadata guards for MOD-015 + knowledge_items_global_guard.
begin;
select plan(24);

select is((select count(*)::int from pg_tables where schemaname = 'public'), 89, 'M34 creates ai_document_chunks (89 public tables)');
select ok((select relrowsecurity and relforcerowsecurity from pg_class where oid = 'public.alert_channel_settings'::regclass), 'alert_channel_settings ENABLE+FORCE RLS');
select ok((select relrowsecurity and relforcerowsecurity from pg_class where oid = 'public.quality_annual_plans'::regclass), 'quality_annual_plans ENABLE+FORCE RLS');
select ok(to_regclass('public.idx_alerts_open_dedup') is not null, 'open alert dedup index exists');
select is((select count(*)::int from information_schema.role_table_grants where table_name in ('alerts','shift_handovers','quality_annual_plans') and grantee = 'vietqora_api' and privilege_type = 'DELETE'), 0, 'DELETE revoked on alerts, shift_handovers, quality_annual_plans');
select is((select count(*)::int from information_schema.role_table_grants where table_name in ('alert_channel_settings','quality_annual_plans') and grantee in ('anon','authenticated')), 0, 'anon/authenticated blocked on M31 tables');

insert into public.tenants(id, code, name, status) values
  ('18000000-0000-4000-8000-000000000001', 'T18-A', 'M31 Lab A', 'ACTIVE'),
  ('18000000-0000-4000-8000-000000000002', 'T18-B', 'M31 Lab B', 'ACTIVE');
insert into auth.users(instance_id,id,aud,role,email,encrypted_password,email_confirmed_at,
  raw_app_meta_data,raw_user_meta_data,created_at,updated_at,confirmation_token,recovery_token,
  email_change_token_new,email_change)
values
  ('00000000-0000-0000-0000-000000000018','28000000-0000-4000-8000-000000000001',
   'authenticated','authenticated','m31a@vietqora.test','x',now(),'{}','{}',now(),now(),'','','',''),
  ('00000000-0000-0000-0000-000000000018','28000000-0000-4000-8000-000000000099',
   'authenticated','authenticated','m31sup@vietqora.test','x',now(),'{}','{}',now(),now(),'','','','');
insert into public.users(id,tenant_id,email,employee_code,full_name,role) values
  ('28000000-0000-4000-8000-000000000001','18000000-0000-4000-8000-000000000001','m31a@vietqora.test','M31A','M31 Admin','LAB_ADMIN'),
  ('28000000-0000-4000-8000-000000000099','18000000-0000-4000-8000-000000000001','m31sup@vietqora.test','M31SUP','M31 Super','SUPER_ADMIN');

-- 1) Non-dismissible alert guard + dedup unique index
insert into public.alerts(id, tenant_id, source_module, severity, is_non_dismissible, dedup_key)
values ('38000000-0000-4000-8000-000000000001','18000000-0000-4000-8000-000000000001','IQC','CRITICAL',true,'iqc:hl:1');
select throws_ok($sql$
  insert into public.alerts(tenant_id, source_module, severity, is_non_dismissible, dedup_key)
  values ('18000000-0000-4000-8000-000000000001','IQC','CRITICAL',true,'iqc:hl:1')
$sql$, '23505', null, 'Duplicate open dedup_key blocked');
select throws_ok($sql$
  update public.alerts set resolved_at = now() where id = '38000000-0000-4000-8000-000000000001'
$sql$, '42501', null, 'Non-dismissible alert cannot be manually resolved');
select lives_ok($sql$
  do $d$ begin
    perform set_config('app.system_resolve_alert', 'true', true);
    update public.alerts set resolved_at = now() where id = '38000000-0000-4000-8000-000000000001';
  end $d$;
$sql$, 'System auto-resolve closes non-dismissible alert');

-- 2) Quality annual plan immutability when LOCKED
insert into public.quality_annual_plans(id, tenant_id, plan_year, title, status, sha256)
values ('48000000-0000-4000-8000-000000000001','18000000-0000-4000-8000-000000000001',2026,'Ke hoach 2026','LOCKED',repeat('a',64));
select throws_ok($sql$
  update public.quality_annual_plans set title = 'Tamper' where id = '48000000-0000-4000-8000-000000000001'
$sql$, '42501', null, 'LOCKED annual plan blocks direct UPDATE');
select lives_ok($sql$
  do $d$ begin
    perform set_config('app.is_super', 'true', true);
    perform set_config('app.current_user_id', '28000000-0000-4000-8000-000000000099', true);
    update public.quality_annual_plans set status = 'DRAFT', reopen_reason = 'Bo sung hang muc kiem dinh moi'
     where id = '48000000-0000-4000-8000-000000000001';
  end $d$;
$sql$, 'LOCKED annual plan reopens with flag and reason');

-- 3) Zero-PII checks on calendar_events, shift_handovers, quality_annual_plans, alert_channel_settings
select throws_ok($sql$
  insert into public.calendar_events(tenant_id, title, event_type, start_at)
  values ('18000000-0000-4000-8000-000000000001', 'Goi 0912345678', 'AUDIT', now())
$sql$, '23514', null, 'calendar_events rejects VN phone PII');
select throws_ok($sql$
  insert into public.shift_handovers(tenant_id, department, shift_code, handover_date, from_user_id, notes)
  values ('18000000-0000-4000-8000-000000000001','HS','CA1',current_date,'28000000-0000-4000-8000-000000000001','PID|12345')
$sql$, '23514', null, 'shift_handovers rejects HL7 PID| PII');
select throws_ok($sql$
  insert into public.quality_annual_plans(tenant_id, plan_year, title)
  values ('18000000-0000-4000-8000-000000000001', 2027, 'CCCD 079095001234')
$sql$, '23514', null, 'quality_annual_plans rejects CCCD PII');
select throws_ok($sql$
  insert into public.alert_channel_settings(tenant_id, delegations_json)
  values ('18000000-0000-4000-8000-000000000001', '[{"note":"0912345678"}]'::jsonb)
$sql$, '23514', null, 'alert_channel_settings rejects phone PII in delegations_json');

-- 4) knowledge_items_global_guard fixes (M20 -> M31)
insert into public.knowledge_items(id, tenant_id, module_code, title, slug, status, created_by) values
  ('58000000-0000-4000-8000-000000000001', null, 'MOD-005', 'Global M31', 'global-m31', 'PUBLISHED', '28000000-0000-4000-8000-000000000001'),
  ('58000000-0000-4000-8000-000000000002', '18000000-0000-4000-8000-000000000001', 'MOD-005', 'Lab Draft', 'lab-draft-m31', 'DRAFT', '28000000-0000-4000-8000-000000000001'),
  ('58000000-0000-4000-8000-000000000003', '18000000-0000-4000-8000-000000000001', 'MOD-005', 'Lab Pub', 'lab-pub-m31', 'PUBLISHED', '28000000-0000-4000-8000-000000000001');
select throws_ok($sql$
  delete from public.knowledge_items where id = '58000000-0000-4000-8000-000000000001'
$sql$, '42501', null, 'GLOBAL knowledge item cannot be deleted');
select throws_ok($sql$
  delete from public.knowledge_items where id = '58000000-0000-4000-8000-000000000003'
$sql$, '42501', null, 'PUBLISHED Lab knowledge item cannot be deleted');
select lives_ok($sql$
  delete from public.knowledge_items where id = '58000000-0000-4000-8000-000000000002'
$sql$, 'DRAFT Lab knowledge item can be deleted cleanly');
select throws_ok($sql$
  do $d$ begin
    perform set_config('app.is_super', 'false', true);
    update public.knowledge_items set title = 'Non-super edit' where id = '58000000-0000-4000-8000-000000000001';
  end $d$;
$sql$, '42501', null, 'Non-super cannot update GLOBAL knowledge item');
select lives_ok($sql$
  do $d$ begin
    perform set_config('app.is_super', 'true', true);
    perform set_config('app.current_user_id', '28000000-0000-4000-8000-000000000099', true);
    update public.knowledge_items set title = 'Super edit ok' where id = '58000000-0000-4000-8000-000000000001';
  end $d$;
$sql$, 'SUPER_ADMIN can update GLOBAL knowledge item without NULL audit error');

-- 5) Cross-tenant RLS isolation under vietqora_api
insert into public.alert_channel_settings(tenant_id, email_enabled) values ('18000000-0000-4000-8000-000000000001', true);
create temp table _m31_rls_probe(k text primary key, c int not null);
do $$
declare v1 int; v2 int; v3 int; v4 int;
begin
  set local role vietqora_api;
  perform set_config('app.current_tenant_id', '18000000-0000-4000-8000-000000000002', true);
  perform set_config('app.is_super', 'true', true);
  perform set_config('app.current_user_id', '28000000-0000-4000-8000-000000000099', true);
  select count(*)::int into v1 from public.alert_channel_settings;
  select count(*)::int into v2 from public.quality_annual_plans;
  perform set_config('app.current_tenant_id', '18000000-0000-4000-8000-000000000001', true);
  select count(*)::int into v3 from public.alert_channel_settings;
  select count(*)::int into v4 from public.quality_annual_plans;
  reset role;
  insert into _m31_rls_probe values ('b_cfg', v1), ('b_plan', v2), ('a_cfg', v3), ('a_plan', v4);
end $$;
select is((select c from _m31_rls_probe where k = 'b_cfg'), 0, 'RLS isolates alert_channel_settings across tenants even with is_super');
select is((select c from _m31_rls_probe where k = 'b_plan'), 0, 'RLS isolates quality_annual_plans across tenants even with is_super');
select is((select c from _m31_rls_probe where k = 'a_cfg'), 1, 'RLS allows own tenant on alert_channel_settings');
select is((select c from _m31_rls_probe where k = 'a_plan'), 1, 'RLS allows own tenant on quality_annual_plans');

select * from finish();
rollback;
