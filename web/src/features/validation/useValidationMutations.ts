import { useMutation, useQueryClient } from "@tanstack/react-query";
import type * as React from "react";

import { validationApi } from "./api";
import type { LifecycleAction } from "./components/DossierBar";
import { isDossierEditableStatus } from "./permissions";
import { getProtocolGuide } from "./protocolGuides";
import type {
  ComputeStudyResponse,
  CreateDossierRequest,
  DossierDetailDto,
  DossierListResponse,
  DossierSummaryDto,
  MuPullResponse,
  ProtocolCatalogItem,
  StudyDto,
  UpdateDossierRequest,
  VerifyHashResponse,
} from "./types";
import { dossierStatusMeta, formatValidationError } from "./utils";

export interface ActiveContextRef {
  dossierId: string;
  protocol: string;
}

export interface ValidationMutationDeps {
  activeCtxRef: React.RefObject<ActiveContextRef>;
  dossier: DossierDetailDto | null;
  activeProto: ProtocolCatalogItem | null;
  activeProtocol: string;
  currentStudy: StudyDto | null;
  draftInput: Record<string, unknown>;
  statusFilter: string;
  targetFilter: string;
  setStatusFilter: React.Dispatch<React.SetStateAction<string>>;
  setTargetFilter: React.Dispatch<React.SetStateAction<string>>;
  setDrawerMode: React.Dispatch<React.SetStateAction<"create" | "edit" | null>>;
  setSelectedDossierId: React.Dispatch<React.SetStateAction<string>>;
  setLifecycleAction: React.Dispatch<React.SetStateAction<LifecycleAction | null>>;
  setDraftInput: React.Dispatch<React.SetStateAction<Record<string, unknown>>>;
  setDraftIsSample: React.Dispatch<React.SetStateAction<boolean>>;
  setPreviewResult: React.Dispatch<React.SetStateAction<ComputeStudyResponse | null>>;
  setMuPullData: React.Dispatch<React.SetStateAction<MuPullResponse | null>>;
  setVerifyResult: React.Dispatch<React.SetStateAction<VerifyHashResponse | null>>;
  setNotice: React.Dispatch<React.SetStateAction<string | null>>;
  setActionError: React.Dispatch<React.SetStateAction<string | null>>;
}

function toSummary(d: DossierDetailDto): DossierSummaryDto {
  return {
    id: d.id, dossier_code: d.dossier_code, target_type: d.target_type, title: d.title,
    template_code: d.template_code, equipment_id: d.equipment_id, test_id: d.test_id,
    inventory_lot_id: d.inventory_lot_id, status: d.status, overall_verdict: d.overall_verdict,
    integrity_hash: d.integrity_hash, capa_ticket_id: d.capa_ticket_id,
    study_count: d.studies.length, has_sample_data: d.has_sample_data,
    evidence_count: d.evidence_count, approved_by: d.approved_by, approved_at: d.approved_at,
    created_by: d.created_by, created_at: d.created_at, updated_at: d.updated_at,
  };
}

