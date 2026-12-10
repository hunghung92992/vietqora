-- =============================================================================
-- VIETQORA v3.0-RS — M19: Chính sách Bật/Tắt Khóa cứng (Hard-Lock) cấp Lab
-- =============================================================================
-- Mục tiêu:
--   * Cho phép LAB_ADMIN / QA / TRUONG_KHOA (và SUPER_ADMIN) bật/tắt chế độ
--     Khóa cứng (Hard-Lock) toàn phòng xét nghiệm mà không mở rộng quyền sửa
--     trên bảng public.tenants (vốn chỉ dành riêng cho LAB_ADMIN/SUPER_ADMIN).
--   * Mặc định khi chưa có bản ghi: enabled = true (tương thích 100% Gói 2A).
--   * Multi-Tenant + ENABLE/FORCE RLS + Không cho xóa cứng + Zero-PII.
-- =============================================================================

-- 1) Hàm helper kiểm tra vai trò quản lý IQC của đúng tenant
create or replace function app.is_iqc_manager(p_tenant_id uuid default null)
returns boolean
language sql
stable
security definer
set search_path = pg_catalog, public, app
as $$
  select
    app.is_super()
    or (
      not app.is_viewer()
      and exists (
        select 1
        from public.users u
        where u.tenant_id = coalesce(p_tenant_id, app.current_tenant_id())
          and u.id = app.current_user_id()
          and u.role in ('LAB_ADMIN', 'QA', 'TRUONG_KHOA')
          and u.is_active
      )
    );
$$;

revoke all on function app.is_iqc_manager(uuid) from public, anon, authenticated;
grant execute on function app.is_iqc_manager(uuid) to vietqora_api;

-- 2) Bảng 55: public.iqc_hard_lock_policies (1 bản ghi / Lab)
create table public.iqc_hard_lock_policies (
  tenant_id  uuid        primary key references public.tenants (id) on delete restrict,
  enabled    boolean     not null default true,
  reason     text,
  updated_by uuid        references public.users (id) on delete restrict,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  constraint iqc_hard_lock_policies_reason_check
    check (
      reason is null
      or (
        btrim(reason) <> ''
        and char_length(reason) <= 1000
        and reason !~* E'(^|[\r\n])P\\||PID\\|'
      )
    )
);

revoke all on public.iqc_hard_lock_policies from anon, authenticated, public;
grant select, insert, update on public.iqc_hard_lock_policies to vietqora_api;

alter table public.iqc_hard_lock_policies enable row level security;
alter table public.iqc_hard_lock_policies force row level security;

create policy iqc_hard_lock_policies_select on public.iqc_hard_lock_policies
  for select to vietqora_api
  using (tenant_id = app.current_tenant_id());

create policy iqc_hard_lock_policies_insert on public.iqc_hard_lock_policies
  for insert to vietqora_api
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active(tenant_id)
    and app.is_iqc_manager(tenant_id)
  );

create policy iqc_hard_lock_policies_update on public.iqc_hard_lock_policies
  for update to vietqora_api
  using (tenant_id = app.current_tenant_id())
  with check (
    tenant_id = app.current_tenant_id()
    and app.tenant_is_active(tenant_id)
    and app.is_iqc_manager(tenant_id)
  );

select app.add_updated_at_trigger('public.iqc_hard_lock_policies'::regclass);

create or replace function app.iqc_hard_lock_policies_guard_write()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
begin
  if tg_op = 'DELETE' then
    raise exception 'Khong duoc xoa cung chinh sach Hard-Lock cua phong xet nghiem'
      using errcode = '42501';
  end if;

  if tg_op = 'UPDATE' then
    if new.tenant_id is distinct from old.tenant_id
       or new.created_at is distinct from old.created_at then
      raise exception 'Khong duoc doi dinh danh tenant hoac thoi diem tao chinh sach Hard-Lock'
        using errcode = '42501';
    end if;
  end if;

  return new;
end;
$$;

create trigger iqc_hard_lock_policies_guard_write
  before update or delete on public.iqc_hard_lock_policies
  for each row execute function app.iqc_hard_lock_policies_guard_write();

revoke all on function app.iqc_hard_lock_policies_guard_write()
  from public, anon, authenticated, vietqora_api;
