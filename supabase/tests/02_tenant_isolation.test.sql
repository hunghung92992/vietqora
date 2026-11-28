-- =============================================================================
-- VIETQORA — pgTAP: cô lập dữ liệu giữa 2 Lab (Tenant A & Tenant B) — Pha 7.3
-- Chạy bằng: npx supabase test db
-- =============================================================================
-- Cách kiểm chứng: dữ liệu mồi được nạp bằng role `postgres` (superuser, bypass
-- RLS), sau đó chuyển sang role `vietqora_api` (NOBYPASSRLS) và đặt GUC tenant
-- y như TenantTx của crates/api để chụp lại số dòng mà từng Lab nhìn thấy.
-- =============================================================================

begin;

select plan(20);

-- ---------------------------------------------------------------------------
-- Dữ liệu mồi: 2 Lab, mỗi Lab 1 bản ghi ở 7 bảng nghiệp vụ + KB nội bộ,
-- cộng nội dung KB dùng chung (tenant_id IS NULL).
-- ---------------------------------------------------------------------------
insert into public.saas_tenants (id, lab_code, lab_name, status) values
  ('aaaaaaaa-0000-4000-8000-000000000001', 'TENANT-A', 'Phong xet nghiem A', 'LAB-04'),
  ('bbbbbbbb-0000-4000-8000-000000000002', 'TENANT-B', 'Phong xet nghiem B', 'LAB-04');

insert into public.iqc_labs (id, tenant_id, name) values
  ('aaaaaaaa-0000-4000-8000-0000000000a1',
   'aaaaaaaa-0000-4000-8000-000000000001', 'Khu IQC A'),
  ('bbbbbbbb-0000-4000-8000-0000000000b1',
   'bbbbbbbb-0000-4000-8000-000000000002', 'Khu IQC B');

insert into public.iqc_analytes (id, tenant_id, lab_id, code, name) values
  ('a1000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-0000000000a1', 'GLU-A', 'Glucose A'),
  ('b1000000-0000-4000-8000-000000000001',
   'bbbbbbbb-0000-4000-8000-000000000002',
   'bbbbbbbb-0000-4000-8000-0000000000b1', 'GLU-B', 'Glucose B');

insert into public.iqc_runs (id, tenant_id, lab_id, run_date, run_index) values
  ('a2000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-0000000000a1', current_date, 1),
  ('b2000000-0000-4000-8000-000000000001',
   'bbbbbbbb-0000-4000-8000-000000000002',
   'bbbbbbbb-0000-4000-8000-0000000000b1', current_date, 1);

insert into public.mv_dossiers (id, tenant_id, lab_id, title) values
  ('a3000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-0000000000a1', 'Ho so MV A'),
  ('b3000000-0000-4000-8000-000000000001',
   'bbbbbbbb-0000-4000-8000-000000000002',
   'bbbbbbbb-0000-4000-8000-0000000000b1', 'Ho so MV B');

insert into public.eqa_programs
  (id, tenant_id, lab_id, provider_name, program_code, program_name, cycle_year)
values
  ('a4000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-0000000000a1', 'ProvA', 'EQAP-A', 'Chuong trinh A', 2026),
  ('b4000000-0000-4000-8000-000000000001',
   'bbbbbbbb-0000-4000-8000-000000000002',
   'bbbbbbbb-0000-4000-8000-0000000000b1', 'ProvB', 'EQAP-B', 'Chuong trinh B', 2026);

insert into public.capa_incidents
  (id, tenant_id, lab_id, incident_code, source_type, summary)
values
  ('a5000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-0000000000a1', 'CAPA-A', 'MANUAL', 'Su co A'),
  ('b5000000-0000-4000-8000-000000000001',
   'bbbbbbbb-0000-4000-8000-000000000002',
   'bbbbbbbb-0000-4000-8000-0000000000b1', 'CAPA-B', 'MANUAL', 'Su co B');

insert into public.inv_equipment_registry
  (id, tenant_id, equipment_code, equipment_name)
values
  ('a6000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001', 'EQ-A', 'Thiet bi A'),
  ('b6000000-0000-4000-8000-000000000001',
   'bbbbbbbb-0000-4000-8000-000000000002', 'EQ-B', 'Thiet bi B');

