-- VIETQORA v3.0-RS — M33c: Bổ sung cột diễn giải (`description`) và tiểu mục áp dụng (`sub_item_codes`)
-- cho bảng `public.iso2429_evidence_items`. M00–M33b giữ nguyên bất biến.

alter table public.iso2429_evidence_items
  add column description text not null default '',
  add column sub_item_codes text[] not null default '{}'::text[],
  add constraint iso2429_evidence_items_description_len_check
    check (char_length(description) <= 4000),
  add constraint iso2429_evidence_items_description_zero_pii_hl7_check
    check (description !~* '(^|[^a-z])(p|pid)[|]'),
  add constraint iso2429_evidence_items_description_zero_pii_digits_check
    check (description !~ '[0-9]{10,}'),
  add constraint iso2429_evidence_items_sub_item_codes_len_check
    check (cardinality(sub_item_codes) <= 50);
