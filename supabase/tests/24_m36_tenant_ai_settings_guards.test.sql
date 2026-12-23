BEGIN;
SELECT plan(22);

-- Metadata & privilege assertions
SELECT is((SELECT count(*)::integer FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind='r'), 96, 'public table count is 96');
SELECT ok((SELECT relrowsecurity FROM pg_class WHERE oid='public.tenant_ai_settings'::regclass), 'RLS enabled');
SELECT ok((SELECT relforcerowsecurity FROM pg_class WHERE oid='public.tenant_ai_settings'::regclass), 'RLS forced');
SELECT ok(NOT has_table_privilege('vietqora_api','public.tenant_ai_settings','DELETE'), 'API cannot delete settings');
SELECT ok(NOT has_table_privilege('anon','public.tenant_ai_settings','SELECT'), 'anon cannot select settings');
SELECT ok(NOT has_table_privilege('authenticated','public.tenant_ai_settings','SELECT'), 'authenticated cannot select settings');
SELECT ok(EXISTS (SELECT 1 FROM pg_policies WHERE schemaname='public' AND tablename='tenant_ai_settings' AND policyname='tenant_ai_settings_select_tenant'), 'tenant-scoped SELECT policy exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_policies WHERE schemaname='public' AND tablename='tenant_ai_settings' AND policyname='tenant_ai_settings_insert_tenant' AND with_check LIKE '%is_viewer%'), 'viewer-blocking INSERT policy exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_policies WHERE schemaname='public' AND tablename='tenant_ai_settings' AND policyname='tenant_ai_settings_update_tenant' AND qual LIKE '%is_viewer%' AND with_check LIKE '%is_viewer%'), 'viewer-blocking UPDATE policy exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid='public.tenant_ai_settings'::regclass AND contype='f' AND conkey @> ARRAY[(SELECT attnum FROM pg_attribute WHERE attrelid='public.tenant_ai_settings'::regclass AND attname='tenant_id'), (SELECT attnum FROM pg_attribute WHERE attrelid='public.tenant_ai_settings'::regclass AND attname='updated_by')]::smallint[]), 'composite actor tenant FK exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid='public.tenant_ai_settings'::regclass AND conname='tenant_ai_settings_mode_check'), 'mode CHECK exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid='public.tenant_ai_settings'::regclass AND conname='tenant_ai_settings_provider_preset_check'), 'provider preset CHECK exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid='public.tenant_ai_settings'::regclass AND conname='tenant_ai_settings_provider_kind_check'), 'provider kind CHECK exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid='public.tenant_ai_settings'::regclass AND conname='tenant_ai_settings_base_url_check'), 'base URL length CHECK exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid='public.tenant_ai_settings'::regclass AND conname='tenant_ai_settings_model_check'), 'model length CHECK exists');
SELECT ok(EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid='public.tenant_ai_settings'::regclass AND conname='tenant_ai_settings_daily_quota_check'), 'quota CHECK exists');

-- Behavioral RLS & guard assertions under vietqora_api
INSERT INTO public.tenants (id, code, name, status)
VALUES
  ('a0000036-0000-4000-8000-000000000001', 'M36A', 'Lab M36 A', 'ACTIVE'),
  ('a0000036-0000-4000-8000-000000000002', 'M36B', 'Lab M36 B', 'ACTIVE');

SET LOCAL ROLE vietqora_api;
SELECT set_config('app.current_tenant_id', 'a0000036-0000-4000-8000-000000000001', true);
SELECT set_config('app.is_viewer', 'false', true);

SELECT lives_ok(
  $$INSERT INTO public.tenant_ai_settings(tenant_id, mode, provider_preset, provider_kind, model, daily_quota)
    VALUES('a0000036-0000-4000-8000-000000000001', 'OPENROUTER_OAUTH', 'openrouter', 'openai_compatible', 'google/gemini-2.5-flash', 250)$$,
  'tenant A editor inserts OPENROUTER_OAUTH row'
);

SELECT throws_ok(
  $$UPDATE public.tenant_ai_settings SET mode = 'INVALID_MODE' WHERE tenant_id = 'a0000036-0000-4000-8000-000000000001'$$,
  '23514',
  NULL,
  'invalid mode rejected by CHECK constraint'
);

SELECT throws_ok(
  $$DELETE FROM public.tenant_ai_settings WHERE tenant_id = 'a0000036-0000-4000-8000-000000000001'$$,
  '42501',
  NULL,
  'vietqora_api cannot DELETE tenant_ai_settings'
);

SELECT set_config('app.is_viewer', 'true', true);
SELECT throws_ok(
  $$INSERT INTO public.tenant_ai_settings(tenant_id, mode) VALUES('a0000036-0000-4000-8000-000000000001', 'DISABLED')$$,
  '42501',
  NULL,
  'VIEWER blocked from INSERT on tenant_ai_settings'
);

SELECT set_config('app.current_tenant_id', 'a0000036-0000-4000-8000-000000000002', true);
SELECT set_config('app.is_viewer', 'false', true);
SELECT is(
  (SELECT count(*)::integer FROM public.tenant_ai_settings),
  0,
  'tenant B sees 0 rows of tenant A settings'
);

SELECT throws_ok(
  $$INSERT INTO public.tenant_ai_settings(tenant_id, mode) VALUES('a0000036-0000-4000-8000-000000000001', 'DISABLED')$$,
  '42501',
  NULL,
  'tenant B blocked from writing tenant A settings'
);

RESET ROLE;
SELECT * FROM finish();
ROLLBACK;