insert into public.cal_events (id, tenant_id, title, start_at) values
  ('a7000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001', 'Lich A', now()),
  ('b7000000-0000-4000-8000-000000000001',
   'bbbbbbbb-0000-4000-8000-000000000002', 'Lich B', now());

insert into public.kb_categories (id, tenant_id, code, name) values
  ('c0000000-0000-4000-8000-000000000000', null, 'phuong-phap', 'Phuong phap chung'),
  ('c1000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001', 'phuong-phap-a', 'Phuong phap A'),
  ('c2000000-0000-4000-8000-000000000002',
   'bbbbbbbb-0000-4000-8000-000000000002', 'phuong-phap-b', 'Phuong phap B');

insert into public.kb_articles
  (id, tenant_id, category_id, kind, slug, title, body_md, license_code)
values
  ('d0000000-0000-4000-8000-000000000000', null,
   'c0000000-0000-4000-8000-000000000000', 'ARTICLE',
   'bai-chung', 'Bai viet chung', '# Noi dung chung', 'CC-BY-4.0'),
  ('d1000000-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000001',
   'c1000000-0000-4000-8000-000000000001', 'NEWS',
   'tin-lab-a', 'Tin noi bo A', '# Tin A', null),
  ('d2000000-0000-4000-8000-000000000002',
   'bbbbbbbb-0000-4000-8000-000000000002',
   'c2000000-0000-4000-8000-000000000002', 'ARTICLE',
   'bai-lab-b', 'Bai noi bo B', '# Bai B', 'CC0-1.0');

-- ---------------------------------------------------------------------------
-- Chụp dữ liệu nhìn thấy bởi Tenant A (role vietqora_api + GUC tenant A).
-- ---------------------------------------------------------------------------
set local role vietqora_api;
select set_config('app.current_user_id', '', true);
select set_config('app.current_tenant_id', 'aaaaaaaa-0000-4000-8000-000000000001', true);
select set_config('app.is_super', 'false', true);

create temp table snap_a on commit drop as
  select 'iqc_analytes'::text as tbl, count(*)::integer as n from public.iqc_analytes
  union all select 'iqc_runs', count(*)::integer from public.iqc_runs
  union all select 'mv_dossiers', count(*)::integer from public.mv_dossiers
  union all select 'eqa_programs', count(*)::integer from public.eqa_programs
  union all select 'capa_incidents', count(*)::integer from public.capa_incidents
  union all select 'inv_equipment_registry', count(*)::integer from public.inv_equipment_registry
  union all select 'cal_events', count(*)::integer from public.cal_events
  union all select 'kb_categories', count(*)::integer from public.kb_categories
  union all select 'kb_articles', count(*)::integer from public.kb_articles;

reset role;

-- ---------------------------------------------------------------------------
-- Chụp dữ liệu nhìn thấy bởi Tenant B.
-- ---------------------------------------------------------------------------
set local role vietqora_api;
select set_config('app.current_tenant_id', 'bbbbbbbb-0000-4000-8000-000000000002', true);

create temp table snap_b on commit drop as
  select 'iqc_analytes'::text as tbl, count(*)::integer as n from public.iqc_analytes
  union all select 'iqc_runs', count(*)::integer from public.iqc_runs
  union all select 'mv_dossiers', count(*)::integer from public.mv_dossiers
  union all select 'eqa_programs', count(*)::integer from public.eqa_programs
  union all select 'capa_incidents', count(*)::integer from public.capa_incidents
  union all select 'inv_equipment_registry', count(*)::integer from public.inv_equipment_registry
  union all select 'cal_events', count(*)::integer from public.cal_events
  union all select 'kb_categories', count(*)::integer from public.kb_categories
  union all select 'kb_articles', count(*)::integer from public.kb_articles;

reset role;

-- ---------------------------------------------------------------------------
-- Tenant A chỉ thấy dữ liệu của mình (1 dòng/bảng; KB chung + nội bộ = 2).
-- ---------------------------------------------------------------------------
select is((select n from snap_a where tbl = 'iqc_analytes'), 1,
  'Tenant A chi thay 1 iqc_analytes cua minh');
select is((select n from snap_a where tbl = 'iqc_runs'), 1,
  'Tenant A chi thay 1 iqc_runs cua minh');
select is((select n from snap_a where tbl = 'mv_dossiers'), 1,
  'Tenant A chi thay 1 mv_dossiers cua minh');
select is((select n from snap_a where tbl = 'eqa_programs'), 1,
  'Tenant A chi thay 1 eqa_programs cua minh');
