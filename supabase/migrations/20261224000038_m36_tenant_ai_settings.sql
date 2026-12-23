-- M36: per-tenant assistant provider configuration (BYOK / OpenRouter OAuth PKCE).
CREATE TABLE public.tenant_ai_settings (
    tenant_id uuid PRIMARY KEY REFERENCES public.tenants(id) ON DELETE RESTRICT,
    mode text NOT NULL DEFAULT 'SYSTEM_DEFAULT'
        CHECK (mode IN ('SYSTEM_DEFAULT', 'DISABLED', 'LAB_API_KEY', 'OPENROUTER_OAUTH')),
    provider_preset text NOT NULL DEFAULT 'gemini'
        CHECK (provider_preset IN ('gemini', 'openai', 'openrouter', 'deepseek', 'groq', 'custom_openai')),
    provider_kind text NOT NULL DEFAULT 'gemini'
        CHECK (provider_kind IN ('gemini', 'openai_compatible')),
    base_url text CHECK (base_url IS NULL OR char_length(base_url) <= 255),
    model text NOT NULL DEFAULT 'gemini-2.5-flash'
        CHECK (char_length(model) BETWEEN 1 AND 128),
    api_key_enc text,
    api_key_hint text CHECK (api_key_hint IS NULL OR char_length(api_key_hint) <= 24),
    daily_quota integer NOT NULL DEFAULT 100 CHECK (daily_quota BETWEEN 1 AND 100000),
    oauth_connected_at timestamptz,
    last_tested_at timestamptz,
    last_test_ok boolean,
    updated_by uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT tenant_ai_settings_updated_by_same_tenant_fk
        FOREIGN KEY (tenant_id, updated_by) REFERENCES public.users(tenant_id, id)
);

SELECT app.add_updated_at_trigger('public.tenant_ai_settings'::regclass);
ALTER TABLE public.tenant_ai_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.tenant_ai_settings FORCE ROW LEVEL SECURITY;
REVOKE ALL ON public.tenant_ai_settings FROM PUBLIC, anon, authenticated;
GRANT SELECT, INSERT, UPDATE ON public.tenant_ai_settings TO vietqora_api;

CREATE POLICY tenant_ai_settings_select_tenant
    ON public.tenant_ai_settings FOR SELECT TO vietqora_api
    USING (tenant_id = app.current_tenant_id());
CREATE POLICY tenant_ai_settings_insert_tenant
    ON public.tenant_ai_settings FOR INSERT TO vietqora_api
    WITH CHECK (tenant_id = app.current_tenant_id() AND NOT app.is_viewer());
CREATE POLICY tenant_ai_settings_update_tenant
    ON public.tenant_ai_settings FOR UPDATE TO vietqora_api
    USING (tenant_id = app.current_tenant_id() AND NOT app.is_viewer())
    WITH CHECK (tenant_id = app.current_tenant_id() AND NOT app.is_viewer());