export function useValidationMutations(deps: ValidationMutationDeps) {
  const queryClient = useQueryClient();

  const isSameCtx = (dossierId: string, protocol: string) =>
    deps.activeCtxRef.current.dossierId === dossierId &&
    deps.activeCtxRef.current.protocol.toUpperCase() === protocol.toUpperCase();

  const invalidateDossier = async (id?: string) => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ["validation", "dossiers"] }),
      id ? queryClient.invalidateQueries({ queryKey: ["validation", "dossier", id] }) : Promise.resolve(),
    ]);
  };

  const createDossierMut = useMutation({
    mutationFn: (body: CreateDossierRequest) => validationApi.createDossier(body),
    onSuccess: async (created) => {
      queryClient.setQueryData(["validation", "dossier", created.id], created);
      const summary = toSummary(created);
      queryClient.setQueriesData<DossierListResponse>(
        { queryKey: ["validation", "dossiers"] },
        (prev) =>
          prev
            ? { ...prev, items: [summary, ...prev.items.filter((i) => i.id !== created.id)], total: prev.total + 1 }
            : { items: [summary], total: 1, limit: 100, offset: 0 },
      );
      if (deps.statusFilter && deps.statusFilter !== created.status) deps.setStatusFilter("");
      if (deps.targetFilter && deps.targetFilter !== created.target_type) deps.setTargetFilter("");
      deps.setDrawerMode(null);
      deps.setSelectedDossierId(created.id);
      deps.setVerifyResult(null);
      deps.setActionError(null);
      deps.setNotice(`Đã tạo hồ sơ ${created.dossier_code}.`);
      await invalidateDossier(created.id);
    },
  });

  const updateDossierMut = useMutation({
    mutationFn: ({ id, body }: { id: string; body: UpdateDossierRequest }) =>
      validationApi.updateDossier(id, body),
    onSuccess: async (updated) => {
      queryClient.setQueryData(["validation", "dossier", updated.id], updated);
      deps.setDrawerMode(null);
      deps.setActionError(null);
      deps.setNotice(`Đã cập nhật hồ sơ ${updated.dossier_code}.`);
      await invalidateDossier(updated.id);
    },
  });

  const computeMut = useMutation({
    mutationFn: async () => {
      const ctx = { dossierId: deps.activeCtxRef.current.dossierId, protocol: deps.activeProto?.code ?? deps.activeProtocol };
      if (Object.keys(deps.draftInput).length === 0) {
        throw new Error("Chưa có số liệu để tính. Nhập số liệu, dán Excel hoặc bấm Nạp dữ liệu ví dụ.");
      }
      const res = await validationApi.computeStudy({ protocol_code: ctx.protocol, input_payload: deps.draftInput });
      return { res, ctx };
    },
    onSuccess: ({ res, ctx }) => {
      if (!isSameCtx(ctx.dossierId, ctx.protocol)) return;
      deps.setPreviewResult(res);
      deps.setActionError(null);
      deps.setNotice("Đã chạy thử tính toán (chưa lưu vào hồ sơ).");
    },
    onError: (err) => deps.setActionError(formatValidationError(err)),
  });

  const saveStudyMut = useMutation({
    mutationFn: async (opts: { isSample: boolean; payload: Record<string, unknown>; runCompute: boolean }) => {
      if (!deps.dossier) throw new Error("Vui lòng tạo hoặc chọn hồ sơ trước khi lưu.");
      if (opts.runCompute && Object.keys(opts.payload).length === 0) {
        throw new Error("Chưa có số liệu để tính toán và lưu. Nhập số liệu, dán Excel hoặc bấm Nạp dữ liệu ví dụ.");
      }
      const ctx = { dossierId: deps.dossier.id, protocol: deps.activeProto?.code ?? deps.activeProtocol };
      const saved = await validationApi.upsertStudy(ctx.dossierId, {
        protocol_code: ctx.protocol, is_sample_data: opts.isSample, input_payload: opts.payload, run_compute: opts.runCompute,
      });
      return { saved, ctx };
    },
    onSuccess: async ({ saved, ctx }) => {
      if (isSameCtx(ctx.dossierId, ctx.protocol)) {
        deps.setPreviewResult(null);
        deps.setActionError(null);
        deps.setDraftIsSample(saved.is_sample_data);
        const label = getProtocolGuide(saved.protocol_code).shortLabel;
        deps.setNotice(
          saved.is_sample_data
            ? `Đã nạp dữ liệu ví dụ cho chuẩn ${label}.`
            : `Đã tính toán và lưu kết quả chuẩn ${label}.`,
        );
      }
      await invalidateDossier(saved.dossier_id);
    },
    onError: (err) => deps.setActionError(formatValidationError(err)),
  });

  const clearStudyMut = useMutation({
    mutationFn: async () => {
      const ctx = { dossierId: deps.dossier?.id ?? deps.activeCtxRef.current.dossierId, protocol: deps.activeProto?.code ?? deps.activeProtocol };
      let deletedStudy = false;
      if (deps.currentStudy && deps.dossier && isDossierEditableStatus(deps.dossier.status)) {
        await validationApi.deleteStudy(deps.currentStudy.id);
        deletedStudy = true;
      }
      return { ctx, deletedStudy };
    },
    onSuccess: async ({ ctx, deletedStudy }) => {
      if (isSameCtx(ctx.dossierId, ctx.protocol)) {
        deps.setDraftInput({});
        deps.setDraftIsSample(false);
        deps.setPreviewResult(null);
        deps.setActionError(null);
        deps.setNotice(deletedStudy
          ? "Đã xóa chuẩn hiện tại khỏi hồ sơ."
          : "Đã xóa trắng dữ liệu nhập của chuẩn hiện tại.");
      }
      if (ctx.dossierId) await invalidateDossier(ctx.dossierId);
    },
    onError: (err) => deps.setActionError(formatValidationError(err)),
  });

  const muPullMut = useMutation({
    mutationFn: async (opts?: { from_date?: string; to_date?: string; unit_mode?: "ABSOLUTE" | "PERCENT" }) => {
      if (!deps.dossier) throw new Error("Vui lòng chọn hồ sơ trước khi kéo dữ liệu MU.");
      const ctx = { dossierId: deps.dossier.id, protocol: "ISO_20914_MU" };
      const mode = opts?.unit_mode ?? (deps.draftInput.unit_mode === "PERCENT" ? "PERCENT" : "ABSOLUTE");
      const res = await validationApi.pullMuIqcEqa(ctx.dossierId, {
        from_date: opts?.from_date || undefined, to_date: opts?.to_date || undefined, unit_mode: mode,
      });
      return { res, ctx };
    },
    onSuccess: ({ res, ctx }) => {
      if (!isSameCtx(ctx.dossierId, ctx.protocol)) return;
      deps.setMuPullData(res);
      deps.setActionError(null);
      const suggested = res.suggested_mu_input;
      deps.setDraftInput((prev) => ({
        ...prev,
        unit_mode: res.unit_mode,
        u_rw: typeof suggested.u_rw === "number" ? suggested.u_rw : prev.u_rw,
        u_bias: typeof suggested.u_bias === "number" ? suggested.u_bias : res.u_bias,
        k_cov: typeof prev.k_cov === "number" ? prev.k_cov : 2,
        iqc_n_points: res.iqc_n_points,
      }));
      deps.setDraftIsSample(false);
      deps.setNotice(`Đã kéo ${res.iqc_n_points} điểm Nội kiểm IQC và ${res.eqa_n_points} mẫu Ngoại kiểm EQA hợp lệ (đã loại đợt VOID).`);
    },
    onError: (err) => deps.setActionError(formatValidationError(err)),
  });

  const lifecycleMut = useMutation({
    mutationFn: async (input: { action: LifecycleAction; overall_verdict?: string; notes?: string; reason?: string }) => {
      if (!deps.dossier) throw new Error("Chưa chọn hồ sơ.");
      if (input.action === "approve") return validationApi.approveDossier(deps.dossier.id, { overall_verdict: input.overall_verdict, notes: input.notes });
      if (input.action === "reject") return validationApi.rejectDossier(deps.dossier.id, { reason: input.reason ?? "" });
      if (input.action === "lock") return validationApi.lockDossier(deps.dossier.id, { overall_verdict: input.overall_verdict, notes: input.notes });
      return validationApi.reopenDossier(deps.dossier.id, { reopen_reason: input.reason ?? "" });
    },
    onSuccess: async (updated) => {
      queryClient.setQueryData(["validation", "dossier", updated.id], updated);
      deps.setLifecycleAction(null);
      deps.setVerifyResult(null);
      deps.setActionError(null);
      deps.setNotice(`Đã chuyển hồ sơ ${updated.dossier_code} sang trạng thái ${dossierStatusMeta(updated.status).label}.`);
      await invalidateDossier(updated.id);
    },
  });

  const verifyMut = useMutation({
    mutationFn: async () => {
      if (!deps.dossier) throw new Error("Chưa chọn hồ sơ.");
      const targetId = deps.dossier.id;
      const res = await validationApi.verifyHash(targetId);
      return { res, targetId };
    },
    onSuccess: ({ res, targetId }) => {
      if (deps.activeCtxRef.current.dossierId !== targetId) return;
      deps.setVerifyResult(res);
      deps.setActionError(null);
    },
    onError: (err) => deps.setActionError(formatValidationError(err)),
  });

  return { createDossierMut, updateDossierMut, computeMut, saveStudyMut, clearStudyMut, muPullMut, lifecycleMut, verifyMut };
}
