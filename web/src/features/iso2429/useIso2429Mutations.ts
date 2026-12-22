import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ApiError } from "@/lib/api";
import { iso2429Api } from "./api";
import type { EvidencePatchPayload } from "./types";

export interface Iso2429Notice {
  kind: "ok" | "err";
  text: string;
}

export function useIso2429Mutations(
  tenantId: string,
  year: number,
  setNotice: (notice: Iso2429Notice | null) => void,
  onEvaluationSaved: () => void,
) {
  const qc = useQueryClient();
  const showErr = (e: unknown) =>
    setNotice({ kind: "err", text: e instanceof ApiError ? e.detail : "Thao tác không thành công." });
  const invalidateAll = () => void qc.invalidateQueries({ queryKey: ["iso2429", tenantId] });

  const patchEvalMut = useMutation({
    mutationFn: ({ id, payload }: { id: string; payload: Parameters<typeof iso2429Api.patchEvaluation>[1] }) =>
      iso2429Api.patchEvaluation(id, payload),
    onSuccess: () => {
      onEvaluationSaved();
      setNotice({ kind: "ok", text: "Đã lưu đánh giá tiêu chí." });
      invalidateAll();
    },
    onError: showErr,
  });

  const createEvMut = useMutation({
    mutationFn: iso2429Api.createEvidence,
    onSuccess: () => {
      setNotice({ kind: "ok", text: "Đã thêm hồ sơ minh chứng." });
      invalidateAll();
    },
    onError: showErr,
  });

  const patchEvMut = useMutation({
    mutationFn: ({ id, payload }: { id: string; payload: EvidencePatchPayload }) =>
      iso2429Api.patchEvidence(id, payload),
    onSuccess: (_res, vars) => {
      const msg =
        vars.payload.status === "ARCHIVED"
          ? "Đã xóa minh chứng khỏi tiêu chí."
          : vars.payload.status === "SUPERSEDED"
            ? "Đã chuyển trạng thái sang Đã thay thế."
            : vars.payload.status === "ACTIVE"
              ? "Đã khôi phục trạng thái Đang hiệu lực."
              : "Đã cập nhật hồ sơ minh chứng.";
      setNotice({ kind: "ok", text: msg });
      invalidateAll();
    },
    onError: showErr,
  });

  const supersedeEvMut = useMutation({
    mutationFn: iso2429Api.supersedeEvidence,
    onSuccess: () => {
      setNotice({ kind: "ok", text: "Đã đánh dấu bản cũ là Đã thay thế." });
      invalidateAll();
    },
    onError: showErr,
  });

  const inheritMut = useMutation({
    mutationFn: () => iso2429Api.inheritMultiYear(year),
    onSuccess: (res) => {
      setNotice({
        kind: "ok",
        text: `Kế thừa ${res.inherited} hồ sơ đa năm, tạo ${res.annual_missing} mục năm mới (0 tệp S3 nhân bản).`,
      });
      invalidateAll();
    },
    onError: showErr,
  });

  const lockMut = useMutation({
    mutationFn: () => iso2429Api.lockCabinet(year),
    onSuccess: (res) => {
      setNotice({ kind: "ok", text: `Đã khóa bất biến Tủ năm ${year}. SHA-256: ${res.integrity_hash.slice(0, 16)}…` });
      invalidateAll();
    },
    onError: showErr,
  });

  const verifyMut = useMutation({
    mutationFn: () => iso2429Api.verifyCabinet(year),
    onSuccess: (res) => {
      setNotice({
        kind: res.status === "VALID" ? "ok" : "err",
        text:
          res.status === "VALID"
            ? "Xác minh toàn vẹn SHA-256: HỢP LỆ (VALID)."
            : `Cảnh báo toàn vẹn: ${res.status}`,
      });
    },
    onError: showErr,
  });

  const reopenMut = useMutation({
    mutationFn: (reason: string) => iso2429Api.reopenCabinet(year, reason),
    onSuccess: () => {
      setNotice({ kind: "ok", text: `Đã mở khóa Tủ năm ${year}.` });
      invalidateAll();
    },
    onError: showErr,
  });

  const exportXlsxMut = useMutation({ mutationFn: () => iso2429Api.exportXlsx(year), onError: showErr });
  const exportZipMut = useMutation({ mutationFn: () => iso2429Api.exportZip(year), onError: showErr });
  const importXlsxMut = useMutation({
    mutationFn: (file: File) => iso2429Api.importXlsx(year, file),
    onSuccess: (res) => {
      setNotice({
        kind: "ok",
        text: `Đã nhập Excel 16 sheet (${res.updated_count} tiêu chí · ${res.score.earned.toFixed(1)}/${res.score.applied_max.toFixed(0)} điểm).`,
      });
      invalidateAll();
    },
    onError: showErr,
  });

  const anyBusy =
    inheritMut.isPending ||
    lockMut.isPending ||
    verifyMut.isPending ||
    reopenMut.isPending ||
    exportXlsxMut.isPending ||
    exportZipMut.isPending ||
    importXlsxMut.isPending;

  return {
    patchEvalMut,
    createEvMut,
    patchEvMut,
    supersedeEvMut,
    inheritMut,
    lockMut,
    verifyMut,
    reopenMut,
    exportXlsxMut,
    exportZipMut,
    importXlsxMut,
    anyBusy,
  };
}
