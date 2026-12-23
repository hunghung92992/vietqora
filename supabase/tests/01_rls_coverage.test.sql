-- =============================================================================
-- VIETQORA v3.0-RS — pgTAP 01: Phủ RLS, Rules bất biến & Khóa quyền
-- Chạy bằng: npx -y supabase test db
-- =============================================================================

begin;

select plan(10);

-- 1) Đúng 95 bảng nghiệp vụ trong schema public (M00-M35).
select is(
  (select count(*)::integer from pg_tables where schemaname = 'public'),
  96,
  'Schema public bao gom 96 bang (M00-M36)'
);

-- 2) Danh sách 89 bảng khớp chính xác danh mục chuẩn v3.0-RS + M15-M34.
select is(
  (select array_agg(tablename::text order by tablename::text)
     from pg_tables where schemaname = 'public'),
  array[
    'ai_conversations',
    'ai_document_chunks',
    'ai_im_bot_tokens',
    'ai_messages',
    'ai_usage_daily',
    'alert_channel_settings',
    'alerts',
    'audit_logs',
    'auth_mfa_challenges',
    'auth_revoked_tokens',
    'auth_session_security',
    'auth_sessions_log',
    'auth_totp_replay',
    'calendar_events',
    'capa_actions',
    'capa_tickets',
    'critical_value_logs',
    'custom_quality_indicators',
    'data_transmission_audit_logs',
    'document_acknowledgements',
    'edge_sync_states',
    'env_monitoring_logs',
    'eqa_programs',
    'eqa_results',
    'eqa_rounds',
    'equipment',
    'equipment_maintenance_logs',
    'evidence_files',
    'external_referral_labs',
    'hiv_cabinets',
    'hiv_evaluations',
    'hiv_evidence_items',
    'hiv_specimen_logs',
    'hiv_storage_boxes',
    'hiv_strategy_panels',
    'improvement_projects',
    'inv_stock_transactions',
    'inventory_item_regulatory_docs',
    'inventory_items',
    'inventory_lots',
    'inventory_procurement_prices',
    'inventory_procurement_records',
    'inventory_suppliers',
    'inventory_workflow_records',
    'iqc_aliquot_batches',
    'iqc_aliquot_comparisons',
    'iqc_aliquot_tubes',
    'iqc_chains',
    'iqc_control_limits',
    'iqc_hard_lock_events',
    'iqc_hard_lock_policies',
    'iqc_month_locks',
    'iqc_qualitative_readings',
    'iqc_qualitative_records',
    'iqc_runs',
    'iqc_schedules',
    'iqc_sigma_snapshots',
    'iqc_staged_points',
    'iqc_violations',
    'iqc_westgard_configs',
    'iso2429_cabinets',
    'iso2429_evaluations',
    'iso2429_evidence_items',
    'knowledge_items',
    'knowledge_practice_logs',
    'lis_channel_mappings',
    'lis_device_messages',
    'lis_device_test_maps',
    'lis_driver_profiles',
    'lis_edge_agents',
    'lis_edge_archive_entries',
    'lis_edge_channels',
    'lis_edge_commands',
    'lis_ingest_batches',
    'lis_quarantine_items',
    'personnel_dossier_records',
    'personnel_profiles',
    'qc_lots',
    'quality_annual_plans',
    'risk_register_items',
    'safety_equipment_checks',
    'sample_rejection_logs',
    'satisfaction_responses',
    'satisfaction_surveys',
    'saved_reports',
    'shift_handovers',
    'sop_documents',
    'super_lab_sessions',
    'tenant_ai_settings',
    'tenants',
    'test_catalogs',
    'user_menu_settings',
    'users',
    'validation_dossiers',
    'validation_protocol_guides',
    'validation_studies'
  ]::text[],
  'Danh sach bang public khop danh phap v3.0-RS, M15-M19 va M21/M34'
);

-- 3) 96/96 bảng bật ROW LEVEL SECURITY.
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relkind = 'r'
      and not c.relispartition
      and not c.relrowsecurity),
  0,
  'Moi bang deu bat ENABLE ROW LEVEL Security'
);

-- 4) 96/96 bảng bật FORCE ROW LEVEL SECURITY.
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relkind = 'r'
      and not c.relispartition
      and not c.relforcerowsecurity),
  0,
  'Moi bang deu bat FORCE ROW LEVEL Security'
);

-- 5) 89/89 bảng co policy SELECT dành cho role vietqora_api.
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
          and 'vietqora_api' = any(p.roles)
      )),
  0,
  'Moi bang co policy SELECT cho role vietqora_api'
);

-- 6) Role anon có 0 quyền trên toàn bộ 89 bảng public.
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relkind = 'r'
      and not c.relispartition
      and (
        has_table_privilege('anon', c.oid, 'SELECT')
        or has_table_privilege('anon', c.oid, 'INSERT')
        or has_table_privilege('anon', c.oid, 'UPDATE')
        or has_table_privilege('anon', c.oid, 'DELETE')
      )),
  0,
  'Role anon co 0 quyen truy cap truc tiep bang public'
);

-- 7) Role authenticated có 0 quyền trên toàn bộ 89 bảng public.
select is(
  (select count(*)::integer
     from pg_class c
     join pg_namespace n on n.oid = c.relnamespace
    where n.nspname = 'public'
      and c.relkind = 'r'
      and not c.relispartition
      and (
        has_table_privilege('authenticated', c.oid, 'SELECT')
        or has_table_privilege('authenticated', c.oid, 'INSERT')
        or has_table_privilege('authenticated', c.oid, 'UPDATE')
        or has_table_privilege('authenticated', c.oid, 'DELETE')
      )),
  0,
  'Role authenticated co 0 quyen truy cap truc tiep bang public'
);

-- 8) Role vietqora_api là NOBYPASSRLS và NOSUPERUSER.
select is(
  (select count(*)::integer from pg_roles
    where rolname = 'vietqora_api'
      and not rolbypassrls
      and not rolsuper
      and not rolcanlogin),
  1,
  'Role vietqora_api la NOLOGIN, NOSUPERUSER va NOBYPASSRLS'
);

-- 9) Đủ 4 CREATE RULE bất biến trên audit_logs và inv_stock_transactions.
select is(
  (select count(*)::integer from pg_rules
    where schemaname = 'public'
      and (
        (tablename = 'audit_logs' and rulename in ('audit_logs_no_update', 'audit_logs_no_delete'))
        or (tablename = 'inv_stock_transactions' and rulename in ('inv_tx_no_update', 'inv_tx_no_delete'))
      )),
  4,
  'Ton tai du 4 CREATE RULE bat bien tren audit_logs va inv_stock_transactions'
);

-- 10) vietqora_api bị thu hồi UPDATE/DELETE trên audit_logs và inv_stock_transactions.
select is(
  (select count(*)::integer from pg_class c
    join pg_namespace n on n.oid = c.relnamespace
   where n.nspname = 'public'
     and c.relname in ('audit_logs', 'inv_stock_transactions')
     and (
       has_table_privilege('vietqora_api', c.oid, 'UPDATE')
       or has_table_privilege('vietqora_api', c.oid, 'DELETE')
     )),
  0,
  'vietqora_api khong co quyen UPDATE/DELETE tren audit_logs va inv_stock_transactions'
);

select * from finish();

rollback;
