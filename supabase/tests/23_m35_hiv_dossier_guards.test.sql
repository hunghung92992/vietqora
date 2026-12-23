-- VIETQORA pgTAP — M35 HIV Confirmation Strategy III Dossier Cabinet guards.
begin;
select plan(18);

select is((select count(*)::int from pg_tables where schemaname = 'public'), 95,
  'M35: schema public tăng từ 89 lên 95 bảng');
select is((select count(*)::int from pg_class c join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public' and c.relkind = 'r' and not c.relispartition and c.relrowsecurity and c.relforcerowsecurity), 95,
  'M35: 95/95 bảng public đều ENABLE + FORCE RLS');
select is((select count(*)::int from information_schema.role_table_grants
  where table_schema = 'public' and table_name in (
    'hiv_cabinets','hiv_evaluations','hiv_evidence_items','hiv_strategy_panels','hiv_storage_boxes','hiv_specimen_logs')
    and grantee in ('anon','authenticated')), 0,
  'M35: anon/authenticated có 0 quyền trên 6 bảng HIV');
select is((select count(*)::int from information_schema.role_table_grants
  where table_schema = 'public' and table_name in (
    'hiv_cabinets','hiv_evaluations','hiv_evidence_items','hiv_strategy_panels','hiv_storage_boxes','hiv_specimen_logs')
    and grantee = 'vietqora_api' and privilege_type = 'DELETE'), 0,
  'M35: vietqora_api bị REVOKE DELETE trên cả 6 bảng HIV');
select is((select count(*)::int from pg_proc p join pg_namespace n on n.oid = p.pronamespace
  where n.nspname = 'app' and p.proname like 'm35_%' and p.prosecdef
    and p.proconfig @> array['search_path=pg_catalog, public, app']), 2,
  'M35: 2 hàm SECURITY DEFINER có search_path cố định');

-- Seed isolated tenants for behavioral checks
insert into public.tenants(id, code, name, status) values
  ('35000000-0000-4000-8000-000000000001', 'M35-A', 'HIV Lab A', 'ACTIVE'),
  ('35000000-0000-4000-8000-000000000002', 'M35-B', 'HIV Lab B', 'ACTIVE');

-- 6) LAB_ADMIN creates cabinet, strategy panel, storage box, evidence, and log
select lives_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '35000000-0000-4000-8000-000000000001', true);
  select set_config('app.is_viewer', 'false', true);
  insert into public.hiv_cabinets(id, tenant_id, fiscal_year, status)
  values ('35000000-0000-4000-8000-000000000101', '35000000-0000-4000-8000-000000000001', 2026, 'OPEN');
  insert into public.hiv_evaluations(tenant_id, cabinet_id, drawer_no, item_code, status, comment)
  values ('35000000-0000-4000-8000-000000000001', '35000000-0000-4000-8000-000000000101', 1, 'HIV-1.1', 'D', 'Du giay chung nhan ND 75/2016');
  insert into public.hiv_strategy_panels(tenant_id, panel_code, effective_from, sp1_name, sp1_principle, sp2_name, sp2_principle, sp3_name, sp3_principle)
  values ('35000000-0000-4000-8000-000000000001', 'STRAT3-2026', '2026-01-01', 'Determine HIV-1/2', 'Sac ky mien dich', 'SD Bioline HIV-1/2 3.0', 'Sac ky tai to hop', 'ABON HIV 1/2/O', 'Sac ky khac nguyen ly');
  insert into public.hiv_storage_boxes(tenant_id, freezer_code, rack_code, box_code, slots_json)
  values ('35000000-0000-4000-8000-000000000001', 'XN-TL-01', 'HIV-2026', 'BOX-01', '[{"pos":1,"sample_code":"HIV26-001","conclusion":"DT"}]'::jsonb);
  insert into public.hiv_specimen_logs(tenant_id, log_type, anonymous_code, reagent_or_unit, result_summary)
  values ('35000000-0000-4000-8000-000000000001', 'IQC_CT', 'IQC-2026-01', 'Determine HIV-1/2', 'Chung Am: C(+)/T(-); Chung Duong: C(+)/T(+)');
  reset role;
$$, 'M35: LAB_ADMIN ghi đầy đủ dữ liệu 6 bảng HIV hợp lệ');

-- 7..10) Zero-PII checks across evidence, storage_boxes, specimen_logs, strategy_panels
select throws_ok($$
  insert into public.hiv_evidence_items(tenant_id, drawer_no, item_code, evidence_scope, valid_from_year, source_kind, file_name_snapshot, description, sha256)
  values ('35000000-0000-4000-8000-000000000001', 2, 'HIV-2.1', 'MULTI_YEAR', 2026, 'LIVE_LINK', 'Tu van', 'PID|1|BN001|Nguyen Van A', repeat('a', 64));
$$, '23514', null, 'M35: Zero-PII chặn HL7 PID| trong hiv_evidence_items.description');

