-- =============================================================================
-- VIETQORA — M00: extensions, schema `app`, hàm trigger dùng chung, role API
-- =============================================================================
-- Không tạo bảng nghiệp vụ ở đây. M00 chỉ chuẩn bị nền tảng:
--   * pgcrypto  : gen_random_uuid(), crypt() cho pgTAP/seed
--   * citext    : email không phân biệt hoa thường
--   * pgtap     : bộ kiểm thử SQL chạy bằng `npx supabase test db`
--   * schema app: hàm helper RLS + trigger dùng chung
--   * role vietqora_api: role DUY NHẤT mà crates/api dùng để truy vấn; KHÔNG
--     phải postgres/service_role và KHÔNG có BYPASSRLS.
-- =============================================================================

create extension if not exists pgcrypto;
create extension if not exists citext;
create extension if not exists pgtap with schema extensions;

create schema if not exists app;

-- -----------------------------------------------------------------------------
-- Trigger cập nhật updated_at_utc
-- -----------------------------------------------------------------------------
create or replace function app.touch_updated_at()
returns trigger
language plpgsql
set search_path = pg_catalog, public
as $$
begin
  new.updated_at_utc := now();
  return new;
end;
$$;

-- -----------------------------------------------------------------------------
-- Trigger chặn UPDATE/DELETE (bảng INSERT-only)
-- -----------------------------------------------------------------------------
create or replace function app.forbid_update_delete()
returns trigger
language plpgsql
set search_path = pg_catalog, public
as $$
begin
  raise exception 'Bang % chi cho phep INSERT (thao tac % bi tu choi)',
    tg_table_name, tg_op
    using errcode = '55000';
end;
$$;

-- -----------------------------------------------------------------------------
-- Role truy vấn của API: thay thế hoàn toàn postgres/service_role ở tầng ứng dụng.
-- -----------------------------------------------------------------------------
do $$
begin
  if not exists (select 1 from pg_roles where rolname = 'vietqora_api') then
    create role vietqora_api
      nologin
      nosuperuser
      nocreatedb
      nocreaterole
      noinherit
      noreplication
      nobypassrls;
  else
    alter role vietqora_api
      nologin
      nosuperuser
      nocreatedb
      nocreaterole
      noinherit
      noreplication
      nobypassrls;
  end if;
end;
$$;

grant usage on schema public to vietqora_api;
grant usage on schema app to vietqora_api;

-- Cho phép role chạy migration/test (postgres) SET ROLE sang vietqora_api để
-- pgTAP kiểm chứng RLS đúng như đường truy cập thật của crates/api.
-- Membership KHÔNG cấp BYPASSRLS; chỉ cho phép chuyển vai trong phiên test.
do $$
begin
  if exists (select 1 from pg_roles where rolname = 'postgres') then
    execute 'grant vietqora_api to postgres';
  end if;
end;
$$;

comment on role vietqora_api is
  'VIETQORA API role — NOBYPASSRLS; mọi truy vấn nghiệp vụ đi qua RLS.';
