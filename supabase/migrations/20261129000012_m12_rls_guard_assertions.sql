-- =============================================================================
-- VIETQORA — M12: RLS guard assertions (không tạo bảng)
-- =============================================================================
-- Chốt chặn cuối của chuỗi migration. Nếu bất kỳ điều nào sau đây sai thì
-- `supabase db reset` PHẢI thất bại, không cho phép tồn tại trạng thái "bảng có
-- dữ liệu nhưng không có RLS":
--   1. Schema `public` có đúng 45 bảng nghiệp vụ.
--   2. Mọi bảng đều bật ROW LEVEL SECURITY và FORCE ROW LEVEL SECURITY.
--   3. Mọi bảng đều có ít nhất một policy và một policy SELECT.
-- =============================================================================

do $$
declare
  v_expected   constant integer := 45;
  v_total      integer;
  v_offenders  text;
begin
  select count(*)::integer
    into v_total
  from pg_class c
  join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public'
    and c.relkind = 'r'
    and not c.relispartition;

  if v_total <> v_expected then
    raise exception
      'VIETQORA RLS guard: public co % bang, chuan phai la % bang',
      v_total, v_expected
      using errcode = 'P0001';
  end if;

  select string_agg(c.relname::text, ', ' order by c.relname)
    into v_offenders
  from pg_class c
  join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public'
    and c.relkind = 'r'
    and not c.relispartition
    and (not c.relrowsecurity or not c.relforcerowsecurity);

  if v_offenders is not null then
    raise exception
      'VIETQORA RLS guard: bang chua bat/force RLS: %',
      v_offenders
      using errcode = 'P0001';
  end if;

  select string_agg(c.relname::text, ', ' order by c.relname)
    into v_offenders
  from pg_class c
  join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public'
    and c.relkind = 'r'
    and not c.relispartition
    and not exists (
      select 1
      from pg_policies p
      where p.schemaname = 'public'
        and p.tablename = c.relname
    );

  if v_offenders is not null then
    raise exception
      'VIETQORA RLS guard: bang khong co policy nao: %',
      v_offenders
      using errcode = 'P0001';
  end if;

  select string_agg(c.relname::text, ', ' order by c.relname)
    into v_offenders
  from pg_class c
  join pg_namespace n on n.oid = c.relnamespace
  where n.nspname = 'public'
    and c.relkind = 'r'
    and not c.relispartition
    and not exists (
      select 1
      from pg_policies p
      where p.schemaname = 'public'
        and p.tablename = c.relname
        and p.cmd = 'SELECT'
    );

  if v_offenders is not null then
    raise exception
      'VIETQORA RLS guard: bang khong co policy SELECT: %',
      v_offenders
      using errcode = 'P0001';
  end if;

  raise notice 'VIETQORA RLS guard OK: % bang, tat ca deu force RLS va co policy.', v_total;
end;
$$;

comment on schema public is
  'VIETQORA — 45 bang nghiep vu, moi bang bat FORCE RLS va co policy (M12 guard).';
