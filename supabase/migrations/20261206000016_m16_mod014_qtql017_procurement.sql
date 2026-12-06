-- XN.QTQL.017 v2.0
create table public.inventory_suppliers (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id),
  name text not null check (length(trim(name)) between 1 and 200),
  address text not null,
  phone text not null,
  supplied_categories text not null,
  support_engineer_name text not null,
  support_engineer_phone text not null,
  is_active boolean not null default true,
  updated_at timestamptz not null default now(),
  unique (tenant_id, id)
);
create unique index inventory_suppliers_name_idx
  on public.inventory_suppliers (tenant_id, lower(trim(name)));

alter table public.inventory_items
  add column trade_name text,
  add column bid_decision text,
  add column supplier_id uuid,
  add column lead_time_months numeric(8,4) check (lead_time_months >= 0),
  add column avg_monthly_usage numeric(12,4) check (avg_monthly_usage >= 0),
  add constraint inventory_items_supplier_tenant_fk
    foreign key (tenant_id, supplier_id) references public.inventory_suppliers (tenant_id, id);

create table public.inventory_procurement_records (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants (id),
  kind text not null check (kind in ('feedback', 'evaluation', 'estimate', 'annual')),
  code text not null check (length(trim(code)) between 1 and 64),
  record_date date not null,
  supplier_id uuid,
  source_id uuid,
  payload jsonb not null check (jsonb_typeof(payload) = 'object'),
  version integer not null default 1 check (version > 0),
  created_by uuid not null references public.users (id),
  updated_at timestamptz not null default now(),
  unique (tenant_id, id),
  unique (tenant_id, kind, id),
  foreign key (tenant_id, supplier_id) references public.inventory_suppliers (tenant_id, id),
  foreign key (tenant_id, source_id) references public.inventory_workflow_records (tenant_id, id),
  check ((supplier_id is not null) = (kind in ('feedback', 'evaluation'))),
  check (source_id is null or kind = 'feedback'),
  check (kind not in ('feedback', 'evaluation') or
    (jsonb_typeof(payload->'criteria') = 'array' and jsonb_array_length(payload->'criteria') = 7) is true),
  check (kind <> 'estimate' or
    (payload->>'plan_type' in ('MONTHLY', 'SUPPLEMENTAL') and jsonb_typeof(payload->'lines') = 'array') is true),
  check (kind <> 'annual' or
    (jsonb_typeof(payload->'appendix_1') = 'array' and jsonb_typeof(payload->'appendix_2') = 'array'
      and jsonb_typeof(payload->'appendix_3') = 'array') is true)
);
create unique index inventory_procurement_code_idx
  on public.inventory_procurement_records (tenant_id, kind, lower(code));
create index inventory_procurement_list_idx
  on public.inventory_procurement_records (tenant_id, kind, record_date desc, id);

-- Financial values never enter the shared JSON payload.
create table public.inventory_procurement_prices (
  tenant_id uuid not null,
  plan_id uuid not null,
  line_id uuid not null,
  item_id uuid not null,
  kind text generated always as ('estimate') stored,
  unit_price numeric(14,2) not null check (unit_price >= 0),
  updated_at timestamptz not null default now(),
  primary key (tenant_id, plan_id, line_id),
  foreign key (tenant_id, kind, plan_id)
    references public.inventory_procurement_records (tenant_id, kind, id),
  foreign key (tenant_id, item_id) references public.inventory_items (tenant_id, id)
);

create function app.can_manage_procurement()
returns boolean language sql stable security definer
set search_path = pg_catalog, public, app
as $$
  select not app.is_viewer() and (app.is_super() or exists (
    select 1 from public.users u
    where u.id = app.current_user_id() and u.tenant_id = app.current_tenant_id() and u.is_active
      and (u.role in ('LAB_ADMIN', 'TRUONG_KHOA', 'QA')
           or 'APPROVE_VALIDATION_DOSSIER' = any(u.permission_flags))
  ));
$$;
revoke all on function app.can_manage_procurement() from public, anon, authenticated;
grant execute on function app.can_manage_procurement() to vietqora_api;

select app.enable_tenant_rls('public.inventory_suppliers'::regclass);
select app.enable_tenant_rls('public.inventory_procurement_records'::regclass);
select app.enable_tenant_rls('public.inventory_procurement_prices'::regclass);

