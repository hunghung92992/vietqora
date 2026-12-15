-- VIETQORA v3.0-RS — M23: EQA semi-quantitative result inputs
-- Incremental migration; M00-M22 remain immutable.

alter table public.eqa_results
  add column if not exists semi_quant_lab integer,
  add column if not exists semi_quant_peer integer;

alter table public.eqa_results
  drop constraint if exists eqa_results_semi_quant_lab_check,
  drop constraint if exists eqa_results_semi_quant_peer_check;

alter table public.eqa_results
  add constraint eqa_results_semi_quant_lab_check
    check (semi_quant_lab is null or semi_quant_lab >= 0),
  add constraint eqa_results_semi_quant_peer_check
    check (semi_quant_peer is null or semi_quant_peer >= 0);