select throws_ok($$
  insert into public.hiv_storage_boxes(tenant_id, freezer_code, box_code, slots_json)
  values ('35000000-0000-4000-8000-000000000001', 'XN-TL-01', 'BOX-PII', '[{"pos":1,"sample_code":"079099123456","conclusion":"DT"}]'::jsonb);
$$, '23514', null, 'M35: Zero-PII chặn CCCD/SĐT 10+ số trong hiv_storage_boxes.slots_json');

select throws_ok($$
  insert into public.hiv_specimen_logs(tenant_id, log_type, anonymous_code, note)
  values ('35000000-0000-4000-8000-000000000001', 'REJECT', 'MAU-01', 'SDT benh nhan 0912345678');
$$, '23514', null, 'M35: Zero-PII chặn SĐT trong hiv_specimen_logs.note');

select throws_ok($$
  insert into public.hiv_specimen_logs(tenant_id, log_type, anonymous_code)
  values ('35000000-0000-4000-8000-000000000001', 'DISCARD', '079099123456');
$$, '23514', null, 'M35: Zero-PII chặn chuỗi >=10 số trong anonymous_code');

-- 11..12) VIEWER read allowed, VIEWER write blocked
select lives_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '35000000-0000-4000-8000-000000000001', true);
  select set_config('app.is_viewer', 'true', true);
  do $d$
  declare c int;
  begin
    select count(*) into c from public.hiv_strategy_panels;
    if c <> 1 then raise exception 'VIEWER expected 1 strategy panel, got %', c; end if;
  end $d$;
  reset role;
$$, 'M35: VIEWER (Đoàn thẩm định) đọc được Phác đồ Chiến lược III cùng Lab');

select throws_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '35000000-0000-4000-8000-000000000001', true);
  select set_config('app.is_viewer', 'true', true);
  insert into public.hiv_specimen_logs(tenant_id, log_type, anonymous_code)
  values ('35000000-0000-4000-8000-000000000001', 'REJECT', 'VWR-NO');
$$, '42501', null, 'M35: RLS chặn VIEWER ghi vào hiv_specimen_logs');

-- 13) Cross-tenant isolation
select lives_ok($$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '35000000-0000-4000-8000-000000000002', true);
  select set_config('app.is_viewer', 'false', true);
  do $d$
  declare c int;
  begin
    select (select count(*) from public.hiv_cabinets) + (select count(*) from public.hiv_storage_boxes) into c;
    if c <> 0 then raise exception 'Cross-tenant leak: % rows', c; end if;
  end $d$;
  reset role;
$$, 'M35: Tenant B thấy 0 dòng của Tenant A qua RLS');

-- 14..18) LOCKED cabinet immutability & REOPEN_LOCKED_PERIOD guard
update public.hiv_cabinets
   set status = 'LOCKED', integrity_hash = repeat('c', 64), locked_at = now()
 where id = '35000000-0000-4000-8000-000000000101';

select throws_ok($$
  update public.hiv_cabinets set passed_items = 99 where id = '35000000-0000-4000-8000-000000000101';
$$, '42501', null, 'M35: Trigger chặn sửa trực tiếp hiv_cabinets đang LOCKED');

select throws_ok($$
  update public.hiv_evaluations set status = 'K'
   where cabinet_id = '35000000-0000-4000-8000-000000000101' and item_code = 'HIV-1.1';
$$, '42501', null, 'M35: Trigger chặn sửa hiv_evaluations khi tủ cha LOCKED');

select throws_ok($$
  update public.hiv_cabinets set status = 'OPEN' where id = '35000000-0000-4000-8000-000000000101';
$$, '42501', null, 'M35: Chặn mở lại tủ HIV LOCKED nếu thiếu cờ REOPEN_LOCKED_PERIOD');

select lives_ok($$
  do $d$ begin
    perform set_config('app.permission_flags', 'REOPEN_LOCKED_PERIOD', true);
    update public.hiv_cabinets set status = 'OPEN' where id = '35000000-0000-4000-8000-000000000101';
  end $d$;
$$, 'M35: Mở lại tủ HIV thành công khi có cờ REOPEN_LOCKED_PERIOD');

select is((select status from public.hiv_cabinets where id = '35000000-0000-4000-8000-000000000101'), 'OPEN',
  'M35: Trạng thái tủ HIV quay về OPEN sau reopen hợp lệ');

select * from finish();
rollback;