select is((select n from snap_a where tbl = 'capa_incidents'), 1,
  'Tenant A chi thay 1 capa_incidents cua minh');
select is((select n from snap_a where tbl = 'inv_equipment_registry'), 1,
  'Tenant A chi thay 1 thiet bi cua minh');
select is((select n from snap_a where tbl = 'cal_events'), 1,
  'Tenant A chi thay 1 cal_events cua minh');
select is((select n from snap_a where tbl = 'kb_categories'), 2,
  'Tenant A thay danh muc chung + danh muc cua minh');
select is((select n from snap_a where tbl = 'kb_articles'), 2,
  'Tenant A thay bai chung + bai noi bo cua minh');

-- ---------------------------------------------------------------------------
-- Tenant B tương tự — không thấy dữ liệu của Tenant A.
-- ---------------------------------------------------------------------------
select is((select n from snap_b where tbl = 'iqc_analytes'), 1,
  'Tenant B chi thay 1 iqc_analytes cua minh');
select is((select n from snap_b where tbl = 'iqc_runs'), 1,
  'Tenant B chi thay 1 iqc_runs cua minh');
select is((select n from snap_b where tbl = 'mv_dossiers'), 1,
  'Tenant B chi thay 1 mv_dossiers cua minh');
select is((select n from snap_b where tbl = 'eqa_programs'), 1,
  'Tenant B chi thay 1 eqa_programs cua minh');
select is((select n from snap_b where tbl = 'capa_incidents'), 1,
  'Tenant B chi thay 1 capa_incidents cua minh');
select is((select n from snap_b where tbl = 'inv_equipment_registry'), 1,
  'Tenant B chi thay 1 thiet bi cua minh');
select is((select n from snap_b where tbl = 'cal_events'), 1,
  'Tenant B chi thay 1 cal_events cua minh');
select is((select n from snap_b where tbl = 'kb_categories'), 2,
  'Tenant B thay danh muc chung + danh muc cua minh');
select is((select n from snap_b where tbl = 'kb_articles'), 2,
  'Tenant B thay bai chung + bai noi bo cua minh');

-- ---------------------------------------------------------------------------
-- Ghi chéo tenant phải bị RLS WITH CHECK chặn (SQLSTATE 42501).
-- Chạy trong DO block để bắt lỗi ngay tại tầng DB, ghi kết quả ra bảng tạm.
-- ---------------------------------------------------------------------------
create temp table write_guard (name text, blocked boolean) on commit drop;

do $guard$
declare
  v_blocked boolean := false;
begin
  execute 'set local role vietqora_api';
  perform set_config('app.current_user_id', '', true);
  perform set_config('app.current_tenant_id',
    'aaaaaaaa-0000-4000-8000-000000000001', true);
  perform set_config('app.is_super', 'false', true);

  begin
    -- Tenant A cố ghi một sự cố CAPA vào Tenant B.
    insert into public.capa_incidents
      (tenant_id, lab_id, incident_code, source_type, summary)
    values
      ('bbbbbbbb-0000-4000-8000-000000000002',
       'bbbbbbbb-0000-4000-8000-0000000000b1',
       'CAPA-CROSS-TENANT', 'MANUAL', 'Ghi cheo tenant');
  exception
    when insufficient_privilege then
      v_blocked := true;
  end;

  execute 'reset role';
  insert into write_guard values ('cross_tenant_insert', v_blocked);
end;
$guard$;

select is((select blocked from write_guard where name = 'cross_tenant_insert'),
  true,
  'RLS chan Tenant A ghi du lieu vao Tenant B');

-- ---------------------------------------------------------------------------
-- Bài viết của Lab A không được trỏ tới danh mục của Lab B (trigger guard).
-- ---------------------------------------------------------------------------
select throws_ok(
  $sql$
    insert into public.kb_articles
      (tenant_id, category_id, kind, slug, title, body_md, license_code)
    values
      ('aaaaaaaa-0000-4000-8000-000000000001',
       'c2000000-0000-4000-8000-000000000002',
       'ARTICLE', 'bai-cheo-danh-muc', 'Bai cheo', '# X', 'CC0-1.0')
  $sql$,
  '42501',
  null,
  'Chan bai viet cua Lab A tro toi danh muc cua Lab B'
);

select * from finish();

rollback;