do $$
declare
  relation regclass;
begin
  foreach relation in array array['public.inventory_suppliers'::regclass,
      'public.inventory_procurement_records'::regclass, 'public.inventory_procurement_prices'::regclass]
  loop
    execute format('create policy procurement_read on %s as restrictive for select to vietqora_api
      using (app.can_manage_procurement() or app.is_viewer())', relation);
    execute format('create policy procurement_insert on %s as restrictive for insert to vietqora_api
      with check (app.can_manage_procurement())', relation);
    execute format('create policy procurement_update on %s as restrictive for update to vietqora_api
      using (app.can_manage_procurement()) with check (app.can_manage_procurement())', relation);
    execute format('create policy procurement_delete on %s as restrictive for delete to vietqora_api
      using (app.can_manage_procurement())', relation);
  end loop;
end;
$$;

revoke delete on public.inventory_suppliers, public.inventory_procurement_records from vietqora_api;
create policy procurement_financial on public.inventory_procurement_prices as restrictive
  for all to vietqora_api
  using (not app.is_viewer() and app.has_flag('VIEW_INVENTORY_FINANCIAL'))
  with check (not app.is_viewer() and app.has_flag('VIEW_INVENTORY_FINANCIAL'));

create function app.guard_item_procurement()
returns trigger language plpgsql
set search_path = pg_catalog, public, app
as $$
begin
  if current_user = 'vietqora_api' and not app.can_manage_procurement() then
    if tg_op = 'INSERT' then
      if num_nonnulls(new.trade_name, new.bid_decision, new.supplier_id,
                      new.lead_time_months, new.avg_monthly_usage) > 0 then
        raise insufficient_privilege using message = 'Procurement item metadata requires approval rights';
      end if;
    elsif row(new.trade_name, new.bid_decision, new.supplier_id, new.lead_time_months, new.avg_monthly_usage)
          is distinct from
          row(old.trade_name, old.bid_decision, old.supplier_id, old.lead_time_months, old.avg_monthly_usage) then
      raise insufficient_privilege using message = 'Procurement item metadata requires approval rights';
    end if;
  end if;
  return new;
end;
$$;
revoke all on function app.guard_item_procurement() from public, anon, authenticated;
create trigger guard_item_procurement before insert or update on public.inventory_items
  for each row execute function app.guard_item_procurement();

alter table public.inventory_procurement_records
  add constraint inventory_procurement_no_financial_keys check (
    not jsonb_path_exists(payload, '$.**.unit_price')
    and not jsonb_path_exists(payload, '$.**.total_amount')
  );

-- Read quantities and prices in the same statement snapshot, with NUMERIC arithmetic.
create function app.procurement_estimate_financial(p_tenant uuid, p_plan uuid, p_payload jsonb)
returns jsonb language sql stable security invoker
set search_path = pg_catalog, public, app
as $$
  select case
    when app.is_viewer() or not app.has_flag('VIEW_INVENTORY_FINANCIAL')
      or p_tenant is distinct from app.current_tenant_id() then p_payload
    else p_payload || jsonb_build_object(
      'lines', coalesce(jsonb_agg(
        case when p.unit_price is null then line.value else line.value || jsonb_build_object(
          'unit_price', p.unit_price, 'total_amount', round(qty.amount * p.unit_price, 2)::text
        ) end order by line.ordinality
      ), '[]'::jsonb),
      'total_amount', case when count(*) filter (where qty.amount > 0 and p.unit_price is null) = 0
        then sum(round(qty.amount * p.unit_price, 2))::text end
    )
  end
  from jsonb_array_elements(p_payload->'lines') with ordinality as line(value, ordinality)
  cross join lateral (values ((line.value->>'qty')::numeric)) qty(amount)
  left join public.inventory_procurement_prices p
    on p.tenant_id = p_tenant and p.plan_id = p_plan and p.line_id = (line.value->>'line_id')::uuid;
$$;
revoke all on function app.procurement_estimate_financial(uuid, uuid, jsonb) from public, anon, authenticated;
grant execute on function app.procurement_estimate_financial(uuid, uuid, jsonb) to vietqora_api;
