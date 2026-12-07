-- M18: dữ liệu chờ duyệt chỉ dành cho cùng PXN và không chứa khung tin gốc.
begin;

select plan(13);

select ok(
  has_table_privilege('vietqora_api', 'public.iqc_staged_points', 'SELECT')
    and has_column_privilege('vietqora_api', 'public.iqc_staged_points', 'source_message_id', 'INSERT')
    and not has_column_privilege('vietqora_api', 'public.iqc_staged_points', 'approved_run_id', 'INSERT')
    and not has_table_privilege('vietqora_api', 'public.iqc_staged_points', 'DELETE'),
  'API có quyền đọc hàng chờ, quyền nhận bản tin do ingest quản lý'
);
select ok(
  has_column_privilege('vietqora_api', 'public.iqc_staged_points', 'approved_run_id', 'UPDATE')
    and not has_column_privilege('vietqora_api', 'public.iqc_staged_points', 'value', 'UPDATE'),
  'API chỉ cập nhật liên kết lượt đã duyệt'
);
select ok(
  not has_table_privilege('authenticated', 'public.iqc_staged_points', 'SELECT')
    and not has_table_privilege('anon', 'public.iqc_staged_points', 'SELECT')
    and not has_table_privilege('service_role', 'public.iqc_staged_points', 'INSERT'),
  'Hàng chờ không nhận dữ liệu trực tiếp qua Supabase REST'
);

create temp table stage_test_fixture as
select a.tenant_id, a.id as chain_id, a.equipment_id, b.id as other_tenant,
  '77000000-0000-4000-8000-000000000002'::uuid as message_id
from public.iqc_chains a
join public.tenants t on t.id = a.tenant_id and t.code = 'LAB-A'
cross join public.tenants b
where b.code = 'LAB-B'
order by a.id limit 1;
grant select on stage_test_fixture to vietqora_api;
insert into public.lis_device_messages (id, tenant_id, equipment_id, raw_payload)
select message_id, tenant_id, equipment_id, 'QC M18' from stage_test_fixture;

select lives_ok($$
  insert into public.iqc_staged_points (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value)
  select tenant_id, '77000000-0000-4000-8000-000000000001', chain_id, 'LIS_AUTO', message_id, now(), 100 from stage_test_fixture
$$, 'Ingest nội bộ ghi kết quả đã đối chiếu');

select throws_ok($$
  insert into public.iqc_staged_points (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value)
  select other_tenant, gen_random_uuid(), chain_id, 'ANALYZER_AUTO', message_id, now(), 10 from stage_test_fixture
$$, '23503', null, 'Khóa ghép chặn chuỗi thuộc PXN khác');

select throws_ok($$
  insert into public.iqc_staged_points (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value)
  select tenant_id, gen_random_uuid(), chain_id, 'MANUAL', message_id, now(), 10 from stage_test_fixture
$$, '23514', null, 'Hàng chờ chỉ nhận nguồn tự động');

select throws_ok($$
  insert into public.iqc_staged_points (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, qual_value)
  select tenant_id, gen_random_uuid(), chain_id, 'LIS_AUTO', message_id, now(), 'PID|TEST' from stage_test_fixture
$$, '23514', null, 'Không lưu khung giao thức trong giá trị QC');

select throws_ok($$
  insert into public.iqc_staged_points (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value)
  select tenant_id, gen_random_uuid(), chain_id, 'LIS_AUTO', message_id, now(), 'NaN'::double precision from stage_test_fixture
$$, '23514', null, 'Chặn giá trị số không hữu hạn');

do $$
declare
  visible_other integer;
  visible_viewer integer;
  updated_viewer integer;
  accepted_ingest integer;
  blocked_ingest boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_tenant_id', (select other_tenant::text from stage_test_fixture), true);
  perform set_config('app.is_viewer', 'false', true);
  select count(*) into visible_other from public.iqc_staged_points;
  perform set_config('app.current_tenant_id', (select tenant_id::text from stage_test_fixture), true);
  insert into public.iqc_staged_points (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value)
  select tenant_id, gen_random_uuid(), chain_id, 'ANALYZER_AUTO', message_id, now(), 101 from stage_test_fixture;
  get diagnostics accepted_ingest = row_count;
  begin
    insert into public.iqc_staged_points (tenant_id, batch_id, chain_id, source, source_message_id, measured_at, value)
    select tenant_id, gen_random_uuid(), chain_id, 'LIS_AUTO', gen_random_uuid(), now(), 102 from stage_test_fixture;
  exception when insufficient_privilege then
    blocked_ingest := true;
  end;
  perform set_config('app.is_viewer', 'true', true);
  select count(*) into visible_viewer from public.iqc_staged_points;
  update public.iqc_staged_points set approved_run_id = gen_random_uuid();
  get diagnostics updated_viewer = row_count;
  execute 'reset role';
  perform set_config('iqc_test.visible_other', visible_other::text, true);
  perform set_config('iqc_test.visible_viewer', visible_viewer::text, true);
  perform set_config('iqc_test.updated_viewer', updated_viewer::text, true);
  perform set_config('iqc_test.accepted_ingest', accepted_ingest::text, true);
  perform set_config('iqc_test.blocked_ingest', blocked_ingest::text, true);
end $$;
select is(current_setting('iqc_test.visible_other'), '0', 'PXN khác không đọc được hàng chờ');
select is(current_setting('iqc_test.visible_viewer'), '2', 'RLS chỉ đọc đúng phạm vi tenant');
select is(current_setting('iqc_test.updated_viewer'), '0', 'VIEWER không thay đổi được hàng chờ');
select is(current_setting('iqc_test.accepted_ingest'), '1', 'TenantTx cho phép ingest có bản tin PARSED cùng máy');
select is(current_setting('iqc_test.blocked_ingest'), 'true', 'TenantTx chặn ingest không có bản tin nguồn');

select * from finish();
rollback;
