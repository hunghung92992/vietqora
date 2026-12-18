import * as React from "react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import type { DossierDetailDto } from "../types";
import { formatValidationError } from "../utils";
import type { LifecycleAction } from "./DossierBar";

export interface LifecycleDialogsProps {
  openAction: LifecycleAction | null;
  dossier: DossierDetailDto | null;
  busy: boolean;
  error: unknown;
  onClose: () => void;
  onConfirm: (payload: {
    action: LifecycleAction;
    overall_verdict?: string;
    notes?: string;
    reason?: string;
  }) => void;
}

export function LifecycleDialogs({
  openAction,
  dossier,
  busy,
  error,
  onClose,
  onConfirm,
}: LifecycleDialogsProps) {
  const [verdict, setVerdict] = React.useState("");
  const [text, setText] = React.useState("");
  const [localError, setLocalError] = React.useState<string | null>(null);
  const initKeyRef = React.useRef<string | null>(null);

  React.useEffect(() => {
    if (!openAction) {
      initKeyRef.current = null;
      return;
    }
    const key = `${openAction}:${dossier?.id ?? ""}`;
    if (initKeyRef.current === key) return;
    initKeyRef.current = key;
    setLocalError(null);
    const hasFailOrCond = Boolean(
      dossier?.studies.some((s) => s.verdict === "FAIL" || s.verdict === "CONDITIONAL"),
    );
    const initialVerdict =
      dossier?.overall_verdict === "PASS" && hasFailOrCond ? "" : (dossier?.overall_verdict ?? "");
    setVerdict(initialVerdict);
    setText(openAction === "approve" || openAction === "lock" ? (dossier?.notes ?? "") : "");
  }, [openAction, dossier]);

  if (!openAction || !dossier) return null;

  const isReasonRequired = openAction === "reject" || openAction === "reopen";
  const isDestructive = openAction === "reject" || openAction === "reopen";

  const copy: Record<
    LifecycleAction,
    { title: string; description: string; confirmLabel: string; fieldLabel: string }
  > = {
    approve: {
      title: `Phê duyệt hồ sơ ${dossier.dossier_code}?`,
      description:
        "Hồ sơ sẽ chuyển sang trạng thái Đã phê duyệt và sẵn sàng chốt khóa SHA-256.",
      confirmLabel: "Phê duyệt hồ sơ",
      fieldLabel: "Ghi chú phê duyệt (bắt buộc nếu kết luận Có điều kiện)",
    },
    reject: {
      title: `Từ chối hồ sơ ${dossier.dossier_code}?`,
      description:
        "Hồ sơ sẽ chuyển sang trạng thái Từ chối (Không đạt) và khóa chỉnh sửa.",
      confirmLabel: "Xác nhận từ chối",
      fieldLabel: "Lý do từ chối (bắt buộc)",
    },
    lock: {
      title: `Chốt khóa SHA-256 hồ sơ ${dossier.dossier_code}?`,
      description:
        "Hồ sơ sẽ niêm phong bất biến bằng mã SHA-256. Nếu có liên kết Lô Kho FEFO, hệ thống tự động chuyển Lô sang Đã nghiệm thu (Đạt) hoặc Đang cách ly + tạo phiếu SKPH (Không đạt).",
      confirmLabel: "Chốt & Ký duyệt",
      fieldLabel: "Ghi chú niêm phong (bắt buộc nếu kết luận Có điều kiện)",
    },
    reopen: {
      title: `Mở khóa ngược hồ sơ ${dossier.dossier_code}?`,
      description:
        "Hồ sơ sẽ quay về trạng thái Chờ soát xét. Lý do mở khóa phải khác lần trước và được ghi nhận kiểm toán rủi ro cao.",
      confirmLabel: "Mở khóa hồ sơ",
      fieldLabel: "Lý do mở khóa (bắt buộc)",
    },
  };

  const meta = copy[openAction];
  const anyFail = dossier.studies.some((s) => s.verdict === "FAIL");
  const anyCond = dossier.studies.some((s) => s.verdict === "CONDITIONAL");

  const handleConfirm = () => {
    const trimmed = text.trim();
    if (isReasonRequired && !trimmed) {
      setLocalError("Vui lòng nhập lý do bắt buộc trước khi xác nhận.");
      return;
    }
    if ((openAction === "approve" || openAction === "lock") && verdict === "CONDITIONAL" && !trimmed) {
      setLocalError("Kết luận Có điều kiện bắt buộc kèm ghi chú giải trình.");
      return;
    }
    if ((openAction === "approve" || openAction === "lock") && !verdict && anyCond && !anyFail && !trimmed) {
      setLocalError("Hồ sơ có chuẩn ở mức Có điều kiện — vui lòng nhập ghi chú giải trình.");
      return;
    }
    setLocalError(null);
    onConfirm({
      action: openAction,
      overall_verdict: verdict || undefined,
      notes: openAction === "approve" || openAction === "lock" ? trimmed || undefined : undefined,
      reason: isReasonRequired ? trimmed : undefined,
    });
  };

  return (
    <ConfirmDialog
      open={Boolean(openAction)}
      onClose={onClose}
      onConfirm={handleConfirm}
      busy={busy}
      destructive={isDestructive}
      focusCancel={isDestructive || openAction === "lock"}
      title={meta.title}
      description={meta.description}
      confirmLabel={meta.confirmLabel}
    >
      <div className="space-y-3">
        {openAction === "approve" || openAction === "lock" ? (
          <div className="space-y-1.5">
            <Label htmlFor="lifecycle-verdict">Kết luận tổng thể</Label>
            <Select
              id="lifecycle-verdict"
              value={verdict}
              onChange={(e) => setVerdict(e.target.value)}
            >
              <option value="">Tự động tổng hợp theo các chuẩn</option>
              <option value="PASS" disabled={anyFail || anyCond}>
                Đạt
              </option>
              <option value="CONDITIONAL">Có điều kiện</option>
              <option value="FAIL">Không đạt</option>
            </Select>
          </div>
        ) : null}

        <div className="space-y-1.5">
          <Label htmlFor="lifecycle-reason">{meta.fieldLabel}</Label>
          <Textarea
            id="lifecycle-reason"
            required={isReasonRequired}
            rows={3}
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              setLocalError(null);
            }}
            placeholder="Nhập nội dung ngắn gọn, không chứa thông tin định danh bệnh nhân."
            aria-invalid={localError ? "true" : "false"}
            aria-describedby={localError ? "lifecycle-dialog-error" : undefined}
          />
        </div>

        {localError ? (
          <Alert id="lifecycle-dialog-error" variant="destructive" role="alert">
            <AlertDescription>{localError}</AlertDescription>
          </Alert>
        ) : null}
        {error ? (
          <Alert variant="destructive" role="alert">
            <AlertDescription>{formatValidationError(error)}</AlertDescription>
          </Alert>
        ) : null}
      </div>
    </ConfirmDialog>
  );
}
