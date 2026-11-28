-- =============================================================================
-- VIETQORA — pgTAP: phủ RLS cho đúng 45 bảng (Pha 7.3)
-- Chạy bằng: npx supabase test db
-- =============================================================================

begin;

select plan(6);

-- 1) Đúng 45 bảng nghiệp vụ trong schema public.
select is(
  (select count(*)::integer from pg_tables where schemaname = 'public'),
  45,
  'public co dung 45 bang nghiep vu'
);

-- 2) Danh sách bảng khớp đúng danh mục chuẩn (đã sắp xếp).
select is(
  (select array_agg(tablename::text order by tablename::text)
     from pg_tables where schemaname = 'public'),
  array[
    'audit_events',
    'cal_events',
    'capa_actions',
    'capa_incidents',
    'edge_sync_states',
    'eqa_programs',
    'eqa_results',
    'eqa_rounds',
    'iam_member_permissions',
    'iam_super_lab_sessions',
    'iam_user_menu_settings',
    'iam_users',
    'inv_equipment_maintenance_logs',
    'inv_equipment_registry',
    'inv_reagents_consumables',
    'inv_stock_lots',
    'inv_stock_transactions',
    'iqc_analytes',
    'iqc_chains',
    'iqc_control_limits',
    'iqc_instruments',
    'iqc_labs',
    'iqc_measurements',
    'iqc_methods',
    'iqc_qc_lots',
    'iqc_qc_materials',
    'iqc_runs',
    'iqc_schedules',
    'iqc_sigma_snapshots',
    'iqc_violations',
    'iqc_westgard_configs',
    'kb_articles',
    'kb_categories',
    'lis_device_messages',
    'lis_device_test_maps',
    'mv_calculation_runs',
    'mv_dossiers',
    'mv_levels',
    'mv_measurements',
    'mv_studies',
    'qms_2429_assessments',
    'rpt_saved_reports',
    'saas_tenants',
    'sys_auth_sessions_log',
    'system_alerts'
  ]::text[],
  'danh sach 45 bang khop danh muc chuan'
);

-- 3) Mọi bảng bật RLS.
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relkind = 'r'
      and not c.relispartition
      and not c.relrowsecurity),
  0,
  'moi bang deu bat ROW LEVEL SECURITY'
);

-- 4) Mọi bảng FORCE RLS (kể cả chủ bảng cũng không bypass).
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relkind = 'r'
      and not c.relispartition
      and not c.relforcerowsecurity),
  0,
  'moi bang deu FORCE ROW LEVEL SECURITY'
);

-- 5) Mọi bảng có ít nhất một policy.
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relkind = 'r'
      and not c.relispartition
      and not exists (
        select 1 from pg_policies p
        where p.schemaname = 'public' and p.tablename = c.relname
      )),
  0,
  'moi bang co it nhat mot policy'
);

-- 6) Mọi bảng có policy SELECT (không có bảng chỉ ghi mà không đọc được).
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relkind = 'r'
      and not c.relispartition
      and not exists (
        select 1 from pg_policies p
        where p.schemaname = 'public'
          and p.tablename = c.relname
          and p.cmd = 'SELECT'
      )),
  0,
  'moi bang co policy SELECT'
);

select * from finish();

rollback;
