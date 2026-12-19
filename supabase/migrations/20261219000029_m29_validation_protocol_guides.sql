-- M29: Lab overrides for the 22 MOD-002 protocol guides.
create table public.validation_protocol_guides (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete restrict,
  protocol_code varchar(32) not null check (protocol_code in (
    'CARRYOVER','EP05_A3','EP06_ED2','EP07_EP37','EP09C','EP10_A3','EP12_ED3',
    'EP15_A3','EP17_A2','EP21_ED2','EP24_A2','EP26_ED2','EP28_A3C','EP34_DILUTION',
    'EP35_EP25_SAMPLE','ISO_20914_MU','REAGENT_EP12_RAPID','REAGENT_EP25_STABILITY',
    'REAGENT_EP26_LOT','REAGENT_ISO11133_MEDIA','REAGENT_M100_AST','REAGENT_MM03_PCR'
  )),
  section_ref varchar(160) not null,
  sample_prep_title varchar(200) not null,
  principles_json jsonb not null check (jsonb_typeof(principles_json) = 'array' and case when jsonb_typeof(principles_json) = 'array' then jsonb_array_length(principles_json) between 1 and 20 else false end),
  records_to_keep_json jsonb not null check (jsonb_typeof(records_to_keep_json) = 'array' and case when jsonb_typeof(records_to_keep_json) = 'array' then jsonb_array_length(records_to_keep_json) between 1 and 20 else false end),
  video_title varchar(200) not null,
  video_duration_hint varchar(32) not null,
  video_source_type varchar(16) not null default 'NONE' check (video_source_type in ('NONE','URL','UPLOAD')),
  video_url text,
  video_file_id uuid,
  updated_by uuid not null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (tenant_id, protocol_code),
  unique (tenant_id, id),
  constraint validation_protocol_guides_video_source_check check (
    (video_source_type = 'NONE' and video_url is null and video_file_id is null) or
    (video_source_type = 'URL' and video_url is not null and video_url ~ '^https://' and video_file_id is null) or
    (video_source_type = 'UPLOAD' and video_file_id is not null and video_url is null)
  ),
  constraint validation_protocol_guides_video_file_fkey foreign key (tenant_id, video_file_id)
    references public.evidence_files(tenant_id, id) on delete restrict,
  constraint validation_protocol_guides_updated_by_fkey foreign key (updated_by)
    references public.users(id) on delete restrict,
  constraint validation_protocol_guides_zero_pii_check check (
    app.validation_text_is_zero_pii(section_ref) and
    app.validation_text_is_zero_pii(sample_prep_title) and
    app.validation_text_is_zero_pii(video_title) and
    app.validation_text_is_zero_pii(principles_json::text) and
    app.validation_text_is_zero_pii(records_to_keep_json::text)
  )
);

alter table public.validation_protocol_guides enable row level security;
alter table public.validation_protocol_guides force row level security;
revoke all on public.validation_protocol_guides from anon, authenticated, public;
grant select, insert, update, delete on public.validation_protocol_guides to vietqora_api;

create policy validation_protocol_guides_select on public.validation_protocol_guides
  for select to vietqora_api using (tenant_id = app.current_tenant_id() and app.tenant_is_active());
create policy validation_protocol_guides_insert on public.validation_protocol_guides
  for insert to vietqora_api with check (
    tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer() and
    exists (
      select 1 from public.users u
      where u.id = app.current_user_id() and u.is_active
        and (
          (app.is_super() and u.role = 'SUPER_ADMIN')
          or (u.tenant_id = validation_protocol_guides.tenant_id and (
            u.role in ('SUPER_ADMIN','LAB_ADMIN','TRUONG_KHOA','QA')
            or coalesce((u.scoped_permissions->>'validation_guide_editor')::boolean, false)
          ))
        )
    )
  );
create policy validation_protocol_guides_update on public.validation_protocol_guides
  for update to vietqora_api using (tenant_id = app.current_tenant_id() and app.tenant_is_active()) with check (
    tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer() and
    exists (
      select 1 from public.users u
      where u.id = app.current_user_id() and u.is_active
        and (
          (app.is_super() and u.role = 'SUPER_ADMIN')
          or (u.tenant_id = validation_protocol_guides.tenant_id and (
            u.role in ('SUPER_ADMIN','LAB_ADMIN','TRUONG_KHOA','QA')
            or coalesce((u.scoped_permissions->>'validation_guide_editor')::boolean, false)
          ))
        )
    )
  );
create policy validation_protocol_guides_delete on public.validation_protocol_guides
  for delete to vietqora_api using (
    tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer() and
    exists (
      select 1 from public.users u
      where u.id = app.current_user_id() and u.is_active
        and (
          (app.is_super() and u.role = 'SUPER_ADMIN')
          or (u.tenant_id = validation_protocol_guides.tenant_id and (
            u.role in ('SUPER_ADMIN','LAB_ADMIN','TRUONG_KHOA','QA')
            or coalesce((u.scoped_permissions->>'validation_guide_editor')::boolean, false)
          ))
        )
    )
  );
