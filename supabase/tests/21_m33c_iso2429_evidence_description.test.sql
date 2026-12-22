-- VIETQORA pgTAP — Kiểm định M33c (description Zero-PII & sub_item_codes trên iso2429_evidence_items).
begin;
select plan(6);

select has_column('public', 'iso2429_evidence_items', 'description', 'M33c: iso2429_evidence_items có cột description');
select has_column('public', 'iso2429_evidence_items', 'sub_item_codes', 'M33c: iso2429_evidence_items có cột sub_item_codes');

select lives_ok(
  $$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '11111111-0000-4000-8000-000000000001', true);
  select set_config('app.current_user_id', '11111111-0000-4000-8000-000000000011', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  select set_config('app.is_super', 'false', true);
  insert into public.iso2429_evidence_items (
    tenant_id, criterion_code, chapter_no, evidence_scope, valid_from_year,
    status, source_kind, live_link_json, file_name_snapshot, description, sub_item_codes, sha256, created_by
  ) values (
    '11111111-0000-4000-8000-000000000001', '1.8', 1, 'MULTI_YEAR', 2026,
    'ACTIVE', 'LIVE_LINK', '{"note":"So tay chat luong"}'::jsonb, 'STCL 2026',
    'Diễn giải áp dụng cho tiểu mục a và b của Sổ tay chất lượng.',
    array['1.8.a', '1.8.b']::text[],
    repeat('0', 64),
    '11111111-0000-4000-8000-000000000011'
  );
  reset role;
  $$,
  'M33c: Chèn hồ sơ minh chứng với description sạch và sub_item_codes hợp lệ thành công'
);

select throws_ok(
  $$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '11111111-0000-4000-8000-000000000001', true);
  select set_config('app.current_user_id', '11111111-0000-4000-8000-000000000011', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  select set_config('app.is_super', 'false', true);
  insert into public.iso2429_evidence_items (
    tenant_id, criterion_code, chapter_no, evidence_scope, valid_from_year,
    status, source_kind, live_link_json, file_name_snapshot, description, sha256, created_by
  ) values (
    '11111111-0000-4000-8000-000000000001', '1.8', 1, 'MULTI_YEAR', 2026,
    'ACTIVE', 'LIVE_LINK', '{"note":"test"}'::jsonb, 'PII HL7',
    'PID|1|BN001|Nguyen Van A',
    repeat('0', 64),
    '11111111-0000-4000-8000-000000000011'
  );
  $$,
  '23514',
  null,
  'M33c: Zero-PII CHECK chặn HL7 PID| trong description'
);

select throws_ok(
  $$
  set local role vietqora_api;
  select set_config('app.current_tenant_id', '11111111-0000-4000-8000-000000000001', true);
  select set_config('app.current_user_id', '11111111-0000-4000-8000-000000000011', true);
  select set_config('app.current_role', 'LAB_ADMIN', true);
  select set_config('app.is_super', 'false', true);
  insert into public.iso2429_evidence_items (
    tenant_id, criterion_code, chapter_no, evidence_scope, valid_from_year,
    status, source_kind, live_link_json, file_name_snapshot, description, sha256, created_by
  ) values (
    '11111111-0000-4000-8000-000000000001', '1.8', 1, 'MULTI_YEAR', 2026,
    'ACTIVE', 'LIVE_LINK', '{"note":"test"}'::jsonb, 'PII CCCD',
    'Lien he CCCD 079099123456 de xac minh',
    repeat('0', 64),
    '11111111-0000-4000-8000-000000000011'
  );
  $$,
  '23514',
  null,
  'M33c: Zero-PII CHECK chặn chuỗi >=10 chữ số (CCCD/SĐT) trong description'
);

select is(
  (select count(*)::int from information_schema.tables where table_schema = 'public' and table_type = 'BASE TABLE'),
  88,
  'M33c: Không thêm bảng mới, giữ nguyên 88 bảng public'
);

select * from finish();
rollback;
