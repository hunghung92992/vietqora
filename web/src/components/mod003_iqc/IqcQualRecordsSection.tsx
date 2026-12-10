import * as React from "react";
import { Link } from "react-router-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  ClipboardCheck,
  Download,
  Edit3,
  ExternalLink,
  Eye,
  FileWarning,
  Loader2,
  Lock,
  Plus,
  RefreshCw,
  ShieldCheck,
  Trash2,
} from "lucide-react";

import {
  formatDateTimeVn,
  formatDateVn,
  shiftIsoDate,
} from "@/components/mod003_iqc/constants";
import {
  IQC_DEPARTMENT_OPTIONS,
  QUAL_APPROVAL_META,
  QUAL_CONCLUSION_META,
  QUAL_CONTROL_TYPE_LABELS,
  QUAL_LINE_C_LABELS,
  QUAL_LINE_T_LABELS,
  extractApiErrorMessage,
  formatDepartmentLabel,
  isQualReadingForcedFail,
  useVietnamToday,
} from "@/components/mod003_iqc/pkg2-constants";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ModalDialog } from "@/components/ui/modal-dialog";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { apiClient } from "@/lib/api";
import type {
  CreateQualitativeRequest,
  QualApprovalStatus,
  QualConclusion,
  QualControlLineC,
  QualControlType,
  QualReadingInput,
  QualRecordSummaryDto,
  QualTestLineT,
  UpdateQualitativeRequest,
} from "@/lib/types";
import { cn } from "@/lib/utils";

export interface IqcQualRecordsSectionProps {
  isViewer: boolean;
  canWrite: boolean;
  canManageIqc: boolean;
  hasCapaModule: boolean;
  equipmentOptions: { id: string; name: string }[];
  testOptions: { id: string; code: string; name: string }[];
}

interface ReadingDraft {
  uid: string;
  control_type: QualControlType;
  control_code: string;
  control_line_c: QualControlLineC;
  test_line_t: QualTestLineT;
  observed_result: string;
  expected_result: string;
  is_pass: boolean;
  notes: string;
}

interface QualFormState {
  performed_date: string;
  department: string;
  equipment_id: string;
  test_id: string;
  reagent_name: string;
  reagent_lot: string;
  reagent_expiry_date: string;
  control_source: string;
  negative_aliquot_tube_id: string;
  negative_control_code: string;
  positive_aliquot_tube_id: string;
  positive_control_code: string;
  notes: string;
  readings: ReadingDraft[];
}

