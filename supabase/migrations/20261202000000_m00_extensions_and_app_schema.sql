-- =============================================================================
-- VIETQORA v3.0-RS — M00: Extensions, Schema `app`, Role `vietqora_api`, Enums
-- =============================================================================
-- Chuẩn bị hạ tầng SQL thuần túy (0 bảng nghiệp vụ):
--   * Extensions : pgcrypto, citext, pg_trgm, unaccent, pgtap (extensions)
--   * Schema     : app (chứa hàm helper RLS và trigger dùng chung)
--   * Role       : vietqora_api (NOLOGIN, NOBYPASSRLS — role duy nhất API dùng)
--   * Enums      : public.device_status, public.inv_tx_type (khớp vietqora-domain)
--   * Triggers   : app.touch_updated_at(), app.forbid_mutation()
-- =============================================================================

create extension if not exists pgcrypto;
create extension if not exists citext;
create extension if not exists pg_trgm;
create extension if not exists unaccent;
create extension if not exists pgtap with schema extensions;

create schema if not exists app;

-- -----------------------------------------------------------------------------
-- Enums chuẩn hóa (khớp 100% crates/vietqora-domain/src/entities.rs)
-- -----------------------------------------------------------------------------
do $$
begin
  if not exists (
    select 1 from pg_type t
    join pg_namespace n on n.oid = t.typnamespace
    where n.nspname = 'public' and t.typname = 'device_status'
  ) then
    create type public.device_status as enum (
      'ACTIVE',
      'MAINTENANCE',
      'BROKEN',
      'RETIRED'
    );
  end if;

  if not exists (
    select 1 from pg_type t
    join pg_namespace n on n.oid = t.typnamespace
    where n.nspname = 'public' and t.typname = 'inv_tx_type'
  ) then
    create type public.inv_tx_type as enum (
      'IMPORT',
      'EXPORT',
      'OPEN_VIAL',
      'DISCARD',
      'ADJUST'
    );
  end if;
end;
$$;

-- -----------------------------------------------------------------------------
-- Role truy vấn của vietqora-api: NOBYPASSRLS tuyệt đối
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

-- Khóa quyền mặc định của anon/authenticated/PUBLIC trên schema public & app
revoke create on schema public from public, anon, authenticated;
revoke all on schema app from public, anon, authenticated;

grant usage on schema public to vietqora_api;
grant usage on schema app to vietqora_api;
grant usage on type public.device_status to vietqora_api;
grant usage on type public.inv_tx_type to vietqora_api;

-- Cho phép role postgres (pool/pgTAP) chạy `SET LOCAL ROLE vietqora_api`
do $$
begin
  if exists (select 1 from pg_roles where rolname = 'postgres') then
    execute 'grant vietqora_api to postgres';
  end if;
end;
$$;

-- -----------------------------------------------------------------------------
-- Hàm trigger dùng chung: tự cập nhật updated_at
-- -----------------------------------------------------------------------------
create or replace function app.touch_updated_at()
returns trigger
language plpgsql
set search_path = pg_catalog, public
as $$
begin
  new.updated_at := now();
  return new;
end;
$$;

-- -----------------------------------------------------------------------------
-- Hàm trigger dùng chung: chặn tuyệt đối UPDATE/DELETE trên bảng bất biến
-- -----------------------------------------------------------------------------
create or replace function app.forbid_mutation()
returns trigger
language plpgsql
set search_path = pg_catalog, public
as $$
begin
  raise exception 'Bang % bat bien, thao tac % bi tu choi',
    tg_table_name, tg_op
    using errcode = '55000';
end;
$$;

-- -----------------------------------------------------------------------------
-- Hàm chuẩn hóa tiếng Việt không dấu (IMMUTABLE) phục vụ GIN pg_trgm index
-- -----------------------------------------------------------------------------
create or replace function app.unaccent_immutable(p_text text)
returns text
language sql
immutable
parallel safe
set search_path = pg_catalog, public, extensions
as $$
  select lower(unaccent(coalesce(p_text, '')));
$$;

revoke all on function app.touch_updated_at() from public, anon, authenticated;
revoke all on function app.forbid_mutation() from public, anon, authenticated;
revoke all on function app.unaccent_immutable(text) from public, anon, authenticated;
grant execute on function app.unaccent_immutable(text) to vietqora_api;

comment on role vietqora_api is
  'VIETQORA v3.0-RS API role — NOBYPASSRLS; mọi truy vấn nghiệp vụ đi qua TenantTx & RLS.';
