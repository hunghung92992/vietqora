-- =============================================================================
-- VIETQORA v3.0-RS — M11: Thư viện Tri thức 2 Tầng & Đào tạo CME (2 bảng)
-- =============================================================================
-- Bảng (MOD-005..010 + Video MOD-002):
--   42. knowledge_items         (tenant_id NULL = Global; NOT NULL = Nội bộ Lab)
--   43. knowledge_practice_logs (lịch sử tự luyện CME — cho phép VIEWER tự INSERT)
-- =============================================================================

-- -----------------------------------------------------------------------------
-- 42) knowledge_items (2 tầng: Global tenant_id IS NULL vs Nội bộ Lab)
-- -----------------------------------------------------------------------------
create table public.knowledge_items (
  id           uuid         primary key default gen_random_uuid(),
  tenant_id    uuid         references public.tenants (id) on delete restrict,
  module_code  varchar(16)  not null,
  title        text         not null,
  slug         varchar(160) not null,
  status       varchar(16)  not null default 'DRAFT',
  is_pinned    boolean      not null default false,
  require_ack  boolean      not null default false,
  content_json jsonb        not null default '{}'::jsonb,
  created_by   uuid         not null references public.users (id) on delete restrict,
  published_at timestamptz,
  created_at   timestamptz  not null default now(),
  updated_at   timestamptz  not null default now(),
  constraint knowledge_items_module_code_check
    check (module_code in ('MOD-002', 'MOD-005', 'MOD-006', 'MOD-007', 'MOD-008', 'MOD-009', 'MOD-010')),
  constraint knowledge_items_status_check
    check (status in ('DRAFT', 'PENDING', 'PUBLISHED', 'ARCHIVED'))
);

create unique index idx_knowledge_items_global_slug
  on public.knowledge_items (module_code, slug)
  where tenant_id is null;

create unique index idx_knowledge_items_tenant_slug
  on public.knowledge_items (tenant_id, module_code, slug)
  where tenant_id is not null;

-- Tìm kiếm tiếng Việt không dấu < 100ms bằng pg_trgm + unaccent
create index idx_knowledge_items_title_trgm
  on public.knowledge_items
  using gin (app.unaccent_immutable(title) gin_trgm_ops);

revoke all on public.knowledge_items from anon, authenticated, public;
grant select, insert, update, delete on public.knowledge_items to vietqora_api;
alter table public.knowledge_items enable row level security;
alter table public.knowledge_items force row level security;

-- RLS 2 tầng:
--   * Dòng Global (tenant_id IS NULL): mọi Lab ACTIVE (hoặc SUPER_ADMIN) được đọc; chỉ SUPER_ADMIN được ghi
--   * Dòng Nội bộ Lab (tenant_id IS NOT NULL): chỉ đúng Lab đó đọc/ghi (chặn VIEWER khi ghi)
create policy knowledge_items_two_tier_select on public.knowledge_items
  for select to vietqora_api
  using (
    (tenant_id is null and (app.tenant_is_active() or app.is_super()))
    or tenant_id = app.current_tenant_id()
  );

create policy knowledge_items_two_tier_insert on public.knowledge_items
  for insert to vietqora_api
  with check (
    (tenant_id is null and app.is_super())
    or (
      tenant_id is not null
      and tenant_id = app.current_tenant_id()
      and app.tenant_is_active()
      and not app.is_viewer()
    )
  );

create policy knowledge_items_two_tier_update on public.knowledge_items
  for update to vietqora_api
  using (
    (tenant_id is null and app.is_super())
    or (
      tenant_id is not null
      and tenant_id = app.current_tenant_id()
      and app.tenant_is_active()
      and not app.is_viewer()
    )
  )
  with check (
    (tenant_id is null and app.is_super())
    or (
      tenant_id is not null
      and tenant_id = app.current_tenant_id()
      and app.tenant_is_active()
      and not app.is_viewer()
    )
  );

create policy knowledge_items_two_tier_delete on public.knowledge_items
  for delete to vietqora_api
  using (
    (tenant_id is null and app.is_super())
    or (
      tenant_id is not null
      and tenant_id = app.current_tenant_id()
      and app.tenant_is_active()
      and not app.is_viewer()
    )
  );

select app.add_updated_at_trigger('public.knowledge_items'::regclass);

-- -----------------------------------------------------------------------------
-- 43) knowledge_practice_logs (Lịch sử tự luyện CME — cho phép VIEWER tự INSERT)
-- -----------------------------------------------------------------------------
create table public.knowledge_practice_logs (
  id           uuid         primary key default gen_random_uuid(),
  tenant_id    uuid         not null references public.tenants (id) on delete restrict,
  user_id      uuid         not null references public.users (id) on delete restrict,
  module_code  varchar(16)  not null,
  item_id      uuid         not null references public.knowledge_items (id) on delete restrict,
  score_pct    numeric(5,2) not null,
  answers_json jsonb        not null default '{}'::jsonb,
  completed_at timestamptz  not null default now(),
  constraint knowledge_practice_logs_tenant_id_id_key unique (tenant_id, id),
  constraint knowledge_practice_logs_module_check
    check (module_code in ('MOD-005', 'MOD-006', 'MOD-007', 'MOD-008', 'MOD-009', 'MOD-010')),
  constraint knowledge_practice_logs_score_check
    check (score_pct between 0 and 100)
);

create index idx_knowledge_practice_logs_tenant_user
  on public.knowledge_practice_logs (tenant_id, user_id, completed_at desc);

revoke all on public.knowledge_practice_logs from anon, authenticated, public;
grant select, insert on public.knowledge_practice_logs to vietqora_api;
alter table public.knowledge_practice_logs enable row level security;
alter table public.knowledge_practice_logs force row level security;

create policy knowledge_practice_logs_tenant_select on public.knowledge_practice_logs
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id());

-- Ngoại lệ cho phép mọi thành viên (kể cả VIEWER) tự ghi nhận kết quả tự luyện của chính mình
create policy knowledge_practice_logs_self_insert on public.knowledge_practice_logs
  for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active()
    and user_id = app.current_user_id()
  );

create trigger knowledge_practice_logs_forbid_mutation
  before update or delete on public.knowledge_practice_logs
  for each row execute function app.forbid_mutation();

-- Ngăn thành viên Lab A ghi lịch sử tự luyện trỏ tới bài viết nội bộ của Lab B
create or replace function app.knowledge_practice_logs_guard_item_tenant()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_item_tenant uuid;
begin
  select tenant_id
    into v_item_tenant
  from public.knowledge_items
  where id = new.item_id;

  if not found then
    raise exception 'Khong tim thay muc tri thuc %', new.item_id
      using errcode = '23503';
  end if;

  if v_item_tenant is not null and v_item_tenant <> new.tenant_id then
    raise exception 'Khong duoc tham chieu muc tri thuc noi bo cua Lab khac'
      using errcode = '42501';
  end if;

  return new;
end;
$$;

create trigger knowledge_practice_logs_guard_item_tenant
  before insert on public.knowledge_practice_logs
  for each row execute function app.knowledge_practice_logs_guard_item_tenant();