function makeUid(): string {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

function defaultReadings(): ReadingDraft[] {
  return [
    {
      uid: makeUid(),
      control_type: "NEGATIVE",
      control_code: "",
      control_line_c: "PRESENT",
      test_line_t: "NEGATIVE",
      observed_result: "Âm tính",
      expected_result: "Âm tính",
      is_pass: true,
      notes: "",
    },
    {
      uid: makeUid(),
      control_type: "POSITIVE",
      control_code: "",
      control_line_c: "PRESENT",
      test_line_t: "POSITIVE",
      observed_result: "Dương tính",
      expected_result: "Dương tính",
      is_pass: true,
      notes: "",
    },
  ];
}

function defaultQualForm(today: string): QualFormState {
  return {
    performed_date: today,
    department: "MICROBIOLOGY",
    equipment_id: "",
    test_id: "",
    reagent_name: "",
    reagent_lot: "",
    reagent_expiry_date: shiftIsoDate(today, 180),
    control_source: "",
    negative_aliquot_tube_id: "",
    negative_control_code: "",
    positive_aliquot_tube_id: "",
    positive_control_code: "",
    notes: "",
    readings: defaultReadings(),
  };
}

export function IqcQualRecordsSection({
  isViewer,
  canWrite,
  canManageIqc,
  hasCapaModule,
  equipmentOptions,
  testOptions,
}: IqcQualRecordsSectionProps) {
  const queryClient = useQueryClient();
  const baseId = React.useId();
  const todayVn = useVietnamToday();

  // --- Bộ lọc danh sách phiếu ---
  const [fromDate, setFromDate] = React.useState<string>(() =>
    shiftIsoDate(todayVn, -30),
  );
  const [toDate, setToDate] = React.useState<string>(todayVn);
  const [departmentFilter, setDepartmentFilter] = React.useState<string>("");
  const [reagentSearch, setReagentSearch] = React.useState<string>("");
  const [conclusionFilter, setConclusionFilter] = React.useState<
    QualConclusion | ""
  >("");
  const [approvalFilter, setApprovalFilter] = React.useState<
    QualApprovalStatus | ""
  >("");

  const [feedback, setFeedback] = React.useState<{
    tone: "success" | "destructive";
    message: string;
  } | null>(null);
  const [exportingRecordId, setExportingRecordId] = React.useState<
    string | null
  >(null);
  const exportInFlightRef = React.useRef(false);

  const handleExportRecordDocx = React.useCallback(
    async (rec: QualRecordSummaryDto) => {
      if (exportInFlightRef.current) return;
      exportInFlightRef.current = true;
      setFeedback(null);
      setExportingRecordId(rec.id);
      try {
        const res = await apiClient.exportIqcQualitativeLogDocx({
          record_id: rec.id,
        });
        setFeedback({
          tone: "success",
          message: `Đã tải phiếu định tính ${res.filename}.`,
        });
      } catch (err) {
        setFeedback({
          tone: "destructive",
          message: extractApiErrorMessage(
            err,
            "Không thể xuất phiếu định tính (.docx).",
          ),
        });
      } finally {
        exportInFlightRef.current = false;
        setExportingRecordId(null);
      }
    },
    [],
  );

  // --- Drawer Tạo / Sửa phiếu ---
  const [formDrawerOpen, setFormDrawerOpen] = React.useState(false);
  const [editingRecord, setEditingRecord] =
    React.useState<QualRecordSummaryDto | null>(null);
  const [loadingEditRecordId, setLoadingEditRecordId] = React.useState<
    string | null
  >(null);
  const editReqSeqRef = React.useRef(0);
  const [form, setForm] = React.useState<QualFormState>(() =>
    defaultQualForm(todayVn),
  );
  const [formError, setFormError] = React.useState<string | null>(null);

  // --- Drawer Xem chi tiết phiếu ---
  const [detailId, setDetailId] = React.useState<string | null>(null);

  // --- Dialog Ký duyệt phiếu ---
  const [approveTarget, setApproveTarget] =
    React.useState<QualRecordSummaryDto | null>(null);
  const [reviewNote, setReviewNote] = React.useState("");

  // --- Dialog Mở / Liên kết SKPH ---
  const [capaTarget, setCapaTarget] =
    React.useState<QualRecordSummaryDto | null>(null);
  const [capaMode, setCapaMode] = React.useState<"create" | "link">("create");
  const [capaDescription, setCapaDescription] = React.useState("");
  const [selectedCapaTicketId, setSelectedCapaTicketId] = React.useState("");

  // Queries
  const recordsQuery = useQuery({
    queryKey: [
      "iqc-qual-records",
      fromDate,
      toDate,
      departmentFilter,
      conclusionFilter,
      approvalFilter,
    ],
    queryFn: () =>
      apiClient.listIqcQualitative({
        from: fromDate || undefined,
        to: toDate || undefined,
        department: departmentFilter || undefined,
        conclusion: conclusionFilter || undefined,
        approval_status: approvalFilter || undefined,
        limit: 100,
      }),
    enabled: !fromDate || !toDate || fromDate <= toDate,
  });

  // Kiểm tra các kỳ tháng đã LOCKED để chủ động khóa nút sửa/duyệt/SKPH trên UI
  const lockedMonthsQuery = useQuery({
    queryKey: ["iqc-qual-locked-months"],
    queryFn: () => apiClient.listIqcMonthLocks({ status: "LOCKED", limit: 200 }),
    staleTime: 30_000,
  });

  const lockedPeriodSet = React.useMemo(() => {
    const set = new Set<string>();
    for (const m of lockedMonthsQuery.data?.items ?? []) {
      if (m.status === "LOCKED") {
        set.add(`${m.department}::${m.period_ym}`);
      }
    }
    return set;
  }, [lockedMonthsQuery.data]);

  const isRecordMonthLocked = React.useCallback(
    (rec: Pick<QualRecordSummaryDto, "department" | "performed_date">) => {
      const ym = rec.performed_date.slice(0, 7);
      return lockedPeriodSet.has(`${rec.department}::${ym}`);
    },
    [lockedPeriodSet],
  );

  // Tải kho ống AVAILABLE còn hạn khi mở form tạo/sửa phiếu
  const usableTubesQuery = useQuery({
    queryKey: ["iqc-qual-usable-tubes"],
    queryFn: () =>
      apiClient.listIqcAliquotTubes({ only_usable: true, limit: 500 }),
    enabled: formDrawerOpen,
  });

  const detailQuery = useQuery({
    queryKey: ["iqc-qual-detail", detailId],
    queryFn: () => apiClient.getIqcQualitative(detailId!),
    enabled: Boolean(detailId),
  });

  const iqcCapaListQuery = useQuery({
    queryKey: ["iqc-qual-capa-options"],
    queryFn: () => apiClient.listCapaIncidents({ source_type: "IQC" }),
    enabled: Boolean(capaTarget) && capaMode === "link" && hasCapaModule,
  });

  const usableNegTubes = React.useMemo(
    () =>
      (usableTubesQuery.data?.items ?? []).filter(
        (t) => t.control_type === "NEGATIVE",
      ),
    [usableTubesQuery.data],
  );

  const usablePosTubes = React.useMemo(
    () =>
      (usableTubesQuery.data?.items ?? []).filter(
        (t) => t.control_type === "POSITIVE",
      ),
    [usableTubesQuery.data],
  );

  // Lọc theo sinh phẩm / mã phiếu phía client (backend ListQualitativeQuery bật deny_unknown_fields)
  const filteredRecords = React.useMemo(() => {
    const items = recordsQuery.data?.items ?? [];
    const q = reagentSearch.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (r) =>
        r.reagent_name.toLowerCase().includes(q) ||
        r.reagent_lot.toLowerCase().includes(q) ||
        r.record_code.toLowerCase().includes(q) ||
        (r.negative_control_code ?? "").toLowerCase().includes(q) ||
        (r.positive_control_code ?? "").toLowerCase().includes(q),
    );
  }, [recordsQuery.data, reagentSearch]);

  const derivedConclusion: QualConclusion = React.useMemo(() => {
    if (form.readings.length === 0) return "FAIL";
    return form.readings.every(
      (r) => !isQualReadingForcedFail(r.control_line_c, r.test_line_t) && r.is_pass,
    )
      ? "PASS"
      : "FAIL";
  }, [form.readings]);

  const invalidateQualQueries = () => {
    void queryClient.invalidateQueries({ queryKey: ["iqc-qual-records"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-qual-detail"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-qual-usable-tubes"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-qual-capa-options"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-aliquot-tubes"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-aliquot-batches"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-aliquot-batch-detail"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-month-preview"] });
  };

  // Mutations
  const saveRecordMutation = useMutation({
    mutationFn: async () => {
      if (!form.reagent_name.trim() || !form.reagent_lot.trim()) {
        throw new Error("Vui lòng nhập Tên sinh phẩm và Số lô sinh phẩm.");
      }
      if (!form.reagent_expiry_date) {
        throw new Error("Vui lòng chọn Hạn sử dụng sinh phẩm.");
      }
      if (!form.control_source.trim()) {
        throw new Error("Vui lòng mô tả nguồn mẫu đối chứng (không nhập thông tin bệnh nhân).");
      }
      if (form.readings.length === 0) {
        throw new Error("Phiếu định tính cần tối thiểu 1 dòng đọc Vạch C/T.");
      }

      const readings: QualReadingInput[] = form.readings.map((r, idx) => {
        if (!r.observed_result.trim()) {
          throw new Error(`Dòng đọc #${idx + 1} cần nhập Kết quả quan sát.`);
        }
        const forcedFail = isQualReadingForcedFail(
          r.control_line_c,
          r.test_line_t,
        );
        return {
          line_order: idx + 1,
          control_type: r.control_type,
          control_code: r.control_code.trim() || undefined,
          control_line_c: r.control_line_c,
          test_line_t: r.test_line_t,
          observed_result: r.observed_result.trim(),
          expected_result: r.expected_result.trim() || undefined,
          is_pass: forcedFail ? false : r.is_pass,
          notes: r.notes.trim() || undefined,
        };
      });

      const computedConclusion: QualConclusion = readings.every((r) => r.is_pass)
        ? "PASS"
        : "FAIL";

      if (editingRecord) {
        const negLocked = Boolean(editingRecord.negative_aliquot_tube_id);
        const posLocked = Boolean(editingRecord.positive_aliquot_tube_id);
        const payload: UpdateQualitativeRequest = {
          reagent_name: form.reagent_name.trim(),
          reagent_lot: form.reagent_lot.trim(),
          reagent_expiry_date: form.reagent_expiry_date,
          control_source: form.control_source.trim(),
          negative_aliquot_tube_id:
            !negLocked && form.negative_aliquot_tube_id
              ? form.negative_aliquot_tube_id
              : undefined,
          negative_control_code: !negLocked
            ? form.negative_control_code.trim() || undefined
            : undefined,
          positive_aliquot_tube_id:
            !posLocked && form.positive_aliquot_tube_id
              ? form.positive_aliquot_tube_id
              : undefined,
          positive_control_code: !posLocked
            ? form.positive_control_code.trim() || undefined
            : undefined,
          conclusion: computedConclusion,
          notes: form.notes.trim() || undefined,
          readings,
        };
        return apiClient.updateIqcQualitative(editingRecord.id, payload);
      }

      if (!form.performed_date || form.performed_date > todayVn) {
        throw new Error("Ngày thực hiện phải hợp lệ và không ở tương lai.");
      }

      const payload: CreateQualitativeRequest = {
        performed_date: form.performed_date,
        department: form.department || "GENERAL",
        equipment_id: form.equipment_id || undefined,
        test_id: form.test_id || undefined,
        reagent_name: form.reagent_name.trim(),
        reagent_lot: form.reagent_lot.trim(),
        reagent_expiry_date: form.reagent_expiry_date,
        control_source: form.control_source.trim(),
        negative_aliquot_tube_id: form.negative_aliquot_tube_id || undefined,
        negative_control_code: form.negative_aliquot_tube_id
          ? undefined
          : form.negative_control_code.trim() || undefined,
        positive_aliquot_tube_id: form.positive_aliquot_tube_id || undefined,
        positive_control_code: form.positive_aliquot_tube_id
          ? undefined
          : form.positive_control_code.trim() || undefined,
        conclusion: computedConclusion,
        notes: form.notes.trim() || undefined,
        readings,
      };
      return apiClient.createIqcQualitative(payload);
    },
    onSuccess: (res) => {
      setFormDrawerOpen(false);
      setEditingRecord(null);
      setFormError(null);
      setFeedback({
        tone: "success",
        message: editingRecord
          ? `Đã cập nhật phiếu định tính ${res.record.record_code} (${QUAL_CONCLUSION_META[res.record.conclusion].label}).`
          : `Đã ghi nhận phiếu định tính ${res.record.record_code} (${QUAL_CONCLUSION_META[res.record.conclusion].label}).`,
      });
      invalidateQualQueries();
    },
    onError: (err) => {
      setFormError(
        extractApiErrorMessage(err, "Không thể lưu phiếu đánh giá IQC định tính."),
      );
    },
  });

  const approveMutation = useMutation({
    mutationFn: () => {
      if (!approveTarget) throw new Error("Thiếu phiếu cần duyệt.");
      return apiClient.approveIqcQualitative(approveTarget.id, {
        review_note: reviewNote.trim() || undefined,
      });
    },
    onSuccess: (res) => {
      setApproveTarget(null);
      setReviewNote("");
      setFeedback({
        tone: "success",
        message: `Đã ký duyệt phiếu ${res.record.record_code}. Phiếu đã chuyển sang trạng thái khóa chỉnh sửa bất biến.`,
      });
      invalidateQualQueries();
    },
  });

  const capaMutation = useMutation({
    mutationFn: () => {
      if (!capaTarget) throw new Error("Thiếu phiếu cần mở/liên kết SKPH.");
      if (capaMode === "link") {
        if (!selectedCapaTicketId) {
          throw new Error("Vui lòng chọn một phiếu SKPH nguồn IQC.");
        }
        return apiClient.linkCapaFromIqcQualitative(capaTarget.id, {
          capa_ticket_id: selectedCapaTicketId,
        });
      }
      return apiClient.linkCapaFromIqcQualitative(capaTarget.id, {
        description: capaDescription.trim() || undefined,
      });
    },
    onSuccess: (res) => {
      setCapaTarget(null);
      setCapaDescription("");
      setSelectedCapaTicketId("");
      setFeedback({
        tone: "success",
        message: res.created
          ? `Đã tạo mới và liên kết phiếu SKPH ${res.ticket_code} sang phân hệ /capa.`
          : `Đã liên kết phiếu SKPH ${res.ticket_code}.`,
      });
      invalidateQualQueries();
    },
  });

  const closeQualFormDrawer = () => {
    editReqSeqRef.current += 1;
    setLoadingEditRecordId(null);
    setFormDrawerOpen(false);
    setEditingRecord(null);
    setFormError(null);
  };

  const closeApproveDialog = () => {
    approveMutation.reset();
    setApproveTarget(null);
  };

  const closeCapaDialog = () => {
    capaMutation.reset();
    setCapaTarget(null);
  };

  const openCreateDrawer = () => {
    editReqSeqRef.current += 1;
    setLoadingEditRecordId(null);
    setEditingRecord(null);
    setForm(defaultQualForm(todayVn));
    setFormError(null);
    setFormDrawerOpen(true);
  };

  const openEditDrawer = async (rec: QualRecordSummaryDto) => {
    const reqSeq = ++editReqSeqRef.current;
    setLoadingEditRecordId(rec.id);
    setFormError(null);
    try {
      const detail = await apiClient.getIqcQualitative(rec.id);
      if (reqSeq !== editReqSeqRef.current) return;
      const r = detail.record;
      if (r.approval_status !== "DRAFT" || isRecordMonthLocked(r)) {
        setFeedback({
          tone: "destructive",
          message:
            r.approval_status !== "DRAFT"
              ? `Phiếu ${r.record_code} vừa được ký duyệt và đã khóa chỉnh sửa.`
              : `Kỳ tháng của phiếu ${r.record_code} đã chốt sổ nên không thể chỉnh sửa.`,
        });
        void queryClient.invalidateQueries({ queryKey: ["iqc-qual-records"] });
        return;
      }
      setEditingRecord(r);
      setForm({
        performed_date: r.performed_date,
        department: r.department,
        equipment_id: r.equipment_id ?? "",
        test_id: r.test_id ?? "",
        reagent_name: r.reagent_name,
        reagent_lot: r.reagent_lot,
        reagent_expiry_date: r.reagent_expiry_date,
        control_source: r.control_source,
        negative_aliquot_tube_id: r.negative_aliquot_tube_id ?? "",
        negative_control_code: r.negative_control_code ?? "",
        positive_aliquot_tube_id: r.positive_aliquot_tube_id ?? "",
        positive_control_code: r.positive_control_code ?? "",
        notes: r.notes ?? "",
        readings: detail.readings.map((rd) => ({
          uid: rd.id,
          control_type: rd.control_type,
          control_code: rd.control_code ?? "",
          control_line_c: rd.control_line_c,
          test_line_t: rd.test_line_t,
          observed_result: rd.observed_result,
          expected_result: rd.expected_result ?? "",
          is_pass: rd.is_pass,
          notes: rd.notes ?? "",
        })),
      });
      setFormDrawerOpen(true);
    } catch (err) {
      if (reqSeq !== editReqSeqRef.current) return;
      setFeedback({
        tone: "destructive",
        message: extractApiErrorMessage(err, "Không thể tải chi tiết phiếu định tính."),
      });
    } finally {
      if (reqSeq === editReqSeqRef.current) {
        setLoadingEditRecordId(null);
      }
    }
  };

  const handleSelectNegTube = (tubeId: string) => {
    const found = usableNegTubes.find((t) => t.id === tubeId);
    const code = found?.tube_code ?? "";
    setForm((prev) => {
      const prevCode = prev.negative_control_code;
      return {
        ...prev,
        negative_aliquot_tube_id: tubeId,
        negative_control_code: tubeId ? code : "",
        readings: prev.readings.map((rd) => {
          if (rd.control_type !== "NEGATIVE") return rd;
          if (tubeId) return { ...rd, control_code: code };
          if (prevCode && rd.control_code === prevCode) {
            return { ...rd, control_code: "" };
          }
          return rd;
        }),
      };
    });
  };

  const handleSelectPosTube = (tubeId: string) => {
    const found = usablePosTubes.find((t) => t.id === tubeId);
    const code = found?.tube_code ?? "";
    setForm((prev) => {
      const prevCode = prev.positive_control_code;
      return {
        ...prev,
        positive_aliquot_tube_id: tubeId,
        positive_control_code: tubeId ? code : "",
        readings: prev.readings.map((rd) => {
          if (rd.control_type !== "POSITIVE") return rd;
          if (tubeId) return { ...rd, control_code: code };
          if (prevCode && rd.control_code === prevCode) {
            return { ...rd, control_code: "" };
          }
          return rd;
        }),
      };
    });
  };

  const updateReading = (uid: string, patch: Partial<ReadingDraft>) => {
    setForm((prev) => ({
      ...prev,
      readings: prev.readings.map((rd) => {
        if (rd.uid !== uid) return rd;
        const next = { ...rd, ...patch };
        if (isQualReadingForcedFail(next.control_line_c, next.test_line_t)) {
          next.is_pass = false;
        }
        return next;
      }),
    }));
  };

  return (
    <div className="min-w-0 space-y-4">
      {feedback ? (
        <Alert variant={feedback.tone}>
          {feedback.tone === "success" ? (
            <CheckCircle2 className="size-4" aria-hidden="true" />
          ) : (
            <AlertCircle className="size-4" aria-hidden="true" />
          )}
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
            <span>{feedback.message}</span>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 px-2 text-xs"
              onClick={() => setFeedback(null)}
            >
              Đóng
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      <Card>
        <CardHeader className="border-b border-border pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5">
              <CardTitle className="flex items-center gap-2 text-base">
                <ClipboardCheck className="size-4 text-primary" aria-hidden="true" />
                Phiếu đánh giá IQC Định tính (Vạch C/T)
              </CardTitle>
              <CardDescription>
                Ghi nhận kết quả chứng Âm / chứng Dương theo Vạch C &amp; Vạch T, trừ kho
                tự động ống mẫu tách chiết sẵn dùng, ký duyệt khóa bất biến và mở/liên kết
                SKPH khi không đạt.
              </CardDescription>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => {
                  void recordsQuery.refetch();
                  void lockedMonthsQuery.refetch();
                }}
                disabled={recordsQuery.isFetching}
              >
                <RefreshCw
                  className={cn(
                    "size-3.5",
                    recordsQuery.isFetching && "animate-spin",
                  )}
                  aria-hidden="true"
                />
                <span>Làm mới</span>
              </Button>
              {canWrite && !isViewer ? (
                <Button type="button" size="sm" onClick={openCreateDrawer}>
                  <Plus className="size-4" aria-hidden="true" />
                  <span>Ghi nhận phiếu định tính</span>
                </Button>
              ) : null}
            </div>
          </div>
        </CardHeader>

        <CardContent className="space-y-4 p-4">
          {/* Bộ lọc */}
          <search aria-label="Bộ lọc phiếu đánh giá IQC định tính">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-6">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-q-from`} className="text-xs">
                  Từ ngày
                </Label>
                <Input
                  id={`${baseId}-q-from`}
                  type="date"
                  max={toDate || todayVn}
                  value={fromDate}
                  onChange={(e) => setFromDate(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-q-to`} className="text-xs">
                  Đến ngày
                </Label>
                <Input
                  id={`${baseId}-q-to`}
                  type="date"
                  min={fromDate || undefined}
                  max={todayVn}
                  value={toDate}
                  onChange={(e) => setToDate(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-q-reagent`} className="text-xs">
                  Tìm sinh phẩm / lô / mã phiếu
                </Label>
                <Input
                  id={`${baseId}-q-reagent`}
                  type="search"
                  value={reagentSearch}
                  onChange={(e) => setReagentSearch(e.target.value)}
                  placeholder="HBsAg, QL-2026…"
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-q-dept`} className="text-xs">
                  Khoa / Bộ phận
                </Label>
                <Select
                  id={`${baseId}-q-dept`}
                  value={departmentFilter}
                  onChange={(e) => setDepartmentFilter(e.target.value)}
                >
                  <option value="">Tất cả khoa</option>
                  {IQC_DEPARTMENT_OPTIONS.map((d) => (
                    <option key={d.value} value={d.value}>
                      {d.label}
                    </option>
                  ))}
                </Select>
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-q-conc`} className="text-xs">
                  Kết luận
                </Label>
                <Select
                  id={`${baseId}-q-conc`}
                  value={conclusionFilter}
                  onChange={(e) =>
                    setConclusionFilter(e.target.value as QualConclusion | "")
                  }
                >
                  <option value="">Tất cả</option>
                  <option value="PASS">Đạt (PASS)</option>
                  <option value="FAIL">Không đạt (FAIL)</option>
                </Select>
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-q-appr`} className="text-xs">
                  Trạng thái duyệt
                </Label>
                <Select
                  id={`${baseId}-q-appr`}
                  value={approvalFilter}
                  onChange={(e) =>
                    setApprovalFilter(e.target.value as QualApprovalStatus | "")
                  }
                >
                  <option value="">Tất cả</option>
                  <option value="DRAFT">Nháp (Chờ duyệt)</option>
                  <option value="APPROVED">Đã ký duyệt</option>
                </Select>
              </div>
            </div>
          </search>

          {fromDate && toDate && fromDate > toDate ? (
            <Alert variant="warning">
              <AlertTriangle className="size-4" aria-hidden="true" />
              <AlertDescription>
                Ngày bắt đầu không được lớn hơn ngày kết thúc.
              </AlertDescription>
            </Alert>
          ) : null}

          <div
            tabIndex={0}
            role="region"
            aria-label="Danh sách phiếu đánh giá IQC định tính"
            className="clinical-table-wrap max-h-[420px]"
          >
            <table className="clinical-table">
              <caption className="sr-only">
                Danh sách phiếu đánh giá nội kiểm định tính Vạch C/T, trạng thái duyệt và liên kết SKPH
              </caption>
              <thead>
                <tr>
                  <th scope="col">Mã phiếu &amp; Ngày</th>
                  <th scope="col">Sinh phẩm / Lô / HSD</th>
                  <th scope="col">Ống / Mã chứng Âm · Dương</th>
                  <th scope="col" className="num-col">
                    Dòng đọc
                  </th>
                  <th scope="col">Kết luận</th>
                  <th scope="col">Duyệt &amp; Khóa kỳ</th>
                  <th scope="col">SKPH / CAPA</th>
                  <th scope="col">Thao tác</th>
                </tr>
              </thead>
              <tbody>
                {recordsQuery.isError ? (
                  <tr>
                    <td colSpan={8} className="p-3">
                      <Alert variant="destructive">
                        <AlertCircle className="size-4" aria-hidden="true" />
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                          <span>
                            {extractApiErrorMessage(
                              recordsQuery.error,
                              "Không thể tải danh sách phiếu đánh giá IQC định tính.",
                            )}
                          </span>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={() => void recordsQuery.refetch()}
                          >
                            Thử lại
                          </Button>
                        </AlertDescription>
                      </Alert>
                    </td>
                  </tr>
                ) : recordsQuery.isLoading ? (
                  <tr>
                    <td colSpan={8} className="py-6 text-center text-muted-foreground">
                      <span className="inline-flex items-center gap-2">
                        <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                        Đang tải danh sách phiếu định tính…
                      </span>
                    </td>
                  </tr>
                ) : filteredRecords.length === 0 ? (
                  <tr>
                    <td colSpan={8} className="py-6 text-center text-muted-foreground">
                      Chưa có phiếu đánh giá IQC định tính nào khớp bộ lọc.
                    </td>
                  </tr>
                ) : (
                  filteredRecords.map((rec) => {
                    const monthLocked = isRecordMonthLocked(rec);
                    const isDraft = rec.approval_status === "DRAFT";
                    const canEditRec =
                      canWrite && !isViewer && isDraft && !monthLocked;
                    const canApproveRec =
                      canManageIqc && !isViewer && isDraft && !monthLocked;
                    const canOpenCapa =
                      canWrite &&
                      !isViewer &&
                      hasCapaModule &&
                      rec.conclusion === "FAIL" &&
                      !rec.capa_ticket_id &&
                      !monthLocked;

                    return (
                      <tr key={rec.id}>
                        <th scope="row" className="min-w-[155px]">
                          <div className="font-mono text-xs font-semibold text-foreground">
                            {rec.record_code}
                          </div>
                          <div className="text-[11px] text-muted-foreground tabular-nums">
                            {formatDateVn(rec.performed_date)} ·{" "}
                            {formatDepartmentLabel(rec.department)}
                          </div>
                        </th>
                        <td className="min-w-[175px] text-xs">
                          <div className="font-medium">{rec.reagent_name}</div>
                          <div className="text-[11px] text-muted-foreground">
                            Lô {rec.reagent_lot} · HSD{" "}
                            <span className="tabular-nums">
                              {formatDateVn(rec.reagent_expiry_date)}
                            </span>
                          </div>
                        </td>
                        <td className="text-xs font-mono">
                          <div>
                            <span className="text-muted-foreground">Âm:</span>{" "}
                            {rec.negative_control_code ?? "—"}
                          </div>
                          <div>
                            <span className="text-muted-foreground">Dương:</span>{" "}
                            {rec.positive_control_code ?? "—"}
                          </div>
                        </td>
                        <td className="num-col">{rec.readings_count}</td>
                        <td>
                          <Badge variant={QUAL_CONCLUSION_META[rec.conclusion].variant}>
                            {QUAL_CONCLUSION_META[rec.conclusion].label}
                          </Badge>
                        </td>
                        <td>
                          <div className="flex flex-wrap items-center gap-1">
                            <Badge
                              variant={
                                QUAL_APPROVAL_META[rec.approval_status].variant
                              }
                            >
                              {QUAL_APPROVAL_META[rec.approval_status].label}
                            </Badge>
                            {monthLocked ? (
                              <Badge variant="super" className="gap-1">
                                <Lock className="size-3" aria-hidden="true" />
                                Tháng khóa
                              </Badge>
                            ) : null}
                          </div>
                          {rec.reviewed_by_name ? (
                            <div className="mt-0.5 text-[11px] text-muted-foreground">
                              {rec.reviewed_by_name}
                            </div>
                          ) : null}
                        </td>
                        <td>
                          {rec.capa_ticket_code ? (
                            hasCapaModule && rec.capa_ticket_id ? (
                              <Link
                                to={`/capa?id=${encodeURIComponent(rec.capa_ticket_id)}`}
                                className="inline-flex items-center gap-1 text-xs font-semibold text-primary hover:underline"
                              >
                                <span>{rec.capa_ticket_code}</span>
                                <ExternalLink className="size-3" aria-hidden="true" />
                              </Link>
                            ) : (
                              <span className="font-mono text-xs font-semibold">
                                {rec.capa_ticket_code}
                              </span>
                            )
                          ) : canOpenCapa ? (
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              className="h-7 px-2 text-xs text-destructive hover:text-destructive"
                              onClick={() => {
                                capaMutation.reset();
                                setCapaTarget(rec);
                                setCapaMode("create");
                                setCapaDescription("");
                                setSelectedCapaTicketId("");
                              }}
                            >
                              <FileWarning className="size-3.5" aria-hidden="true" />
                              <span>Mở SKPH</span>
                            </Button>
                          ) : (
                            <span className="text-xs text-muted-foreground">—</span>
                          )}
                        </td>
                        <td>
                          <div className="flex flex-wrap items-center gap-1">
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              onClick={() => setDetailId(rec.id)}
                              aria-label={`Xem chi tiết phiếu ${rec.record_code}`}
                            >
                              <Eye className="size-3.5" aria-hidden="true" />
                              <span>Xem</span>
                            </Button>
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              disabled={exportingRecordId !== null}
                              onClick={() => void handleExportRecordDocx(rec)}
                              aria-label={`Xuất phiếu định tính ${rec.record_code} định dạng Word`}
                            >
                              {exportingRecordId === rec.id ? (
                                <>
                                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                                  <span>Đang tạo...</span>
                                </>
                              ) : (
                                <>
                                  <Download className="size-3.5" aria-hidden="true" />
                                  <span>Xuất .docx</span>
                                </>
                              )}
                            </Button>
                            {canEditRec ? (
                              <Button
                                type="button"
                                variant="ghost"
                                size="icon"
                                className="size-7"
                                disabled={loadingEditRecordId === rec.id}
                                onClick={() => void openEditDrawer(rec)}
                                aria-label={`Chỉnh sửa phiếu ${rec.record_code}`}
                              >
                                {loadingEditRecordId === rec.id ? (
                                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                                ) : (
                                  <Edit3 className="size-3.5" aria-hidden="true" />
                                )}
                              </Button>
                            ) : null}
                            {canApproveRec ? (
                              <Button
                                type="button"
                                variant="super"
                                size="sm"
                                className="h-7 px-2 text-xs"
                                onClick={() => {
                                  approveMutation.reset();
                                  setApproveTarget(rec);
                                  setReviewNote("");
                                }}
                                aria-label={`Ký duyệt phiếu ${rec.record_code}`}
                              >
                                <ShieldCheck className="size-3.5" aria-hidden="true" />
                                <span>Ký duyệt</span>
                              </Button>
                            ) : null}
                          </div>
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </CardContent>
      </Card>

      {/* ================================================================= */}
      {/* RIGHT DRAWER (720px) GHI NHẬN / SỬA PHIẾU ĐỊNH TÍNH VẠCH C/T      */}
      {/* ================================================================= */}
      {canWrite && !isViewer ? (
      <RightDrawer
        open={formDrawerOpen}
        onClose={closeQualFormDrawer}
        title={
          editingRecord
            ? `Chỉnh sửa phiếu ${editingRecord.record_code}`
            : "Ghi nhận phiếu đánh giá IQC Định tính (Vạch C/T)"
        }
        description="Chọn trực tiếp ống mẫu sẵn dùng từ kho tách chiết hoặc nhập mã thủ công; hệ thống tự suy ra kết luận PASS/FAIL theo quy tắc Vạch C/T."
        size="lg"
        preventClose={saveRecordMutation.isPending}
        badge={
          <Badge variant={QUAL_CONCLUSION_META[derivedConclusion].variant}>
            Dự kiến: {QUAL_CONCLUSION_META[derivedConclusion].label}
          </Badge>
        }
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={saveRecordMutation.isPending}
              onClick={closeQualFormDrawer}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              form={`${baseId}-qual-form`}
              size="sm"
              disabled={
                saveRecordMutation.isPending ||
                Boolean(editingRecord?.capa_ticket_id && derivedConclusion === "PASS")
              }
            >
              {saveRecordMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : null}
              <span>
                {editingRecord ? "Lưu thay đổi phiếu" : "Lưu phiếu định tính"}
              </span>
            </Button>
          </>
        }
      >
        <form
          id={`${baseId}-qual-form`}
          className="space-y-5"
          onSubmit={(e) => {
            e.preventDefault();
            if (saveRecordMutation.isPending) return;
            setFormError(null);
            saveRecordMutation.mutate();
          }}
        >
          {formError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>{formError}</AlertDescription>
            </Alert>
          ) : null}

          <Alert variant="warning">
            <AlertTriangle className="size-4" aria-hidden="true" />
            <AlertTitle>Bảo mật thông tin người bệnh</AlertTitle>
            <AlertDescription>
              Không nhập họ tên, ngày sinh, số CCCD, số điện thoại hay mã định danh bệnh
              nhân vào mô tả nguồn mẫu đối chứng hoặc ghi chú phiếu IQC.
            </AlertDescription>
          </Alert>

          {editingRecord?.capa_ticket_id && derivedConclusion === "PASS" ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                Phiếu đã liên kết SKPH ({editingRecord.capa_ticket_code}) — không thể đổi
                kết luận sang PASS.
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Thông tin sinh phẩm & nguồn mẫu */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div className="space-y-1">
              <Label htmlFor={`${baseId}-qf-date`} className="text-xs">
                Ngày thực hiện{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-qf-date`}
                type="date"
                required
                max={todayVn}
                disabled={Boolean(editingRecord)}
                value={form.performed_date}
                onChange={(e) =>
                  setForm((p) => ({ ...p, performed_date: e.target.value }))
                }
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-qf-dept`} className="text-xs">
                Khoa / Bộ phận
              </Label>
              <Select
                id={`${baseId}-qf-dept`}
                disabled={Boolean(editingRecord)}
                value={form.department}
                onChange={(e) =>
                  setForm((p) => ({ ...p, department: e.target.value }))
                }
              >
                {IQC_DEPARTMENT_OPTIONS.map((d) => (
                  <option key={d.value} value={d.value}>
                    {d.label}
                  </option>
                ))}
              </Select>
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-qf-exp`} className="text-xs">
                HSD sinh phẩm{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-qf-exp`}
                type="date"
                required
                value={form.reagent_expiry_date}
                onChange={(e) =>
                  setForm((p) => ({
                    ...p,
                    reagent_expiry_date: e.target.value,
                  }))
                }
              />
            </div>

            <div className="space-y-1 sm:col-span-2">
              <Label htmlFor={`${baseId}-qf-reagent`} className="text-xs">
                Tên sinh phẩm / Test nhanh{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-qf-reagent`}
                required
                maxLength={200}
                value={form.reagent_name}
                onChange={(e) =>
                  setForm((p) => ({ ...p, reagent_name: e.target.value }))
                }
                placeholder="Ví dụ: Test nhanh HBsAg Determine, HIV 1/2 Ab…"
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-qf-lot`} className="text-xs">
                Số lô sinh phẩm{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-qf-lot`}
                required
                maxLength={64}
                value={form.reagent_lot}
                onChange={(e) =>
                  setForm((p) => ({ ...p, reagent_lot: e.target.value }))
                }
                placeholder="LOT-2026-01"
              />
            </div>

            <div className="space-y-1 sm:col-span-3">
              <Label htmlFor={`${baseId}-qf-src`} className="text-xs">
                Mô tả nguồn mẫu đối chứng (không nhập thông tin bệnh nhân){" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-qf-src`}
                required
                maxLength={300}
                value={form.control_source}
                onChange={(e) =>
                  setForm((p) => ({ ...p, control_source: e.target.value }))
                }
                placeholder="Ví dụ: Mẫu tách chiết từ ngoại kiểm EQA đợt Q4/2026 — bảo quản -20°C"
              />
            </div>

            {!editingRecord ? (
              <>
                <div className="space-y-1 sm:col-span-2">
                  <Label htmlFor={`${baseId}-qf-test`} className="text-xs">
                    Xét nghiệm danh mục (tùy chọn)
                  </Label>
                  <Select
                    id={`${baseId}-qf-test`}
                    value={form.test_id}
                    onChange={(e) =>
                      setForm((p) => ({ ...p, test_id: e.target.value }))
                    }
                  >
                    <option value="">— Không bắt buộc —</option>
                    {testOptions.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.code} — {t.name}
                      </option>
                    ))}
                  </Select>
                </div>
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-qf-eq`} className="text-xs">
                    Thiết bị (tùy chọn)
                  </Label>
                  <Select
                    id={`${baseId}-qf-eq`}
                    value={form.equipment_id}
                    onChange={(e) =>
                      setForm((p) => ({ ...p, equipment_id: e.target.value }))
                    }
                  >
                    <option value="">— Thao tác tay / không gắn máy —</option>
                    {equipmentOptions.map((eq) => (
                      <option key={eq.id} value={eq.id}>
                        {eq.name}
                      </option>
                    ))}
                  </Select>
                </div>
              </>
            ) : null}
          </div>

          {/* Chọn ống tách chiết AVAILABLE hoặc nhập mã thủ công */}
          <fieldset className="space-y-3 rounded-md border border-border bg-background p-3.5">
            <legend className="px-1 text-xs font-semibold text-foreground">
              Mẫu đối chứng Âm / Dương (chọn từ kho ống sẵn dùng hoặc nhập mã tay)
            </legend>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-2 rounded border border-border bg-card p-2.5">
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-qf-neg-tube`} className="text-xs">
                    Ống Chứng Âm (Kho Sẵn dùng — /A)
                  </Label>
                  <Select
                    id={`${baseId}-qf-neg-tube`}
                    disabled={Boolean(editingRecord?.negative_aliquot_tube_id)}
                    value={form.negative_aliquot_tube_id}
                    onChange={(e) => handleSelectNegTube(e.target.value)}
                  >
                    <option value="">
                      — Nhập mã thủ công (không trừ kho ống) —
                    </option>
                    {editingRecord?.negative_aliquot_tube_id ? (
                      <option value={editingRecord.negative_aliquot_tube_id}>
                        {editingRecord.negative_control_code} (Đã tiêu thụ)
                      </option>
                    ) : null}
                    {usableNegTubes.map((tb) => (
                      <option key={tb.id} value={tb.id}>
                        {tb.tube_code}
                        {tb.expiry_date
                          ? ` · HSD ${formatDateVn(tb.expiry_date)}`
                          : ""}
                        {tb.storage_location ? ` · ${tb.storage_location}` : ""}
                      </option>
                    ))}
                  </Select>
                </div>
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-qf-neg-code`} className="text-[11px]">
                    Mã chứng Âm
                  </Label>
                  <Input
                    id={`${baseId}-qf-neg-code`}
                    value={form.negative_control_code}
                    disabled={Boolean(form.negative_aliquot_tube_id)}
                    maxLength={96}
                    placeholder="Nhập mã nếu không chọn từ kho…"
                    className="h-8 font-mono text-xs"
                    onChange={(e) =>
                      setForm((p) => ({
                        ...p,
                        negative_control_code: e.target.value,
                      }))
                    }
                  />
                </div>
              </div>

              <div className="space-y-2 rounded border border-border bg-card p-2.5">
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-qf-pos-tube`} className="text-xs">
                    Ống Chứng Dương (Kho Sẵn dùng — /D)
                  </Label>
                  <Select
                    id={`${baseId}-qf-pos-tube`}
                    disabled={Boolean(editingRecord?.positive_aliquot_tube_id)}
                    value={form.positive_aliquot_tube_id}
                    onChange={(e) => handleSelectPosTube(e.target.value)}
                  >
                    <option value="">
                      — Nhập mã thủ công (không trừ kho ống) —
                    </option>
                    {editingRecord?.positive_aliquot_tube_id ? (
                      <option value={editingRecord.positive_aliquot_tube_id}>
                        {editingRecord.positive_control_code} (Đã tiêu thụ)
                      </option>
                    ) : null}
                    {usablePosTubes.map((tb) => (
                      <option key={tb.id} value={tb.id}>
                        {tb.tube_code}
                        {tb.expiry_date
                          ? ` · HSD ${formatDateVn(tb.expiry_date)}`
                          : ""}
                        {tb.storage_location ? ` · ${tb.storage_location}` : ""}
                      </option>
                    ))}
                  </Select>
                </div>
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-qf-pos-code`} className="text-[11px]">
                    Mã chứng Dương
                  </Label>
                  <Input
                    id={`${baseId}-qf-pos-code`}
                    value={form.positive_control_code}
                    disabled={Boolean(form.positive_aliquot_tube_id)}
                    maxLength={96}
                    placeholder="Nhập mã nếu không chọn từ kho…"
                    className="h-8 font-mono text-xs"
                    onChange={(e) =>
                      setForm((p) => ({
                        ...p,
                        positive_control_code: e.target.value,
                      }))
                    }
                  />
                </div>
              </div>
            </div>
            {usableTubesQuery.isError ? (
              <p className="text-xs font-medium text-destructive" role="alert">
                {extractApiErrorMessage(
                  usableTubesQuery.error,
                  "Không thể tải danh sách ống mẫu sẵn dùng từ kho tách chiết. Bạn vẫn có thể nhập mã chứng thủ công.",
                )}
              </p>
            ) : null}
          </fieldset>

          {/* Bảng dòng đọc Vạch C / Vạch T */}
          <fieldset className="space-y-2.5 rounded-md border border-border bg-background p-3.5">
            <legend className="px-1 text-xs font-semibold text-foreground">
              Bảng đọc từng dòng Vạch C / Vạch T ({form.readings.length} dòng)
            </legend>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-[11px] text-muted-foreground">
                Ghi nhận từng vạch chứng C &amp; vạch thử T (tối đa 100 dòng).
              </span>
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-7 px-2 text-xs"
                disabled={form.readings.length >= 100}
                onClick={() =>
                  setForm((p) => {
                    if (p.readings.length >= 100) return p;
                    return {
                      ...p,
                      readings: [
                        ...p.readings,
                        {
                          uid: makeUid(),
                          control_type: "INTERNAL_CONTROL",
                          control_code: "",
                          control_line_c: "PRESENT",
                          test_line_t: "NA",
                          observed_result: "Hợp lệ",
                          expected_result: "Hợp lệ",
                          is_pass: true,
                          notes: "",
                        },
                      ],
                    };
                  })
                }
              >
                <Plus className="size-3.5" aria-hidden="true" />
                <span>Thêm dòng đọc</span>
              </Button>
            </div>

            {form.readings.map((rd, idx) => {
              const forcedFail = isQualReadingForcedFail(
                rd.control_line_c,
                rd.test_line_t,
              );
              return (
                <div
                  key={rd.uid}
                  className={cn(
                    "space-y-2 rounded-md border p-3",
                    forcedFail || !rd.is_pass
                      ? "border-destructive/40 bg-destructive/[0.03]"
                      : "border-border bg-card",
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-foreground">
                      Dòng #{idx + 1} · {QUAL_CONTROL_TYPE_LABELS[rd.control_type]}
                    </span>
                    {form.readings.length > 1 ? (
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="h-7 px-2 text-xs text-destructive"
                        onClick={() =>
                          setForm((p) => ({
                            ...p,
                            readings: p.readings.filter((x) => x.uid !== rd.uid),
                          }))
                        }
                      >
                        <Trash2 className="size-3.5" aria-hidden="true" />
                        <span>Xóa</span>
                      </Button>
                    ) : null}
                  </div>

                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                    <div className="space-y-1">
                      <Label
                        htmlFor={`${baseId}-rd-type-${rd.uid}`}
                        className="text-[11px]"
                      >
                        Loại đối chứng
                      </Label>
                      <Select
                        id={`${baseId}-rd-type-${rd.uid}`}
                        value={rd.control_type}
                        className="h-8 text-xs"
                        onChange={(e) =>
                          updateReading(rd.uid, {
                            control_type: e.target.value as QualControlType,
                          })
                        }
                      >
                        <option value="NEGATIVE">Chứng Âm</option>
                        <option value="POSITIVE">Chứng Dương</option>
                        <option value="INTERNAL_CONTROL">Nội chứng</option>
                        <option value="OTHER">Đối chứng khác</option>
                      </Select>
                    </div>

                    <div className="space-y-1">
                      <Label
                        htmlFor={`${baseId}-rd-c-${rd.uid}`}
                        className="text-[11px]"
                      >
                        Vạch chứng C
                      </Label>
                      <Select
                        id={`${baseId}-rd-c-${rd.uid}`}
                        value={rd.control_line_c}
                        className="h-8 text-xs"
                        onChange={(e) =>
                          updateReading(rd.uid, {
                            control_line_c: e.target.value as QualControlLineC,
                          })
                        }
                      >
                        <option value="PRESENT">Có vạch C (Hợp lệ)</option>
                        <option value="ABSENT">Không có vạch C</option>
                        <option value="INVALID">Vạch C không hợp lệ</option>
                        <option value="NA">Không áp dụng</option>
                      </Select>
                    </div>

                    <div className="space-y-1">
                      <Label
                        htmlFor={`${baseId}-rd-t-${rd.uid}`}
                        className="text-[11px]"
                      >
                        Vạch thử T
                      </Label>
                      <Select
                        id={`${baseId}-rd-t-${rd.uid}`}
                        value={rd.test_line_t}
                        className="h-8 text-xs"
                        onChange={(e) =>
                          updateReading(rd.uid, {
                            test_line_t: e.target.value as QualTestLineT,
                          })
                        }
                      >
                        <option value="NEGATIVE">Âm tính (-)</option>
                        <option value="POSITIVE">Dương tính (+)</option>
                        <option value="WEAK_POSITIVE">
                          Dương tính yếu (+/−)
                        </option>
                        <option value="INVALID">Không hợp lệ</option>
                        <option value="NA">Không áp dụng</option>
                      </Select>
                    </div>

                    <div className="space-y-1">
                      <Label
                        htmlFor={`${baseId}-rd-code-${rd.uid}`}
                        className="text-[11px]"
                      >
                        Mã ống / mẫu dòng đọc
                      </Label>
                      <Input
                        id={`${baseId}-rd-code-${rd.uid}`}
                        value={rd.control_code}
                        maxLength={96}
                        className="h-8 font-mono text-xs"
                        onChange={(e) =>
                          updateReading(rd.uid, { control_code: e.target.value })
                        }
                      />
                    </div>

                    <div className="space-y-1">
                      <Label
                        htmlFor={`${baseId}-rd-obs-${rd.uid}`}
                        className="text-[11px]"
                      >
                        Kết quả quan sát{" "}
                        <span aria-hidden="true" className="text-destructive">*</span>
                      </Label>
                      <Input
                        id={`${baseId}-rd-obs-${rd.uid}`}
                        required
                        maxLength={48}
                        value={rd.observed_result}
                        className="h-8 text-xs"
                        onChange={(e) =>
                          updateReading(rd.uid, {
                            observed_result: e.target.value,
                          })
                        }
                      />
                    </div>

                    <div className="space-y-1">
                      <Label
                        htmlFor={`${baseId}-rd-exp-${rd.uid}`}
                        className="text-[11px]"
                      >
                        Kết quả kỳ vọng
                      </Label>
                      <Input
                        id={`${baseId}-rd-exp-${rd.uid}`}
                        maxLength={48}
                        value={rd.expected_result}
                        className="h-8 text-xs"
                        onChange={(e) =>
                          updateReading(rd.uid, {
                            expected_result: e.target.value,
                          })
                        }
                      />
                    </div>
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                    <label className="inline-flex cursor-pointer items-center gap-2 text-xs font-medium">
                      <input
                        type="checkbox"
                        checked={forcedFail ? false : rd.is_pass}
                        disabled={forcedFail}
                        onChange={(e) =>
                          updateReading(rd.uid, { is_pass: e.target.checked })
                        }
                        className="size-4 accent-primary"
                      />
                      <span>Đạt yêu cầu (PASS)</span>
                    </label>
                    {forcedFail ? (
                      <span className="text-[11px] font-medium text-destructive">
                        Bắt buộc KHÔNG ĐẠT vì Vạch C vắng/lỗi hoặc Vạch T không hợp lệ.
                      </span>
                    ) : null}
                  </div>
                </div>
              );
            })}
          </fieldset>

          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-qf-notes`} className="text-xs">
              Ghi chú phiếu (tùy chọn, không nhập thông tin bệnh nhân)
            </Label>
            <Textarea
              id={`${baseId}-qf-notes`}
              rows={2}
              maxLength={1000}
              value={form.notes}
              onChange={(e) => setForm((p) => ({ ...p, notes: e.target.value }))}
              placeholder="Ghi nhận điều kiện đọc kết quả, thời gian đọc theo hướng dẫn kit…"
            />
          </div>
        </form>
      </RightDrawer>
      ) : null}

      {/* ================================================================= */}
      {/* RIGHT DRAWER (720px) CHI TIẾT PHIẾU ĐỊNH TÍNH                     */}
      {/* ================================================================= */}
      <RightDrawer
        open={Boolean(detailId)}
        onClose={() => setDetailId(null)}
        title={
          detailQuery.data
            ? `Phiếu định tính ${detailQuery.data.record.record_code}`
            : "Chi tiết phiếu định tính"
        }
        description={
          detailQuery.data
            ? `${detailQuery.data.record.reagent_name} · Lô ${detailQuery.data.record.reagent_lot}`
            : undefined
        }
        size="lg"
        badge={
          detailQuery.data ? (
            <div className="flex flex-wrap gap-1">
              <Badge
                variant={
                  QUAL_CONCLUSION_META[detailQuery.data.record.conclusion].variant
                }
              >
                {QUAL_CONCLUSION_META[detailQuery.data.record.conclusion].label}
              </Badge>
              <Badge
                variant={
                  QUAL_APPROVAL_META[detailQuery.data.record.approval_status]
                    .variant
                }
              >
                {
                  QUAL_APPROVAL_META[detailQuery.data.record.approval_status]
                    .label
                }
              </Badge>
            </div>
          ) : undefined
        }
        footer={
          detailQuery.data ? (
            <>
              {canManageIqc &&
              !isViewer &&
              detailQuery.data.record.approval_status === "DRAFT" &&
              !isRecordMonthLocked(detailQuery.data.record) ? (
                <Button
                  type="button"
                  variant="super"
                  size="sm"
                  onClick={() => {
                    approveMutation.reset();
                    setApproveTarget(detailQuery.data!.record);
                    setReviewNote("");
                  }}
                >
                  <ShieldCheck className="size-3.5" aria-hidden="true" />
                  <span>Ký duyệt người xem xét</span>
                </Button>
              ) : null}
              {canWrite &&
              !isViewer &&
              hasCapaModule &&
              detailQuery.data.record.conclusion === "FAIL" &&
              !detailQuery.data.record.capa_ticket_id &&
              !isRecordMonthLocked(detailQuery.data.record) ? (
                <Button
                  type="button"
                  variant="destructive"
                  size="sm"
                  onClick={() => {
                    capaMutation.reset();
                    setCapaTarget(detailQuery.data!.record);
                    setCapaMode("create");
                    setCapaDescription("");
                    setSelectedCapaTicketId("");
                  }}
                >
                  <FileWarning className="size-3.5" aria-hidden="true" />
                  <span>Mở / Liên kết SKPH</span>
                </Button>
              ) : null}
            </>
          ) : undefined
        }
      >
        {detailQuery.isError ? (
          <Alert variant="destructive">
            <AlertCircle className="size-4" aria-hidden="true" />
            <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
              <span>
                {extractApiErrorMessage(
                  detailQuery.error,
                  "Không thể tải chi tiết phiếu định tính.",
                )}
              </span>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => void detailQuery.refetch()}
              >
                Thử lại
              </Button>
            </AlertDescription>
          </Alert>
        ) : detailQuery.isLoading ? (
          <div className="flex items-center justify-center gap-2 py-10 text-xs text-muted-foreground">
            <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            <span>Đang tải chi tiết phiếu định tính…</span>
          </div>
        ) : detailQuery.data ? (
          <div className="space-y-4 text-xs">
            {detailQuery.data.record.approval_status === "APPROVED" ||
            isRecordMonthLocked(detailQuery.data.record) ? (
              <Alert variant="super">
                <Lock className="size-4" aria-hidden="true" />
                <AlertDescription>
                  {detailQuery.data.record.approval_status === "APPROVED"
                    ? `Phiếu đã được ${detailQuery.data.record.reviewed_by_name ?? "người xem xét"} ký duyệt lúc ${formatDateTimeVn(detailQuery.data.record.reviewed_at)} — khóa chỉnh sửa bất biến.`
                    : "Kỳ tháng của phiếu này đã được chốt sổ — khóa mọi thao tác chỉnh sửa."}
                </AlertDescription>
              </Alert>
            ) : null}

            <div className="grid grid-cols-2 gap-3 rounded-md border border-border bg-background p-3 sm:grid-cols-3">
              <div>
                <div className="text-muted-foreground">Ngày thực hiện</div>
                <div className="font-semibold tabular-nums">
                  {formatDateVn(detailQuery.data.record.performed_date)}
                </div>
              </div>
              <div>
                <div className="text-muted-foreground">Khoa / Bộ phận</div>
                <div className="font-semibold">
                  {formatDepartmentLabel(detailQuery.data.record.department)}
                </div>
              </div>
              <div>
                <div className="text-muted-foreground">HSD sinh phẩm</div>
                <div className="font-semibold tabular-nums">
                  {formatDateVn(detailQuery.data.record.reagent_expiry_date)}
                </div>
              </div>
              <div>
                <div className="text-muted-foreground">Mã chứng Âm</div>
                <div className="font-mono font-semibold">
                  {detailQuery.data.record.negative_control_code ?? "—"}
                </div>
              </div>
              <div>
                <div className="text-muted-foreground">Mã chứng Dương</div>
                <div className="font-mono font-semibold">
                  {detailQuery.data.record.positive_control_code ?? "—"}
                </div>
              </div>
              <div>
                <div className="text-muted-foreground">Người thực hiện</div>
                <div className="font-semibold">
                  {detailQuery.data.record.performed_by_name ?? "—"}
                </div>
              </div>
              <div className="col-span-2 sm:col-span-3">
                <div className="text-muted-foreground">Nguồn mẫu đối chứng</div>
                <div className="font-medium">
                  {detailQuery.data.record.control_source}
                </div>
              </div>
              {detailQuery.data.record.capa_ticket_code ? (
                <div className="col-span-2 sm:col-span-3">
                  <div className="text-muted-foreground">Phiếu SKPH liên kết</div>
                  {hasCapaModule && detailQuery.data.record.capa_ticket_id ? (
                    <Link
                      to={`/capa?id=${encodeURIComponent(detailQuery.data.record.capa_ticket_id)}`}
                      className="inline-flex items-center gap-1 font-semibold text-primary hover:underline"
                    >
                      <span>{detailQuery.data.record.capa_ticket_code}</span>
                      <ExternalLink className="size-3.5" aria-hidden="true" />
                    </Link>
                  ) : (
                    <span className="font-mono font-semibold">
                      {detailQuery.data.record.capa_ticket_code}
                    </span>
                  )}
                </div>
              ) : null}
              {detailQuery.data.record.notes ? (
                <div className="col-span-2 sm:col-span-3">
                  <div className="text-muted-foreground">Ghi chú phiếu</div>
                  <div className="whitespace-pre-wrap text-foreground">
                    {detailQuery.data.record.notes}
                  </div>
                </div>
              ) : null}
              {detailQuery.data.record.review_note ? (
                <div className="col-span-2 sm:col-span-3">
                  <div className="text-muted-foreground">Nhận xét người xem xét</div>
                  <div className="whitespace-pre-wrap text-foreground">
                    {detailQuery.data.record.review_note}
                  </div>
                </div>
              ) : null}
            </div>

            <div className="space-y-1.5">
              <h3 className="font-semibold text-foreground">
                Chi tiết dòng đọc Vạch C/T ({detailQuery.data.readings.length})
              </h3>
              <div tabIndex={0} role="region" aria-label="Bảng dòng đọc Vạch C/T" className="clinical-table-wrap">
                <table className="clinical-table">
                  <caption className="sr-only">
                    Chi tiết từng dòng đọc Vạch chứng C và Vạch thử T của phiếu đánh giá IQC định tính
                  </caption>
                  <thead>
                    <tr>
                      <th scope="col">#</th>
                      <th scope="col">Đối chứng</th>
                      <th scope="col">Vạch C</th>
                      <th scope="col">Vạch T</th>
                      <th scope="col">Quan sát / Kỳ vọng</th>
                      <th scope="col">Đánh giá</th>
                    </tr>
                  </thead>
                  <tbody>
                    {detailQuery.data.readings.map((rd) => (
                      <tr key={rd.id}>
                        <th scope="row" className="tabular-nums">
                          {rd.line_order}
                        </th>
                        <td>
                          <div className="font-medium">
                            {QUAL_CONTROL_TYPE_LABELS[rd.control_type]}
                          </div>
                          {rd.control_code ? (
                            <div className="font-mono text-[11px] text-muted-foreground">
                              {rd.control_code}
                            </div>
                          ) : null}
                        </td>
                        <td>{QUAL_LINE_C_LABELS[rd.control_line_c]}</td>
                        <td>{QUAL_LINE_T_LABELS[rd.test_line_t]}</td>
                        <td>
                          <div className="font-medium">{rd.observed_result}</div>
                          {rd.expected_result ? (
                            <div className="text-[11px] text-muted-foreground">
                              Kỳ vọng: {rd.expected_result}
                            </div>
                          ) : null}
                        </td>
                        <td>
                          <Badge variant={rd.is_pass ? "success" : "destructive"}>
                            {rd.is_pass ? "Đạt" : "Không đạt"}
                          </Badge>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        ) : null}
      </RightDrawer>

      {/* ================================================================= */}
      {/* CONFIRM DIALOG KÝ DUYỆT PHIẾU ĐỊNH TÍNH                           */}
      {/* ================================================================= */}
      {canManageIqc && !isViewer ? (
      <ConfirmDialog
        open={Boolean(approveTarget)}
        onClose={closeApproveDialog}
        onConfirm={() => {
          if (approveMutation.isPending) return;
          approveMutation.mutate();
        }}
        title={
          approveTarget
            ? `Ký duyệt phiếu ${approveTarget.record_code}`
            : "Ký duyệt phiếu định tính"
        }
        description="Sau khi người xem xét ký duyệt, phiếu chuyển sang trạng thái đã duyệt và bị khóa chỉnh sửa hoàn toàn."
        confirmLabel="Xác nhận ký duyệt"
        cancelLabel="Hủy bỏ"
        focusCancel
        busy={approveMutation.isPending}
      >
        <div className="space-y-3">
          {approveMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  approveMutation.error,
                  "Không thể ký duyệt phiếu định tính.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}
          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-appr-note`} className="text-xs">
              Nhận xét người xem xét (tùy chọn, không nhập thông tin bệnh nhân)
            </Label>
            <Textarea
              id={`${baseId}-appr-note`}
              rows={2}
              maxLength={1000}
              value={reviewNote}
              onChange={(e) => setReviewNote(e.target.value)}
              placeholder="Ví dụ: Vạch C/T rõ ràng, đúng tiêu chuẩn sinh phẩm."
            />
          </div>
        </div>
      </ConfirmDialog>
      ) : null}

      {/* ================================================================= */}
      {/* MODAL MỞ / LIÊN KẾT SKPH (/capa) CHO PHIẾU FAIL                   */}
      {/* ================================================================= */}
      {canWrite && !isViewer && hasCapaModule ? (
      <ModalDialog
        open={Boolean(capaTarget)}
        onClose={closeCapaDialog}
        title={
          capaTarget
            ? `Mở / Liên kết SKPH cho phiếu ${capaTarget.record_code}`
            : "Mở / Liên kết SKPH"
        }
        description="Ghi nhận sự không phù hợp sang phân hệ /capa cho kết quả IQC Định tính không đạt (FAIL)."
        preventClose={capaMutation.isPending}
      >
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (capaMutation.isPending) return;
            capaMutation.mutate();
          }}
        >
          {capaMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  capaMutation.error,
                  "Không thể mở hoặc liên kết phiếu SKPH.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}

          <fieldset className="space-y-2">
            <legend className="text-xs font-semibold text-foreground">
              Chọn cách liên kết SKPH
            </legend>
            <label className="flex cursor-pointer items-start gap-2 rounded-md border border-border p-2.5 text-xs">
              <input
                type="radio"
                name={`${baseId}-capa-mode`}
                checked={capaMode === "create"}
                onChange={() => setCapaMode("create")}
                className="mt-0.5 size-4 accent-primary"
              />
              <span>
                <strong className="block text-foreground">
                  Tạo mới phiếu SKPH nguồn IQC tự động
                </strong>
                <span className="text-muted-foreground">
                  Tự sinh mã SKPH mới mức độ HIGH và gắn trực tiếp vào phiếu định tính này.
                </span>
              </span>
            </label>
            <label className="flex cursor-pointer items-start gap-2 rounded-md border border-border p-2.5 text-xs">
              <input
                type="radio"
                name={`${baseId}-capa-mode`}
                checked={capaMode === "link"}
                onChange={() => setCapaMode("link")}
                className="mt-0.5 size-4 accent-primary"
              />
              <span>
                <strong className="block text-foreground">
                  Liên kết tới phiếu SKPH nguồn IQC hiện có
                </strong>
                <span className="text-muted-foreground">
                  Gắn phiếu định tính này vào một hồ sơ SKPH IQC đã mở trước đó.
                </span>
              </span>
            </label>
          </fieldset>

          {capaMode === "create" ? (
            <div className="space-y-1.5">
              <Label htmlFor={`${baseId}-capa-desc`} className="text-xs">
                Mô tả bổ sung sự không phù hợp (tùy chọn, không nhập thông tin bệnh nhân)
              </Label>
              <Textarea
                id={`${baseId}-capa-desc`}
                rows={3}
                maxLength={1000}
                value={capaDescription}
                onChange={(e) => setCapaDescription(e.target.value)}
                placeholder="Ví dụ: Không xuất hiện vạch chứng C trên test nhanh lô mới, tạm ngưng sử dụng lô sinh phẩm."
              />
            </div>
          ) : (
            <div className="space-y-1.5">
              <Label htmlFor={`${baseId}-capa-select`} className="text-xs">
                Chọn phiếu SKPH nguồn IQC{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Select
                id={`${baseId}-capa-select`}
                required
                value={selectedCapaTicketId}
                onChange={(e) => setSelectedCapaTicketId(e.target.value)}
              >
                <option value="">— Chọn phiếu SKPH —</option>
                {(iqcCapaListQuery.data?.items ?? []).map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.ticket_code} · {t.title} ({t.status})
                  </option>
                ))}
              </Select>
              {iqcCapaListQuery.isError ? (
                <p className="text-xs font-medium text-destructive" role="alert">
                  {extractApiErrorMessage(
                    iqcCapaListQuery.error,
                    "Không thể tải danh sách phiếu SKPH nguồn IQC.",
                  )}
                </p>
              ) : null}
            </div>
          )}

          <div className="flex items-center justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-dialog-autofocus=""
              disabled={capaMutation.isPending}
              onClick={closeCapaDialog}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              variant="destructive"
              size="sm"
              disabled={
                capaMutation.isPending ||
                (capaMode === "link" && !selectedCapaTicketId)
              }
            >
              {capaMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : (
                <FileWarning className="size-3.5" aria-hidden="true" />
              )}
              <span>
                {capaMode === "create" ? "Tạo & Liên kết SKPH" : "Liên kết SKPH"}
              </span>
            </Button>
          </div>
        </form>
      </ModalDialog>
      ) : null}
    </div>
  );
}
