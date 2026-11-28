-- =============================================================================
-- VIETQORA — M11: Knowledge base (2 bảng)
--   kb_categories (#44), kb_articles (#45)
-- =============================================================================
-- D-07 (đã chốt):
--   * tenant_id IS NULL      -> nội dung/văn bản/tin chung TOÀN HỆ THỐNG,
--                               chỉ SUPERADMIN (app.is_super()) được ghi.
--   * tenant_id IS NOT NULL  -> nội dung nội bộ của Lab; chỉ Lab đó đọc/ghi.
--   * RLS SELECT: `tenant_id IS NULL OR tenant_id = app.current_tenant_id()`.
-- Q-019: nội dung tri thức phải khai báo license_code + attribution_text
--        (cột riêng hoặc trong metadata_json).
-- =============================================================================

-- --------------------------- kb_categories ----------------------------------
create table public.kb_categories (
  id             uuid primary key default gen_random_uuid(),
  tenant_id      uuid references public.saas_tenants (id) on delete restrict,
  code           varchar(64)  not null,
  name           varchar(200) not null,
  description    text,
  sort_order     smallint     not null default 0,
  is_active      boolean      not null default true,
  created_at_utc timestamptz  not null default now(),
  updated_at_utc timestamptz  not null default now(),
  deleted_at     timestamptz,
  constraint kb_categories_code_format_check
    check (code ~ '^[a-z0-9][a-z0-9_-]{1,63}$'),
  constraint kb_categories_tenant_id_id_key unique (tenant_id, id)
);

-- Mã danh mục duy nhất trong từng phạm vi (toàn hệ thống | một Lab).
create unique index kb_categories_tenant_code_uk
  on public.kb_categories (tenant_id, code)
  where tenant_id is not null and deleted_at is null;
create unique index kb_categories_global_code_uk
  on public.kb_categories (code)
  where tenant_id is null and deleted_at is null;
create index kb_categories_tenant_active_idx
  on public.kb_categories (tenant_id, is_active, sort_order);

-- ---------------------------- kb_articles -----------------------------------
create table public.kb_articles (
  id               uuid primary key default gen_random_uuid(),
  tenant_id        uuid references public.saas_tenants (id) on delete restrict,
  category_id      uuid references public.kb_categories (id) on delete restrict,
  kind             varchar(24)  not null,
  slug             varchar(160) not null,
  title            varchar(300) not null,
  summary          text,
  body_md          text         not null,
  metadata_json    jsonb        not null default '{}'::jsonb,
  license_code     varchar(32),
  attribution_text text,
  status           varchar(16)  not null default 'DRAFT',
  published_at     timestamptz,
  created_by       uuid references public.iam_users (id) on delete restrict,
  created_at_utc   timestamptz  not null default now(),
  updated_at_utc   timestamptz  not null default now(),
  deleted_at       timestamptz,
  -- D-07: 6 loại nội dung phục vụ MOD-005..010.
  constraint kb_articles_kind_check
    check (kind in (
      'MICROSCOPY', 'LAB_TEST', 'SIMULATION',
      'LEGAL_DOC', 'NEWS', 'ARTICLE'
    )),
  constraint kb_articles_status_check
    check (status in ('DRAFT', 'PUBLISHED', 'ARCHIVED')),
  constraint kb_articles_slug_format_check
    check (slug ~ '^[a-z0-9][a-z0-9-]{1,159}$'),
  constraint kb_articles_metadata_object_check
    check (jsonb_typeof(metadata_json) = 'object'),
  constraint kb_articles_published_at_check
    check (status <> 'PUBLISHED' or published_at is not null),
  -- Q-019: nội dung tri thức phải có giấy phép; chỉ tin/bài nội bộ của Lab
  -- mới được miễn.
  constraint kb_articles_license_check
    check (
      license_code is not null
      or metadata_json ? 'license_code'
      or (tenant_id is not null and kind in ('NEWS', 'ARTICLE'))
    ),
  constraint kb_articles_tenant_id_id_key unique (tenant_id, id)
);

-- Slug duy nhất trong từng phạm vi.
create unique index kb_articles_tenant_slug_uk
  on public.kb_articles (tenant_id, slug)
  where tenant_id is not null and deleted_at is null;
create unique index kb_articles_global_slug_uk
  on public.kb_articles (slug)
  where tenant_id is null and deleted_at is null;
create index kb_articles_tenant_kind_idx
  on public.kb_articles (tenant_id, kind, status, published_at desc);
create index kb_articles_category_idx
  on public.kb_articles (category_id);

-- Không cho bài viết của Lab A trỏ tới danh mục của Lab B.
-- Danh mục toàn hệ thống (tenant_id IS NULL) được dùng chung cho mọi Lab.
create or replace function app.kb_articles_guard_category()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_category_tenant uuid;
begin
  if new.category_id is null then
    return new;
  end if;

  select c.tenant_id into v_category_tenant
  from public.kb_categories c
  where c.id = new.category_id;

  if not found then
    raise exception 'Danh muc % khong ton tai', new.category_id
      using errcode = '23503';
  end if;

  if v_category_tenant is not null
     and v_category_tenant is distinct from new.tenant_id then
    raise exception 'Danh muc % thuoc tenant khac', new.category_id
      using errcode = '42501';
  end if;

  return new;
end;
$$;

create trigger kb_articles_guard_category
  before insert or update of category_id, tenant_id on public.kb_articles
  for each row execute function app.kb_articles_guard_category();

-- =============================================================================
-- RLS — tenant_id cho phép NULL nên không dùng app.enable_tenant_rls()
-- =============================================================================

-- --------------------------- kb_categories ----------------------------------
revoke all on public.kb_categories from anon, authenticated, PUBLIC;
grant select, insert, update, delete on public.kb_categories to vietqora_api;
alter table public.kb_categories enable row level security;
alter table public.kb_categories force row level security;

create policy kb_categories_select on public.kb_categories
  for select to vietqora_api
  using (tenant_id is null or tenant_id = app.current_tenant_id());

create policy kb_categories_insert on public.kb_categories
  for insert to vietqora_api
  with check (
    case
      when tenant_id is null then app.is_super()
      else tenant_id = app.current_tenant_id() and app.tenant_is_active()
    end
  );

create policy kb_categories_update on public.kb_categories
  for update to vietqora_api
  using (tenant_id is null or tenant_id = app.current_tenant_id())
  with check (
    case
      when tenant_id is null then app.is_super()
      else tenant_id = app.current_tenant_id() and app.tenant_is_active()
    end
  );

create policy kb_categories_delete on public.kb_categories
  for delete to vietqora_api
  using (
    case
      when tenant_id is null then app.is_super()
      else tenant_id = app.current_tenant_id() and app.tenant_is_active()
    end
  );

select app.add_updated_at_trigger('public.kb_categories'::regclass);

-- ---------------------------- kb_articles -----------------------------------
revoke all on public.kb_articles from anon, authenticated, PUBLIC;
grant select, insert, update, delete on public.kb_articles to vietqora_api;
alter table public.kb_articles enable row level security;
alter table public.kb_articles force row level security;

create policy kb_articles_select on public.kb_articles
  for select to vietqora_api
  using (tenant_id is null or tenant_id = app.current_tenant_id());

create policy kb_articles_insert on public.kb_articles
  for insert to vietqora_api
  with check (
    case
      when tenant_id is null then app.is_super()
      else tenant_id = app.current_tenant_id() and app.tenant_is_active()
    end
  );

create policy kb_articles_update on public.kb_articles
  for update to vietqora_api
  using (tenant_id is null or tenant_id = app.current_tenant_id())
  with check (
    case
      when tenant_id is null then app.is_super()
      else tenant_id = app.current_tenant_id() and app.tenant_is_active()
    end
  );

create policy kb_articles_delete on public.kb_articles
  for delete to vietqora_api
  using (
    case
      when tenant_id is null then app.is_super()
      else tenant_id = app.current_tenant_id() and app.tenant_is_active()
    end
  );

select app.add_updated_at_trigger('public.kb_articles'::regclass);

comment on table public.kb_categories is
  'Danh muc kho tri thuc (D-07). tenant_id NULL = dung chung toan he thong.';
comment on table public.kb_articles is
  'Bai viet kho tri thuc MOD-005..010 (D-07). tenant_id NULL = dung chung; khac NULL = noi bo Lab.';
