-- =============================================================================
-- M13: Củng cố Trigger FEFO 2429-BYT (OPEN_VIAL, ADJUST != 0, múi giờ VN UTC+7)
--      và chỉ mục duy nhất liên kết qc_lots <-> inventory_lots
-- =============================================================================

create or replace function app.inv_stock_tx_apply_fefo()
returns trigger
language plpgsql
security definer
set search_path = pg_catalog, public, app
as $$
declare
  v_lot             public.inventory_lots%rowtype;
  v_today           date := (now() at time zone 'Asia/Ho_Chi_Minh')::date;
  v_new_balance     numeric(12,2);
  v_new_open_date   date;
  v_new_open_expiry date;
begin
  select *
    into v_lot
  from public.inventory_lots
  where tenant_id = new.tenant_id
    and id = new.lot_id
  for update;

  if not found then
    raise exception 'Khong tim thay lo kho % thuoc tenant hien tai', new.lot_id
      using errcode = '23503';
  end if;

  if new.tx_type = 'IMPORT' and new.qty_delta <= 0 then
    raise exception 'Giao dich IMPORT phai co qty_delta > 0'
      using errcode = '22023';
  end if;

  if new.tx_type in ('EXPORT', 'DISCARD') and new.qty_delta >= 0 then
    raise exception 'Giao dich % phai co qty_delta < 0', new.tx_type
      using errcode = '22023';
  end if;

  if new.tx_type = 'OPEN_VIAL' and new.qty_delta > 0 then
    raise exception 'Giao dich OPEN_VIAL phai co qty_delta <= 0'
      using errcode = '22023';
  end if;

  if new.tx_type = 'ADJUST' and new.qty_delta = 0 then
    raise exception 'Giao dich ADJUST phai co qty_delta khac 0'
      using errcode = '22023';
  end if;

  if new.tx_type in ('EXPORT', 'OPEN_VIAL') then
    if v_lot.qc_status <> 'ACCEPTED' then
      raise exception 'Chan xuat kho: lo % dang o trang thai % (phai la ACCEPTED)',
        v_lot.lot_number, v_lot.qc_status
        using errcode = 'P0001';
    end if;

    if v_lot.expiry_date < v_today then
      raise exception 'Chan xuat kho: lo % da het han su dung (%)',
        v_lot.lot_number, v_lot.expiry_date
        using errcode = 'P0001';
    end if;

    if v_lot.open_expiry_date is not null and v_lot.open_expiry_date < v_today then
      raise exception 'Chan xuat kho: lo % da het han sau mo nap (%)',
        v_lot.lot_number, v_lot.open_expiry_date
        using errcode = 'P0001';
    end if;

    if new.tx_type = 'OPEN_VIAL' and v_lot.qty_on_hand <= 0 then
      raise exception 'Chan mo nap: lo % da het ton kho (qty_on_hand = 0)',
        v_lot.lot_number
        using errcode = 'P0001';
    end if;
  end if;

  v_new_balance := v_lot.qty_on_hand + new.qty_delta;
  if v_new_balance < 0 then
    raise exception 'Chan xuat am kho: lo % chi con %, yeu cau thay doi %',
      v_lot.lot_number, v_lot.qty_on_hand, new.qty_delta
      using errcode = 'P0001';
  end if;

  v_new_open_date := v_lot.open_date;
  v_new_open_expiry := v_lot.open_expiry_date;
  if new.tx_type = 'OPEN_VIAL' and v_lot.open_date is null then
    v_new_open_date := v_today;
    if v_lot.open_vial_days is not null then
      v_new_open_expiry := least(v_lot.expiry_date, v_today + v_lot.open_vial_days);
    else
      v_new_open_expiry := v_lot.expiry_date;
    end if;
  end if;

  update public.inventory_lots
  set qty_on_hand      = v_new_balance,
      open_date        = v_new_open_date,
      open_expiry_date = v_new_open_expiry,
      updated_at       = now()
  where tenant_id = new.tenant_id
    and id = new.lot_id;

  new.balance_after := v_new_balance;
  if new.unit_price_snapshot is null then
    new.unit_price_snapshot := v_lot.unit_price;
  end if;

  return new;
end;
$$;

-- Chặn đẩy trùng 1 cặp (inventory_lot_id, level) vào qc_lots ở tầng CSDL
create unique index if not exists idx_qc_lots_unique_inventory_level
  on public.qc_lots (tenant_id, inventory_lot_id, level)
  where inventory_lot_id is not null and not is_deleted;
