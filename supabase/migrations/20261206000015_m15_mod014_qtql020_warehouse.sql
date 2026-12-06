-- XN.QTQL.020: warehouse metadata and saved operational forms.
alter table public.inventory_items
  add column warehouse_group text,
  add column barcode varchar(64),
  add column country_of_origin varchar(100),
  add column manufacturer varchar(200),
  add column equipment_id uuid,
  add constraint inventory_items_warehouse_group_check
    check (warehouse_group in ('HOA_CHAT_XN', 'SINH_PHAM', 'VTTH')),
  add constraint inventory_items_equipment_tenant_fk
    foreign key (tenant_id, equipment_id) references public.equipment (tenant_id, id);

-- The immutable ledger already stores the document reference in ref_code.
alter table public.inv_stock_transactions
  add column document_number varchar(64) generated always as (ref_code) stored,
  add column recipient_name varchar(150);

create table public.inventory_workflow_records (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id),
  kind text not null check (kind in ('receipt', 'comparison', 'preparation', 'incident', 'return')),
  record_date date not null,
  source_id uuid,
  payload jsonb not null check (jsonb_typeof(payload) = 'object'),
  created_by uuid not null references public.users (id),
  created_at timestamptz not null default now(),
  approved_by uuid references public.users (id),
  approved_at timestamptz,
  unique (tenant_id, id),
  foreign key (tenant_id, source_id) references public.inventory_workflow_records (tenant_id, id),
  check (source_id is null or kind = 'return'),
  check ((approved_by is null) = (approved_at is null)),
  check (approved_by is null or kind in ('comparison', 'incident'))
);

create index inventory_workflow_records_list_idx
  on public.inventory_workflow_records (tenant_id, kind, record_date desc, created_at desc);
create unique index inventory_workflow_receipt_code_idx
  on public.inventory_workflow_records (tenant_id, lower(payload->>'request_code'))
  where kind = 'receipt';
create unique index inventory_workflow_return_source_idx
  on public.inventory_workflow_records (tenant_id, source_id)
  where source_id is not null;

select app.enable_tenant_rls('public.inventory_workflow_records'::regclass);
revoke insert, update, delete on public.inventory_workflow_records from vietqora_api;
grant insert (tenant_id, kind, record_date, source_id, payload, created_by)
  on public.inventory_workflow_records to vietqora_api;
grant update (payload, approved_by, approved_at)
  on public.inventory_workflow_records to vietqora_api;

drop policy inventory_workflow_records_tenant_update on public.inventory_workflow_records;
create policy inventory_workflow_records_tenant_approve on public.inventory_workflow_records
  for update to vietqora_api
  using (
    tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer()
    and approved_at is null and kind in ('comparison', 'incident')
    and (app.has_flag('APPROVE_VALIDATION_DOSSIER') or exists (
      select 1 from public.users u where u.id = app.current_user_id()
        and u.tenant_id = inventory_workflow_records.tenant_id
        and u.is_active and u.role in ('LAB_ADMIN', 'TRUONG_KHOA', 'QA')
    ))
  )
  with check (
    tenant_id = app.current_tenant_id() and app.tenant_is_active() and not app.is_viewer()
    and approved_by = app.current_user_id() and approved_at is not null
  );
