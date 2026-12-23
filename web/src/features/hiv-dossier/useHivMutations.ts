import { useMutation, useQueryClient } from "@tanstack/react-query";
import { hivDossierApi } from "./api";
import type { HivEvalStatus, HivStorageSlot } from "./types";

export function useHivMutations(tenantId: string, year: number, onSuccessMsg: (msg: string) => void) {
  const qc = useQueryClient();

  const invalidateCabinet = () => {
    void qc.invalidateQueries({ queryKey: ["hiv-cabinet", tenantId, year] });
    void qc.invalidateQueries({ queryKey: ["hiv-evidence", tenantId] });
  };

  const evalMut = useMutation({
    mutationFn: (vars: { itemCode: string; status: HivEvalStatus | null; comment: string }) =>
      hivDossierApi.patchEvaluation(year, vars.itemCode, { status: vars.status, comment: vars.comment }),
    onSuccess: () => {
      invalidateCabinet();
      onSuccessMsg("Đã lưu đánh giá mục hồ sơ HIV.");
    },
  });

  const createEvMut = useMutation({
    mutationFn: (payload: Record<string, unknown>) => hivDossierApi.createEvidence(payload),
    onSuccess: () => {
      invalidateCabinet();
      onSuccessMsg("Đã thêm hồ sơ minh chứng HIV.");
    },
  });

  const patchEvMut = useMutation({
    mutationFn: (vars: { id: string; payload: Record<string, unknown> }) =>
      hivDossierApi.patchEvidence(vars.id, vars.payload),
    onSuccess: () => {
      invalidateCabinet();
      onSuccessMsg("Đã cập nhật hồ sơ minh chứng HIV.");
    },
  });

  const inheritMut = useMutation({
    mutationFn: () => hivDossierApi.inheritMultiYear(year),
    onSuccess: (res) => {
      invalidateCabinet();
      onSuccessMsg(
        `Đã kế thừa ${res.inherited_multi_year} minh chứng đa năm (0 bản sao S3). Còn ${res.annual_items_to_refresh} mục định kỳ hằng năm cần cập nhật.`,
      );
    },
  });

  const lockMut = useMutation({
    mutationFn: () => hivDossierApi.lockCabinet(year),
    onSuccess: (cab) => {
      invalidateCabinet();
      onSuccessMsg(`Đã chốt khóa bất biến Tủ HIV năm ${year} (SHA-256: ${cab.integrity_hash?.slice(0, 12) ?? ""}…).`);
    },
  });

  const reopenMut = useMutation({
    mutationFn: (reason: string) => hivDossierApi.reopenCabinet(year, reason),
    onSuccess: () => {
      invalidateCabinet();
      onSuccessMsg(`Đã mở lại Tủ hồ sơ HIV năm ${year} và ghi nhật ký kiểm toán.`);
    },
  });

  const verifyMut = useMutation({
    mutationFn: () => hivDossierApi.verifyCabinet(year),
    onSuccess: (res) => {
      onSuccessMsg(
        res.verified
          ? `Xác minh SHA-256 HỢP LỆ: ${res.stored_hash?.slice(0, 16) ?? ""}…`
          : res.reason ?? "Chữ ký toàn vẹn không khớp hoặc tủ chưa khóa.",
      );
    },
  });

  const createPanelMut = useMutation({
    mutationFn: (payload: Record<string, unknown>) => hivDossierApi.createStrategyPanel(payload),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["hiv-strategy-panels", tenantId] });
      onSuccessMsg("Đã lưu phác đồ Chiến lược III (SP1–SP2–SP3).");
    },
  });

  const patchPanelMut = useMutation({
    mutationFn: (vars: { id: string; payload: Record<string, unknown> }) =>
      hivDossierApi.patchStrategyPanel(vars.id, vars.payload),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["hiv-strategy-panels", tenantId] });
      onSuccessMsg("Đã cập nhật trạng thái phác đồ Chiến lược III.");
    },
  });

  const createBoxMut = useMutation({
    mutationFn: (payload: Record<string, unknown>) => hivDossierApi.createStorageBox(payload),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["hiv-storage-boxes", tenantId] });
      onSuccessMsg("Đã tạo hộp lưu mẫu -20°C (HIVBM005).");
    },
  });

  const patchBoxMut = useMutation({
    mutationFn: (vars: { id: string; status?: string; slots_json?: HivStorageSlot[] }) =>
      hivDossierApi.patchStorageBox(vars.id, { status: vars.status, slots_json: vars.slots_json }),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["hiv-storage-boxes", tenantId] });
      onSuccessMsg("Đã cập nhật sơ đồ vị trí hộp lưu mẫu -20°C.");
    },
  });

  const createLogMut = useMutation({
    mutationFn: (payload: Record<string, unknown>) => hivDossierApi.createSpecimenLog(payload),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["hiv-specimen-logs", tenantId] });
      onSuccessMsg("Đã ghi nhật ký ẩn danh (Zero-PII).");
    },
  });

  const exportXlsxMut = useMutation({ mutationFn: () => hivDossierApi.exportXlsx(year) });
  const exportZipMut = useMutation({ mutationFn: () => hivDossierApi.exportZip(year) });
  const exportDocxMut = useMutation({ mutationFn: (code: string) => hivDossierApi.exportTemplateDocx(code) });

  return {
    evalMut,
    createEvMut,
    patchEvMut,
    inheritMut,
    lockMut,
    reopenMut,
    verifyMut,
    createPanelMut,
    patchPanelMut,
    createBoxMut,
    patchBoxMut,
    createLogMut,
    exportXlsxMut,
    exportZipMut,
    exportDocxMut,
  };
}
