import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  CheckCircle2,
  Download,
  Edit3,
  Eye,
  FlaskConical,
  Loader2,
  Plus,
  RefreshCw,
  Search,
  Sparkles,
  TestTube2,
  Trash2,
} from "lucide-react";

import {
  formatDateTimeVn,
  formatDateVn,
} from "@/components/mod003_iqc/constants";
import {
  ALIQUOT_BATCH_STATUS_META,
  ALIQUOT_CONTROL_TYPE_META,
  ALIQUOT_SAMPLE_ROLE_LABELS,
  ALIQUOT_SOURCE_LABELS,
  ALIQUOT_TUBE_STATUS_META,
  IQC_DEPARTMENT_OPTIONS,
  extractApiErrorMessage,
  formatDepartmentLabel,
  formatFiniteNumber,
  useVietnamToday,
} from "@/components/mod003_iqc/pkg2-constants";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ModalDialog } from "@/components/ui/modal-dialog";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { apiClient } from "@/lib/api";
import type {
  AliquotBatchStatus,
  AliquotBatchSummaryDto,
  AliquotComparisonInput,
  AliquotSampleRole,
  AliquotSourceType,
  AliquotTubeControlType,
  AliquotTubeDto,
  AliquotTubeStatus,
  CreateAliquotBatchRequest,
  GenerateTubeSpecInput,
  UpdateAliquotBatchRequest,
} from "@/lib/types";
import { cn } from "@/lib/utils";

export interface IqcAliquotingSectionProps {
  isViewer: boolean;
  canWrite: boolean;
  equipmentOptions: { id: string; name: string }[];
  testOptions: { id: string; code: string; name: string }[];
}

interface ComparisonRowDraft {
  uid: string;
  persisted?: boolean;
  eqa_sample_code: string;
  sample_role: AliquotSampleRole;
  provider_result: string;
  retest_result: string;
  is_concordant: boolean;
  positive_tube_count: string;
  negative_tube_count: string;
  notes: string;
}

interface ExtraParamDraft {
  uid: string;
  key: string;
  value: string;
}

interface BatchFormState {
  batch_code: string;
  source_type: AliquotSourceType;
  department: string;
  status: AliquotBatchStatus;
  eqa_provider: string;
  eqa_round_code: string;
  eqa_result_date: string;
  retest_reagent_name: string;
  retest_reagent_lot: string;
  retest_reagent_expiry: string;
  aliquot_date: string;
  expiry_date: string;
  equipment_id: string;
  test_id: string;
  centrifuge_rpm: string;
  centrifuge_minutes: string;
  aliquot_volume_ul: string;
  storage_temp_c: string;
  storage_location: string;
  process_notes: string;
  auto_generate_tubes: boolean;
  extraParams: ExtraParamDraft[];
  comparisons: ComparisonRowDraft[];
}

function makeUid(): string {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

function emptyComparisonRow(): ComparisonRowDraft {
  return {
    uid: makeUid(),
    eqa_sample_code: "",
    sample_role: "POSITIVE",
    provider_result: "Dương tính",
    retest_result: "Dương tính",
    is_concordant: true,
    positive_tube_count: "5",
    negative_tube_count: "0",
    notes: "",
  };
}

function defaultBatchForm(today: string): BatchFormState {
  return {
    batch_code: "",
    source_type: "EQA_SAMPLE",
    department: "MICROBIOLOGY",
    status: "ACTIVE",
    eqa_provider: "",
    eqa_round_code: "",
    eqa_result_date: "",
    retest_reagent_name: "",
    retest_reagent_lot: "",
    retest_reagent_expiry: "",
    aliquot_date: today,
    expiry_date: "",
    equipment_id: "",
    test_id: "",
    centrifuge_rpm: "3000",
    centrifuge_minutes: "10",
    aliquot_volume_ul: "200",
    storage_temp_c: "-20",
    storage_location: "",
    process_notes: "",
    auto_generate_tubes: false,
    extraParams: [],
    comparisons: [emptyComparisonRow()],
  };
}

function parseOptionalNumber(raw: string): number | undefined {
  const trimmed = raw.trim();
  if (!trimmed) return undefined;
  const n = Number(trimmed.replace(",", "."));
  return Number.isFinite(n) ? n : undefined;
}

function parseOptionalInt(raw: string): number | undefined {
  const trimmed = raw.trim();
  if (!trimmed) return undefined;
  const n = Number.parseInt(trimmed, 10);
  return Number.isFinite(n) ? n : undefined;
}

export function IqcAliquotingSection({
  isViewer,
  canWrite,
  equipmentOptions,
  testOptions,
}: IqcAliquotingSectionProps) {
  const queryClient = useQueryClient();
  const baseId = React.useId();
  const todayVn = useVietnamToday();

  // --- Bộ lọc danh sách đợt tách chiết ---
  const [batchSearch, setBatchSearch] = React.useState("");
  const [batchSourceFilter, setBatchSourceFilter] = React.useState<
    AliquotSourceType | ""
  >("");
  const [batchStatusFilter, setBatchStatusFilter] = React.useState<
    AliquotBatchStatus | ""
  >("");
  const [batchDeptFilter, setBatchDeptFilter] = React.useState("");

  // --- Bộ lọc kho ống lưu ---
  const [tubeSearch, setTubeSearch] = React.useState("");
  const [tubeBatchFilter, setTubeBatchFilter] = React.useState("");
  const [tubeControlFilter, setTubeControlFilter] = React.useState<
    AliquotTubeControlType | ""
  >("");
  const [tubeStatusFilter, setTubeStatusFilter] = React.useState<
    AliquotTubeStatus | ""
  >("");
  const [onlyUsableTubes, setOnlyUsableTubes] = React.useState(false);

  const [feedback, setFeedback] = React.useState<{
    tone: "success" | "destructive";
    message: string;
  } | null>(null);
  const [exportingBatchId, setExportingBatchId] = React.useState<string | null>(
    null,
  );
  const exportInFlightRef = React.useRef(false);

  const handleExportBatchDocx = React.useCallback(
    async (batch: AliquotBatchSummaryDto) => {
      if (exportInFlightRef.current) return;
      exportInFlightRef.current = true;
      setFeedback(null);
      setExportingBatchId(batch.id);
      try {
        const res = await apiClient.exportIqcAliquotBatchDocx(
          batch.id,
          batch.batch_code,
        );
        setFeedback({
          tone: "success",
          message: `Đã tải phiếu tách chiết ${res.filename}.`,
        });
      } catch (err) {
        setFeedback({
          tone: "destructive",
          message: extractApiErrorMessage(
            err,
            "Không thể xuất phiếu tách chiết (.docx).",
          ),
        });
      } finally {
        exportInFlightRef.current = false;
        setExportingBatchId(null);
      }
    },
    [],
  );

  // --- Drawer Tạo / Sửa đợt ---
  const [formDrawerOpen, setFormDrawerOpen] = React.useState(false);
  const [editingBatchId, setEditingBatchId] = React.useState<string | null>(null);
  const [loadingEditBatchId, setLoadingEditBatchId] = React.useState<string | null>(
    null,
  );
  const editReqSeqRef = React.useRef(0);
  const [form, setForm] = React.useState<BatchFormState>(() =>
    defaultBatchForm(todayVn),
  );
  const [formError, setFormError] = React.useState<string | null>(null);

  // --- Drawer Chi tiết đợt ---
  const [detailBatchId, setDetailBatchId] = React.useState<string | null>(null);

  // --- Modal Sinh mã ống tự động ---
  const [genBatch, setGenBatch] = React.useState<AliquotBatchSummaryDto | null>(
    null,
  );
  const [genMode, setGenMode] = React.useState<"auto" | "custom">("auto");
  const [genSampleCode, setGenSampleCode] = React.useState("");
  const [genPosCount, setGenPosCount] = React.useState("5");
  const [genNegCount, setGenNegCount] = React.useState("5");
  const [genVolumeUl, setGenVolumeUl] = React.useState("");
  const [genStorageLoc, setGenStorageLoc] = React.useState("");
  const [genExpiryDate, setGenExpiryDate] = React.useState("");

  // --- Modal Cập nhật trạng thái ống ---
  const [tubeTarget, setTubeTarget] = React.useState<AliquotTubeDto | null>(null);
  const [tubeNextStatus, setTubeNextStatus] =
    React.useState<AliquotTubeStatus>("DISCARDED");
  const [tubeLocation, setTubeLocation] = React.useState("");
  const [tubeStatusNote, setTubeStatusNote] = React.useState("");

  // Queries
  // Danh sách đợt không lọc phục vụ bộ lọc ở Card 2 (Kho ống lưu)
  const allBatchesQuery = useQuery({
    queryKey: ["iqc-aliquot-batches", "all"],
    queryFn: () => apiClient.listIqcAliquotBatches({ limit: 100 }),
    staleTime: 30_000,
  });

  const batchesQuery = useQuery({
    queryKey: [
      "iqc-aliquot-batches",
      batchSearch,
      batchSourceFilter,
      batchStatusFilter,
      batchDeptFilter,
    ],
    queryFn: () =>
      apiClient.listIqcAliquotBatches({
        search: batchSearch.trim() || undefined,
        source_type: batchSourceFilter || undefined,
        status: batchStatusFilter || undefined,
        department: batchDeptFilter || undefined,
        limit: 100,
      }),
  });

  const detailQuery = useQuery({
    queryKey: ["iqc-aliquot-batch-detail", detailBatchId],
    queryFn: () => apiClient.getIqcAliquotBatch(detailBatchId!),
    enabled: Boolean(detailBatchId),
  });

  const tubesQuery = useQuery({
    queryKey: [
      "iqc-aliquot-tubes",
      tubeBatchFilter,
      tubeStatusFilter,
      tubeControlFilter,
      tubeSearch,
      onlyUsableTubes,
    ],
    queryFn: () =>
      apiClient.listIqcAliquotTubes({
        batch_id: tubeBatchFilter || undefined,
        status: onlyUsableTubes ? undefined : tubeStatusFilter || undefined,
        control_type: tubeControlFilter || undefined,
        search: tubeSearch.trim() || undefined,
        only_usable: onlyUsableTubes || undefined,
        limit: 200,
      }),
  });

  const invalidateAliquotQueries = () => {
    void queryClient.invalidateQueries({ queryKey: ["iqc-aliquot-batches"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-aliquot-batch-detail"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-aliquot-tubes"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-qual-usable-tubes"] });
  };

  // Mutations
  const saveBatchMutation = useMutation({
    mutationFn: async () => {
      const extraObj: Record<string, unknown> = {};
      for (const p of form.extraParams) {
        const k = p.key.trim();
        const v = p.value.trim();
        if (k) extraObj[k] = v;
      }

      const comparisons: AliquotComparisonInput[] = [];
      for (const row of form.comparisons) {
        const code = row.eqa_sample_code.trim();
        if (!code && !row.provider_result.trim() && !row.retest_result.trim()) {
          continue;
        }
        if (!code) {
          throw new Error("Mỗi dòng đối chiếu phải nhập Mã mẫu ngoại kiểm.");
        }
        if (/[|/\\]/.test(code)) {
          throw new Error(
            `Mã mẫu ngoại kiểm "${code}" không được chứa ký tự |, / hoặc \\.`,
          );
        }
        if (!row.provider_result.trim() || !row.retest_result.trim()) {
          throw new Error(
            `Dòng "${code}" cần nhập đủ Kết quả đơn vị ngoại kiểm và Kết quả thử lại.`,
          );
        }
        comparisons.push({
          eqa_sample_code: code,
          sample_role: row.sample_role,
          provider_result: row.provider_result.trim(),
          retest_result: row.retest_result.trim(),
          is_concordant: row.is_concordant,
          positive_tube_count: Math.max(
            0,
            Number.parseInt(row.positive_tube_count || "0", 10) || 0,
          ),
          negative_tube_count: Math.max(
            0,
            Number.parseInt(row.negative_tube_count || "0", 10) || 0,
          ),
          notes: row.notes.trim() || undefined,
        });
      }

      if (editingBatchId) {
        const payload: UpdateAliquotBatchRequest = {
          eqa_result_date: form.eqa_result_date || undefined,
          retest_reagent_name: form.retest_reagent_name.trim() || undefined,
          retest_reagent_lot: form.retest_reagent_lot.trim() || undefined,
          retest_reagent_expiry: form.retest_reagent_expiry || undefined,
          expiry_date: form.expiry_date || undefined,
          centrifuge_rpm: parseOptionalInt(form.centrifuge_rpm),
          centrifuge_minutes: parseOptionalNumber(form.centrifuge_minutes),
          aliquot_volume_ul: parseOptionalNumber(form.aliquot_volume_ul),
          storage_temp_c: parseOptionalNumber(form.storage_temp_c),
          process_notes: form.process_notes.trim() || undefined,
          extra_params_json: extraObj,
          status: form.status,
          comparisons: comparisons.length > 0 ? comparisons : undefined,
        };
        return apiClient.updateIqcAliquotBatch(editingBatchId, payload);
      }

      if (!form.eqa_provider.trim() || !form.eqa_round_code.trim()) {
        throw new Error("Vui lòng nhập Đơn vị ngoại kiểm và Mã đợt ngoại kiểm.");
      }
      if (!form.retest_reagent_name.trim()) {
        throw new Error("Vui lòng nhập Tên sinh phẩm thử lại.");
      }

      const payload: CreateAliquotBatchRequest = {
        batch_code: form.batch_code.trim() || undefined,
        source_type: form.source_type,
        eqa_provider: form.eqa_provider.trim(),
        eqa_round_code: form.eqa_round_code.trim(),
        eqa_result_date: form.eqa_result_date || undefined,
        retest_reagent_name: form.retest_reagent_name.trim(),
        retest_reagent_lot: form.retest_reagent_lot.trim() || undefined,
        retest_reagent_expiry: form.retest_reagent_expiry || undefined,
        aliquot_date: form.aliquot_date,
        expiry_date: form.expiry_date || undefined,
        equipment_id: form.equipment_id || undefined,
        test_id: form.test_id || undefined,
        department: form.department || "GENERAL",
        centrifuge_rpm: parseOptionalInt(form.centrifuge_rpm),
        centrifuge_minutes: parseOptionalNumber(form.centrifuge_minutes),
        aliquot_volume_ul: parseOptionalNumber(form.aliquot_volume_ul),
        storage_temp_c: parseOptionalNumber(form.storage_temp_c),
        process_notes: form.process_notes.trim() || undefined,
        extra_params_json: extraObj,
        comparisons,
        auto_generate_tubes: form.auto_generate_tubes,
        storage_location: form.storage_location.trim() || undefined,
      };
      return apiClient.createIqcAliquotBatch(payload);
    },
    onSuccess: (res) => {
      setFormDrawerOpen(false);
      setEditingBatchId(null);
      setFormError(null);
      setFeedback({
        tone: "success",
        message: editingBatchId
          ? `Đã cập nhật đợt tách chiết ${res.batch.batch_code}.`
          : `Đã tạo đợt tách chiết ${res.batch.batch_code}${res.tubes.length > 0 ? ` và sinh tự động ${res.tubes.length} ống` : ""}.`,
      });
      invalidateAliquotQueries();
    },
    onError: (err) => {
      setFormError(extractApiErrorMessage(err, "Không thể lưu đợt tách chiết mẫu."));
    },
  });

  const generateTubesMutation = useMutation({
    mutationFn: async () => {
      if (!genBatch) throw new Error("Chưa chọn đợt tách chiết.");
      if (genMode === "auto") {
        return apiClient.generateIqcAliquotTubes(genBatch.id, {});
      }
      const code = genSampleCode.trim();
      if (!code || /[|/\\]/.test(code)) {
        throw new Error(
          "Mã mẫu ngoại kiểm bắt buộc nhập và không chứa ký tự |, /, \\.",
        );
      }
      const pos = Math.max(0, Number.parseInt(genPosCount || "0", 10) || 0);
      const neg = Math.max(0, Number.parseInt(genNegCount || "0", 10) || 0);
      if (pos + neg === 0 || pos + neg > 200) {
        throw new Error("Tổng số ống sinh mỗi lần phải từ 1 đến 200 ống.");
      }
      const item: GenerateTubeSpecInput = {
        eqa_sample_code: code,
        positive_count: pos,
        negative_count: neg,
        volume_ul: parseOptionalNumber(genVolumeUl),
        storage_location: genStorageLoc.trim() || undefined,
        expiry_date: genExpiryDate || undefined,
      };
      return apiClient.generateIqcAliquotTubes(genBatch.id, { items: [item] });
    },
    onSuccess: (res) => {
      const sampleCodes = res.tubes
        .slice(0, 4)
        .map((t) => t.tube_code)
        .join(", ");
      setGenBatch(null);
      setFeedback({
        tone: "success",
        message: `Đã sinh tự động ${res.generated_count} ống mẫu (${sampleCodes}${res.tubes.length > 4 ? "…" : ""}).`,
      });
      invalidateAliquotQueries();
    },
  });

  const updateTubeStatusMutation = useMutation({
    mutationFn: () => {
      if (!tubeTarget) throw new Error("Thiếu thông tin ống mẫu.");
      return apiClient.updateIqcAliquotTubeStatus(tubeTarget.id, {
        status: tubeNextStatus,
        storage_location: tubeLocation.trim() || undefined,
        status_note: tubeStatusNote.trim() || undefined,
      });
    },
    onSuccess: (dto) => {
      setTubeTarget(null);
      setFeedback({
        tone: "success",
        message: `Đã cập nhật ống ${dto.tube_code} → ${ALIQUOT_TUBE_STATUS_META[dto.status].label}.`,
      });
      invalidateAliquotQueries();
    },
  });

  const closeBatchFormDrawer = () => {
    editReqSeqRef.current += 1;
    setLoadingEditBatchId(null);
    setFormDrawerOpen(false);
    setEditingBatchId(null);
    setFormError(null);
  };

  const closeGenerateModal = () => {
    generateTubesMutation.reset();
    setGenBatch(null);
  };

  const closeTubeStatusModal = () => {
    updateTubeStatusMutation.reset();
    setTubeTarget(null);
  };

  const openCreateBatchDrawer = () => {
    editReqSeqRef.current += 1;
    setLoadingEditBatchId(null);
    setEditingBatchId(null);
    setForm(defaultBatchForm(todayVn));
    setFormError(null);
    setFormDrawerOpen(true);
  };

  const openEditBatchDrawer = async (batchId: string) => {
    const reqSeq = ++editReqSeqRef.current;
    setLoadingEditBatchId(batchId);
    setFormError(null);
    try {
      const detail = await apiClient.getIqcAliquotBatch(batchId);
      if (reqSeq !== editReqSeqRef.current) return;
      const b = detail.batch;
      const extras: ExtraParamDraft[] = Object.entries(
        b.extra_params_json ?? {},
      ).map(([k, v]) => ({
        uid: makeUid(),
        key: k,
        value: typeof v === "string" ? v : JSON.stringify(v),
      }));
      setEditingBatchId(b.id);
      setForm({
        batch_code: b.batch_code,
        source_type: b.source_type,
        department: b.department,
        status: b.status,
        eqa_provider: b.eqa_provider,
        eqa_round_code: b.eqa_round_code,
        eqa_result_date: b.eqa_result_date ?? "",
        retest_reagent_name: b.retest_reagent_name,
        retest_reagent_lot: b.retest_reagent_lot ?? "",
        retest_reagent_expiry: b.retest_reagent_expiry ?? "",
        aliquot_date: b.aliquot_date,
        expiry_date: b.expiry_date ?? "",
        equipment_id: b.equipment_id ?? "",
        test_id: b.test_id ?? "",
        centrifuge_rpm: b.centrifuge_rpm !== null ? String(b.centrifuge_rpm) : "",
        centrifuge_minutes:
          b.centrifuge_minutes !== null ? String(b.centrifuge_minutes) : "",
        aliquot_volume_ul:
          b.aliquot_volume_ul !== null ? String(b.aliquot_volume_ul) : "",
        storage_temp_c:
          b.storage_temp_c !== null ? String(b.storage_temp_c) : "",
        storage_location: "",
        process_notes: b.process_notes ?? "",
        auto_generate_tubes: false,
        extraParams: extras,
        comparisons:
          detail.comparisons.length > 0
            ? detail.comparisons.map((c) => ({
                uid: c.id,
                persisted: true,
                eqa_sample_code: c.eqa_sample_code,
                sample_role: c.sample_role,
                provider_result: c.provider_result,
                retest_result: c.retest_result,
                is_concordant: c.is_concordant,
                positive_tube_count: String(c.positive_tube_count),
                negative_tube_count: String(c.negative_tube_count),
                notes: c.notes ?? "",
              }))
            : [],
      });
      setFormDrawerOpen(true);
    } catch (err) {
      if (reqSeq !== editReqSeqRef.current) return;
      setFeedback({
        tone: "destructive",
        message: extractApiErrorMessage(err, "Không thể tải chi tiết đợt tách chiết."),
      });
    } finally {
      if (reqSeq === editReqSeqRef.current) {
        setLoadingEditBatchId(null);
      }
    }
  };

  const openGenerateModal = (batch: AliquotBatchSummaryDto) => {
    generateTubesMutation.reset();
    setGenBatch(batch);
    setGenMode(batch.comparisons_count > 0 ? "auto" : "custom");
    setGenSampleCode("");
    setGenPosCount("5");
    setGenNegCount("5");
    setGenVolumeUl(
      batch.aliquot_volume_ul !== null ? String(batch.aliquot_volume_ul) : "",
    );
    setGenStorageLoc("");
    setGenExpiryDate(batch.expiry_date ?? "");
  };

  const openTubeStatusModal = (tube: AliquotTubeDto) => {
    updateTubeStatusMutation.reset();
    setTubeTarget(tube);
    setTubeNextStatus(
      tube.status === "AVAILABLE" ? "DISCARDED" : tube.status,
    );
    setTubeLocation(tube.storage_location ?? "");
    setTubeStatusNote(tube.status_note ?? "");
  };

  const batches = batchesQuery.data?.items ?? [];
  const tubes = tubesQuery.data?.items ?? [];

  // Danh sách trạng thái hợp lệ khi đổi trạng thái ống theo quy tắc backend
  const allowedTubeNextStatuses = React.useMemo<AliquotTubeStatus[]>(() => {
    if (!tubeTarget) return [];
    if (tubeTarget.status === "USED") return ["USED"];
    if (
      tubeTarget.status === "DISCARDED" ||
      tubeTarget.status === "EXPIRED"
    ) {
      return ["DISCARDED", "EXPIRED"];
    }
    const isExpiredByDate =
      Boolean(tubeTarget.expiry_date) && tubeTarget.expiry_date! < todayVn;
    return isExpiredByDate
      ? ["AVAILABLE", "DISCARDED", "EXPIRED"]
      : ["AVAILABLE", "USED", "DISCARDED", "EXPIRED"];
  }, [tubeTarget, todayVn]);

  const previewCodeSample = React.useMemo(() => {
    const code = genSampleCode.trim() || "EQA-01";
    const pos = Math.max(0, Number.parseInt(genPosCount || "0", 10) || 0);
    const neg = Math.max(0, Number.parseInt(genNegCount || "0", 10) || 0);
    const parts: string[] = [];
    if (pos > 0) parts.push(`${code}/D1${pos > 1 ? `..D${pos}` : ""}`);
    if (neg > 0) parts.push(`${code}/A1${neg > 1 ? `..A${neg}` : ""}`);
    return parts.join(" · ") || "—";
  }, [genSampleCode, genPosCount, genNegCount]);

  return (
    <div className="min-w-0 space-y-5">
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

      {/* ================================================================= */}
      {/* 1) DANH SÁCH ĐỢT TÁCH CHIẾT MẪU NỘI KIỂM                          */}
      {/* ================================================================= */}
      <Card>
        <CardHeader className="border-b border-border pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5">
              <CardTitle className="flex items-center gap-2 text-base">
                <FlaskConical className="size-4 text-primary" aria-hidden="true" />
                Đợt tách chiết mẫu nội kiểm (Aliquoting)
              </CardTitle>
              <CardDescription>
                Quản lý nguồn mẫu ngoại kiểm / vật liệu chuẩn, đối chiếu kết quả thử lại,
                thông số quy trình động và tự động sinh mã ống lưu{" "}
                <code>[Mã ngoại kiểm]/D1..Dn</code> &amp; <code>A1..An</code>.
              </CardDescription>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => {
                  void batchesQuery.refetch();
                  void tubesQuery.refetch();
                }}
                disabled={batchesQuery.isFetching}
              >
                <RefreshCw
                  className={cn(
                    "size-3.5",
                    batchesQuery.isFetching && "animate-spin",
                  )}
                  aria-hidden="true"
                />
                <span>Làm mới</span>
              </Button>
              {canWrite && !isViewer ? (
                <Button type="button" size="sm" onClick={openCreateBatchDrawer}>
                  <Plus className="size-4" aria-hidden="true" />
                  <span>Tạo đợt tách chiết</span>
                </Button>
              ) : null}
            </div>
          </div>
        </CardHeader>

        <CardContent className="space-y-4 p-4">
          <search aria-label="Bộ lọc đợt tách chiết mẫu nội kiểm">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-b-search`} className="text-xs">
                  Tìm mã đợt / đơn vị ngoại kiểm
                </Label>
                <div className="relative">
                  <Search
                    className="pointer-events-none absolute left-2.5 top-2.5 size-4 text-muted-foreground"
                    aria-hidden="true"
                  />
                  <Input
                    id={`${baseId}-b-search`}
                    type="search"
                    value={batchSearch}
                    onChange={(e) => setBatchSearch(e.target.value)}
                    placeholder="TC-2026…, TT Kiểm chuẩn…"
                    className="pl-8"
                  />
                </div>
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-b-src`} className="text-xs">
                  Nguồn mẫu
                </Label>
                <Select
                  id={`${baseId}-b-src`}
                  value={batchSourceFilter}
                  onChange={(e) =>
                    setBatchSourceFilter(e.target.value as AliquotSourceType | "")
                  }
                >
                  <option value="">Tất cả nguồn</option>
                  <option value="EQA_SAMPLE">Mẫu ngoại kiểm (EQA)</option>
                  <option value="REFERENCE_MATERIAL">Vật liệu chuẩn</option>
                  <option value="IN_HOUSE_POOL">Mẫu gộp nội bộ (Pool)</option>
                </Select>
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-b-status`} className="text-xs">
                  Trạng thái đợt
                </Label>
                <Select
                  id={`${baseId}-b-status`}
                  value={batchStatusFilter}
                  onChange={(e) =>
                    setBatchStatusFilter(
                      e.target.value as AliquotBatchStatus | "",
                    )
                  }
                >
                  <option value="">Tất cả trạng thái</option>
                  <option value="ACTIVE">Đang sử dụng</option>
                  <option value="COMPLETED">Hoàn thành</option>
                  <option value="ARCHIVED">Đã lưu trữ</option>
                </Select>
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-b-dept`} className="text-xs">
                  Khoa / Bộ phận
                </Label>
                <Select
                  id={`${baseId}-b-dept`}
                  value={batchDeptFilter}
                  onChange={(e) => setBatchDeptFilter(e.target.value)}
                >
                  <option value="">Tất cả khoa</option>
                  {IQC_DEPARTMENT_OPTIONS.map((d) => (
                    <option key={d.value} value={d.value}>
                      {d.label}
                    </option>
                  ))}
                </Select>
              </div>
            </div>
          </search>

          <div
            tabIndex={0}
            role="region"
            aria-label="Danh sách các đợt tách chiết mẫu nội kiểm"
            className="clinical-table-wrap max-h-[340px]"
          >
            <table className="clinical-table">
              <caption className="sr-only">
                Danh sách đợt tách chiết mẫu nội kiểm kèm thông số quy trình và tồn kho ống
              </caption>
              <thead>
                <tr>
                  <th scope="col">Mã đợt &amp; Nguồn</th>
                  <th scope="col">Sinh phẩm thử lại</th>
                  <th scope="col">Ngày tách / HSD</th>
                  <th scope="col">Thông số quy trình</th>
                  <th scope="col" className="num-col">
                    Ống sẵn / Tổng
                  </th>
                  <th scope="col">Trạng thái</th>
                  <th scope="col">Thao tác</th>
                </tr>
              </thead>
              <tbody>
                {batchesQuery.isError ? (
                  <tr>
                    <td colSpan={7} className="p-3">
                      <Alert variant="destructive">
                        <AlertCircle className="size-4" aria-hidden="true" />
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                          <span>
                            {extractApiErrorMessage(
                              batchesQuery.error,
                              "Không thể tải danh sách đợt tách chiết mẫu.",
                            )}
                          </span>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={() => void batchesQuery.refetch()}
                          >
                            Thử lại
                          </Button>
                        </AlertDescription>
                      </Alert>
                    </td>
                  </tr>
                ) : batchesQuery.isLoading ? (
                  <tr>
                    <td colSpan={7} className="py-6 text-center text-muted-foreground">
                      <span className="inline-flex items-center gap-2">
                        <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                        Đang tải danh sách đợt tách chiết…
                      </span>
                    </td>
                  </tr>
                ) : batches.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="py-6 text-center text-muted-foreground">
                      Chưa có đợt tách chiết mẫu nội kiểm nào khớp bộ lọc.
                    </td>
                  </tr>
                ) : (
                  batches.map((b) => {
                    const stMeta = ALIQUOT_BATCH_STATUS_META[b.status];
                    const processParts: string[] = [];
                    if (b.centrifuge_rpm !== null)
                      processParts.push(`${b.centrifuge_rpm} rpm`);
                    if (b.centrifuge_minutes !== null)
                      processParts.push(`${b.centrifuge_minutes} phút`);
                    if (b.aliquot_volume_ul !== null)
                      processParts.push(`${b.aliquot_volume_ul} µL`);
                    if (b.storage_temp_c !== null)
                      processParts.push(`${b.storage_temp_c}°C`);
                    return (
                      <tr key={b.id}>
                        <th scope="row" className="min-w-[190px]">
                          <div className="font-mono text-xs font-semibold text-foreground">
                            {b.batch_code}
                          </div>
                          <div className="text-[11px] text-muted-foreground">
                            {b.eqa_provider} · Đợt {b.eqa_round_code}
                          </div>
                          <div className="text-[11px] text-muted-foreground">
                            {ALIQUOT_SOURCE_LABELS[b.source_type]} ·{" "}
                            {formatDepartmentLabel(b.department)}
                          </div>
                        </th>
                        <td className="min-w-[160px] text-xs">
                          <div className="font-medium">{b.retest_reagent_name}</div>
                          {b.retest_reagent_lot ? (
                            <div className="text-[11px] text-muted-foreground">
                              Lô {b.retest_reagent_lot}
                              {b.retest_reagent_expiry
                                ? ` · HSD ${formatDateVn(b.retest_reagent_expiry)}`
                                : ""}
                            </div>
                          ) : null}
                        </td>
                        <td className="whitespace-nowrap text-xs tabular-nums">
                          <div>Tách: {formatDateVn(b.aliquot_date)}</div>
                          <div className="text-[11px] text-muted-foreground">
                            HSD: {formatDateVn(b.expiry_date)}
                          </div>
                        </td>
                        <td className="text-xs text-muted-foreground tabular-nums">
                          {processParts.length > 0 ? processParts.join(" · ") : "—"}
                        </td>
                        <td className="num-col">
                          <span className="font-semibold text-success">
                            {b.available_tubes}
                          </span>
                          <span className="text-muted-foreground">
                            {" "}
                            / {b.total_tubes}
                          </span>
                          <div className="text-[10px] text-muted-foreground">
                            Dùng: {b.used_tubes}
                          </div>
                        </td>
                        <td>
                          <Badge variant={stMeta.variant}>{stMeta.label}</Badge>
                        </td>
                        <td>
                          <div className="flex flex-wrap items-center gap-1">
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              onClick={() => setDetailBatchId(b.id)}
                              aria-label={`Xem chi tiết đợt ${b.batch_code}`}
                            >
                              <Eye className="size-3.5" aria-hidden="true" />
                              <span>Chi tiết</span>
                            </Button>
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              disabled={exportingBatchId !== null}
                              onClick={() => void handleExportBatchDocx(b)}
                              aria-label={`Xuất phiếu tách chiết ${b.batch_code} định dạng Word`}
                            >
                              {exportingBatchId === b.id ? (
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
                            {canWrite && !isViewer ? (
                              <>
                                <Button
                                  type="button"
                                  variant="default"
                                  size="sm"
                                  className="h-7 px-2 text-xs"
                                  disabled={b.status === "ARCHIVED"}
                                  onClick={() => openGenerateModal(b)}
                                  aria-label={`Sinh mã ống tự động cho đợt ${b.batch_code}`}
                                >
                                  <Sparkles className="size-3.5" aria-hidden="true" />
                                  <span>Sinh mã ống</span>
                                </Button>
                                <Button
                                  type="button"
                                  variant="ghost"
                                  size="icon"
                                  className="size-7"
                                  disabled={loadingEditBatchId === b.id}
                                  onClick={() => void openEditBatchDrawer(b.id)}
                                  aria-label={`Sửa đợt ${b.batch_code}`}
                                >
                                  {loadingEditBatchId === b.id ? (
                                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                                  ) : (
                                    <Edit3 className="size-3.5" aria-hidden="true" />
                                  )}
                                </Button>
                              </>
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
      {/* 2) KHO ỐNG LƯU TÁCH CHIẾT                                         */}
      {/* ================================================================= */}
      <Card>
        <CardHeader className="border-b border-border pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5">
              <CardTitle className="flex items-center gap-2 text-base">
                <TestTube2 className="size-4 text-primary" aria-hidden="true" />
                Kho ống lưu mẫu nội kiểm
                <Badge variant="outline" className="tabular-nums">
                  {tubesQuery.data?.total ?? 0} ống
                </Badge>
              </CardTitle>
              <CardDescription>
                Tra cứu ống chứng Dương (<code>/D</code>) và chứng Âm (<code>/A</code>)
                theo trạng thái; ống ở trạng thái <strong>Sẵn dùng</strong> có thể chọn
                trực tiếp khi lập Phiếu đánh giá IQC Định tính.
              </CardDescription>
            </div>
          </div>
        </CardHeader>

        <CardContent className="space-y-4 p-4">
          <search aria-label="Bộ lọc kho ống lưu tách chiết">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-5">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-t-search`} className="text-xs">
                  Tìm mã ống / mẫu / vị trí
                </Label>
                <Input
                  id={`${baseId}-t-search`}
                  type="search"
                  value={tubeSearch}
                  onChange={(e) => setTubeSearch(e.target.value)}
                  placeholder="EQA-01/D1, Tủ -20°C…"
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-t-batch`} className="text-xs">
                  Đợt tách chiết
                </Label>
                <Select
                  id={`${baseId}-t-batch`}
                  value={tubeBatchFilter}
                  onChange={(e) => setTubeBatchFilter(e.target.value)}
                >
                  <option value="">Tất cả đợt</option>
                  {(allBatchesQuery.data?.items ?? batches).map((b) => (
                    <option key={b.id} value={b.id}>
                      {b.batch_code} ({b.eqa_round_code})
                    </option>
                  ))}
                </Select>
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-t-type`} className="text-xs">
                  Loại chứng
                </Label>
                <Select
                  id={`${baseId}-t-type`}
                  value={tubeControlFilter}
                  onChange={(e) =>
                    setTubeControlFilter(
                      e.target.value as AliquotTubeControlType | "",
                    )
                  }
                >
                  <option value="">Tất cả</option>
                  <option value="POSITIVE">Chứng Dương (D)</option>
                  <option value="NEGATIVE">Chứng Âm (A)</option>
                </Select>
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-t-status`} className="text-xs">
                  Trạng thái ống
                </Label>
                <Select
                  id={`${baseId}-t-status`}
                  value={onlyUsableTubes ? "AVAILABLE" : tubeStatusFilter}
                  disabled={onlyUsableTubes}
                  onChange={(e) =>
                    setTubeStatusFilter(e.target.value as AliquotTubeStatus | "")
                  }
                >
                  <option value="">Tất cả</option>
                  <option value="AVAILABLE">Sẵn dùng</option>
                  <option value="USED">Đã dùng</option>
                  <option value="DISCARDED">Đã hủy</option>
                  <option value="EXPIRED">Hết hạn</option>
                </Select>
              </div>
              <div className="flex items-end pb-1">
                <label className="inline-flex min-h-[36px] cursor-pointer items-center gap-2 text-xs font-medium">
                  <input
                    type="checkbox"
                    checked={onlyUsableTubes}
                    onChange={(e) => setOnlyUsableTubes(e.target.checked)}
                    className="size-4 accent-primary"
                  />
                  <span>Chỉ ống sẵn dùng còn hạn</span>
                </label>
              </div>
            </div>
          </search>

          <div
            tabIndex={0}
            role="region"
            aria-label="Bảng danh sách kho ống lưu mẫu tách chiết"
            className="clinical-table-wrap max-h-[380px]"
          >
            <table className="clinical-table">
              <caption className="sr-only">
                Kho ống lưu mẫu nội kiểm sau tách chiết và trạng thái sử dụng
              </caption>
              <thead>
                <tr>
                  <th scope="col">Mã ống</th>
                  <th scope="col">Loại chứng</th>
                  <th scope="col">Đợt &amp; Mã mẫu gốc</th>
                  <th scope="col" className="num-col">
                    Thể tích
                  </th>
                  <th scope="col">Vị trí / HSD</th>
                  <th scope="col">Trạng thái</th>
                  <th scope="col">Sử dụng trong phiếu</th>
                  {canWrite && !isViewer ? <th scope="col">Thao tác</th> : null}
                </tr>
              </thead>
              <tbody>
                {tubesQuery.isError ? (
                  <tr>
                    <td
                      colSpan={canWrite && !isViewer ? 8 : 7}
                      className="p-3"
                    >
                      <Alert variant="destructive">
                        <AlertCircle className="size-4" aria-hidden="true" />
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                          <span>
                            {extractApiErrorMessage(
                              tubesQuery.error,
                              "Không thể tải danh sách kho ống lưu mẫu tách chiết.",
                            )}
                          </span>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={() => void tubesQuery.refetch()}
                          >
                            Thử lại
                          </Button>
                        </AlertDescription>
                      </Alert>
                    </td>
                  </tr>
                ) : tubesQuery.isLoading ? (
                  <tr>
                    <td
                      colSpan={canWrite && !isViewer ? 8 : 7}
                      className="py-6 text-center text-muted-foreground"
                    >
                      Đang tải kho ống lưu…
                    </td>
                  </tr>
                ) : tubes.length === 0 ? (
                  <tr>
                    <td
                      colSpan={canWrite && !isViewer ? 8 : 7}
                      className="py-6 text-center text-muted-foreground"
                    >
                      Chưa có ống mẫu nào khớp bộ lọc.
                    </td>
                  </tr>
                ) : (
                  tubes.map((t) => {
                    const ctMeta = ALIQUOT_CONTROL_TYPE_META[t.control_type];
                    const stMeta = ALIQUOT_TUBE_STATUS_META[t.status];
                    return (
                      <tr key={t.id}>
                        <th scope="row" className="font-mono text-xs font-semibold">
                          {t.tube_code}
                        </th>
                        <td>
                          <Badge variant={ctMeta.variant}>{ctMeta.label}</Badge>
                        </td>
                        <td className="text-xs">
                          <div className="font-medium">{t.eqa_sample_code}</div>
                          <div className="text-[11px] text-muted-foreground font-mono">
                            {t.batch_code ?? "—"}
                          </div>
                        </td>
                        <td className="num-col">
                          {formatFiniteNumber(t.volume_ul, 1, " µL")}
                        </td>
                        <td className="text-xs">
                          <div>{t.storage_location ?? "—"}</div>
                          <div className="text-[11px] text-muted-foreground tabular-nums">
                            HSD: {formatDateVn(t.expiry_date)}
                          </div>
                        </td>
                        <td>
                          <Badge variant={stMeta.variant}>{stMeta.label}</Badge>
                        </td>
                        <td className="text-xs">
                          {t.used_in_record_code ? (
                            <div>
                              <span className="font-mono font-medium text-super">
                                {t.used_in_record_code}
                              </span>
                              <div className="text-[11px] text-muted-foreground tabular-nums">
                                {t.used_by_name ?? ""}
                                {t.used_at ? ` · ${formatDateTimeVn(t.used_at)}` : ""}
                              </div>
                            </div>
                          ) : t.status_note ? (
                            <span className="text-muted-foreground">
                              {t.status_note}
                            </span>
                          ) : (
                            "—"
                          )}
                        </td>
                        {canWrite && !isViewer ? (
                          <td>
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              onClick={() => openTubeStatusModal(t)}
                              aria-label={`Cập nhật trạng thái ống ${t.tube_code}`}
                            >
                              Cập nhật
                            </Button>
                          </td>
                        ) : null}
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
      {/* RIGHT DRAWER (720px) TẠO / SỬA ĐỢT TÁCH CHIẾT                     */}
      {/* ================================================================= */}
      {canWrite && !isViewer ? (
      <RightDrawer
        open={formDrawerOpen}
        onClose={closeBatchFormDrawer}
        title={
          editingBatchId
            ? `Cập nhật đợt tách chiết ${form.batch_code}`
            : "Tạo đợt tách chiết mẫu nội kiểm mới"
        }
        description="Ghi nhận nguồn mẫu đối chiếu, thông số quy trình cấu hình động (ly tâm, thể tích µL, nhiệt độ °C) và dự kiến số ống sinh mã."
        size="lg"
        preventClose={saveBatchMutation.isPending}
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={saveBatchMutation.isPending}
              onClick={closeBatchFormDrawer}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              form={`${baseId}-batch-form`}
              size="sm"
              disabled={saveBatchMutation.isPending}
            >
              {saveBatchMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : null}
              <span>{editingBatchId ? "Lưu cập nhật" : "Tạo đợt tách chiết"}</span>
            </Button>
          </>
        }
      >
        <form
          id={`${baseId}-batch-form`}
          className="space-y-5"
          onSubmit={(e) => {
            e.preventDefault();
            if (saveBatchMutation.isPending) return;
            setFormError(null);
            saveBatchMutation.mutate();
          }}
        >
          {formError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>{formError}</AlertDescription>
            </Alert>
          ) : null}

          <Alert>
            <AlertDescription>
              <strong>Bảo mật thông tin người bệnh:</strong> Tuyệt đối không nhập họ tên,
              mã định danh, CCCD hay số điện thoại bệnh nhân vào ghi chú hoặc thông số đợt
              tách chiết.
            </AlertDescription>
          </Alert>

          {/* Nhóm 1: Nguồn mẫu & Sinh phẩm */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            {!editingBatchId ? (
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-f-code`} className="text-xs">
                  Mã đợt (để trống để tự sinh)
                </Label>
                <Input
                  id={`${baseId}-f-code`}
                  value={form.batch_code}
                  maxLength={64}
                  placeholder="TC-20261208-0001"
                  onChange={(e) =>
                    setForm((p) => ({ ...p, batch_code: e.target.value }))
                  }
                />
              </div>
            ) : (
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-f-status`} className="text-xs">
                  Trạng thái đợt
                </Label>
                <Select
                  id={`${baseId}-f-status`}
                  value={form.status}
                  onChange={(e) =>
                    setForm((p) => ({
                      ...p,
                      status: e.target.value as AliquotBatchStatus,
                    }))
                  }
                >
                  <option value="ACTIVE">Đang sử dụng</option>
                  <option value="COMPLETED">Hoàn thành</option>
                  <option value="ARCHIVED">Đã lưu trữ</option>
                </Select>
              </div>
            )}

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-src`} className="text-xs">
                Nguồn mẫu
              </Label>
              <Select
                id={`${baseId}-f-src`}
                value={form.source_type}
                disabled={Boolean(editingBatchId)}
                onChange={(e) =>
                  setForm((p) => ({
                    ...p,
                    source_type: e.target.value as AliquotSourceType,
                  }))
                }
              >
                <option value="EQA_SAMPLE">Mẫu ngoại kiểm (EQA)</option>
                <option value="REFERENCE_MATERIAL">Vật liệu chuẩn</option>
                <option value="IN_HOUSE_POOL">Mẫu gộp nội bộ (Pool)</option>
              </Select>
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-dept`} className="text-xs">
                Khoa / Bộ phận
              </Label>
              <Select
                id={`${baseId}-f-dept`}
                value={form.department}
                disabled={Boolean(editingBatchId)}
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

            <div className="space-y-1 sm:col-span-2">
              <Label htmlFor={`${baseId}-f-prov`} className="text-xs">
                Đơn vị ngoại kiểm / Nhà cung cấp{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-f-prov`}
                required
                disabled={Boolean(editingBatchId)}
                maxLength={200}
                value={form.eqa_provider}
                onChange={(e) =>
                  setForm((p) => ({ ...p, eqa_provider: e.target.value }))
                }
                placeholder="Ví dụ: TT Kiểm chuẩn XN TP.HCM, VEQAS, RIQAS…"
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-round`} className="text-xs">
                Mã đợt ngoại kiểm{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-f-round`}
                required
                disabled={Boolean(editingBatchId)}
                maxLength={64}
                value={form.eqa_round_code}
                onChange={(e) =>
                  setForm((p) => ({ ...p, eqa_round_code: e.target.value }))
                }
                placeholder="EQA-2026-Q4"
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-eqadate`} className="text-xs">
                Ngày trả KQ ngoại kiểm
              </Label>
              <Input
                id={`${baseId}-f-eqadate`}
                type="date"
                value={form.eqa_result_date}
                onChange={(e) =>
                  setForm((p) => ({ ...p, eqa_result_date: e.target.value }))
                }
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-date`} className="text-xs">
                Ngày tách chiết{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-f-date`}
                type="date"
                required
                disabled={Boolean(editingBatchId)}
                value={form.aliquot_date}
                onChange={(e) =>
                  setForm((p) => ({ ...p, aliquot_date: e.target.value }))
                }
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-exp`} className="text-xs">
                HSD mẫu sau tách chiết
              </Label>
              <Input
                id={`${baseId}-f-exp`}
                type="date"
                min={form.aliquot_date || undefined}
                value={form.expiry_date}
                onChange={(e) =>
                  setForm((p) => ({ ...p, expiry_date: e.target.value }))
                }
              />
            </div>

            <div className="space-y-1 sm:col-span-2">
              <Label htmlFor={`${baseId}-f-reagent`} className="text-xs">
                Sinh phẩm thử lại{" "}
                <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Input
                id={`${baseId}-f-reagent`}
                required
                maxLength={200}
                value={form.retest_reagent_name}
                onChange={(e) =>
                  setForm((p) => ({
                    ...p,
                    retest_reagent_name: e.target.value,
                  }))
                }
                placeholder="Ví dụ: Test nhanh HBsAg Determine / Dengue NS1…"
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-rlot`} className="text-xs">
                Số lô sinh phẩm thử lại
              </Label>
              <Input
                id={`${baseId}-f-rlot`}
                maxLength={64}
                value={form.retest_reagent_lot}
                onChange={(e) =>
                  setForm((p) => ({
                    ...p,
                    retest_reagent_lot: e.target.value,
                  }))
                }
                placeholder="LOT-HBS-2609"
              />
            </div>

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-rexp`} className="text-xs">
                HSD sinh phẩm thử lại
              </Label>
              <Input
                id={`${baseId}-f-rexp`}
                type="date"
                value={form.retest_reagent_expiry}
                onChange={(e) =>
                  setForm((p) => ({
                    ...p,
                    retest_reagent_expiry: e.target.value,
                  }))
                }
              />
            </div>

            {!editingBatchId ? (
              <>
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-f-eq`} className="text-xs">
                    Thiết bị liên quan (tùy chọn)
                  </Label>
                  <Select
                    id={`${baseId}-f-eq`}
                    value={form.equipment_id}
                    onChange={(e) =>
                      setForm((p) => ({ ...p, equipment_id: e.target.value }))
                    }
                  >
                    <option value="">— Không gắn máy —</option>
                    {equipmentOptions.map((eq) => (
                      <option key={eq.id} value={eq.id}>
                        {eq.name}
                      </option>
                    ))}
                  </Select>
                </div>

                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-f-test`} className="text-xs">
                    Xét nghiệm liên quan (tùy chọn)
                  </Label>
                  <Select
                    id={`${baseId}-f-test`}
                    value={form.test_id}
                    onChange={(e) =>
                      setForm((p) => ({ ...p, test_id: e.target.value }))
                    }
                  >
                    <option value="">— Không gắn danh mục XN —</option>
                    {testOptions.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.code} — {t.name}
                      </option>
                    ))}
                  </Select>
                </div>
              </>
            ) : null}
          </div>

          {/* Nhóm 2: Thông số quy trình động */}
          <fieldset className="space-y-3 rounded-md border border-border bg-background p-3.5">
            <legend className="px-1 text-xs font-semibold text-foreground">
              Thông số quy trình tách chiết &amp; bảo quản (cấu hình động)
            </legend>
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-f-rpm`} className="text-xs">
                  Ly tâm (rpm)
                </Label>
                <Input
                  id={`${baseId}-f-rpm`}
                  type="number"
                  min={0}
                  max={100000}
                  value={form.centrifuge_rpm}
                  onChange={(e) =>
                    setForm((p) => ({ ...p, centrifuge_rpm: e.target.value }))
                  }
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-f-min`} className="text-xs">
                  Thời gian (phút)
                </Label>
                <Input
                  id={`${baseId}-f-min`}
                  type="number"
                  step="0.5"
                  min={0}
                  max={1440}
                  value={form.centrifuge_minutes}
                  onChange={(e) =>
                    setForm((p) => ({
                      ...p,
                      centrifuge_minutes: e.target.value,
                    }))
                  }
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-f-vol`} className="text-xs">
                  Thể tích (µL)
                </Label>
                <Input
                  id={`${baseId}-f-vol`}
                  type="number"
                  step="0.01"
                  min={0.01}
                  max={1000000}
                  value={form.aliquot_volume_ul}
                  onChange={(e) =>
                    setForm((p) => ({
                      ...p,
                      aliquot_volume_ul: e.target.value,
                    }))
                  }
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-f-temp`} className="text-xs">
                  Nhiệt độ lưu (°C)
                </Label>
                <Input
                  id={`${baseId}-f-temp`}
                  type="number"
                  step="0.5"
                  min={-196}
                  max={60}
                  value={form.storage_temp_c}
                  onChange={(e) =>
                    setForm((p) => ({ ...p, storage_temp_c: e.target.value }))
                  }
                />
              </div>
            </div>

            {!editingBatchId ? (
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-f-loc`} className="text-xs">
                  Vị trí bảo quản mặc định (áp dụng khi bật tự động sinh ống ngay)
                </Label>
                <Input
                  id={`${baseId}-f-loc`}
                  maxLength={200}
                  value={form.storage_location}
                  onChange={(e) =>
                    setForm((p) => ({ ...p, storage_location: e.target.value }))
                  }
                  placeholder="Ví dụ: Tủ âm sâu -20°C · Hộp 2 · Khay A"
                />
              </div>
            ) : null}

            <div className="space-y-1">
              <Label htmlFor={`${baseId}-f-pnote`} className="text-xs">
                Ghi chú quy trình (tùy chọn, không nhập thông tin bệnh nhân)
              </Label>
              <Textarea
                id={`${baseId}-f-pnote`}
                rows={2}
                maxLength={1000}
                value={form.process_notes}
                onChange={(e) =>
                  setForm((p) => ({ ...p, process_notes: e.target.value }))
                }
                placeholder="Ghi chú thao tác rã đông, trộn đều, tránh tạo bọt…"
              />
            </div>

            {/* Thông số mở rộng động (extra_params_json) */}
            <div className="space-y-2 border-t border-border pt-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-medium text-foreground">
                  Thông số bổ sung tùy phòng / sinh phẩm (tùy chọn)
                </span>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-7 px-2 text-xs"
                  onClick={() =>
                    setForm((p) => ({
                      ...p,
                      extraParams: [
                        ...p.extraParams,
                        { uid: makeUid(), key: "", value: "" },
                      ],
                    }))
                  }
                >
                  <Plus className="size-3.5" aria-hidden="true" />
                  <span>Thêm thông số</span>
                </Button>
              </div>
              {form.extraParams.map((ep, idx) => (
                <div key={ep.uid} className="grid grid-cols-[1fr_1fr_auto] items-center gap-2">
                  <Input
                    aria-label={`Tên thông số bổ sung ${idx + 1}`}
                    placeholder="Tên thông số (VD: Chất bảo quản)"
                    value={ep.key}
                    onChange={(e) =>
                      setForm((p) => ({
                        ...p,
                        extraParams: p.extraParams.map((x) =>
                          x.uid === ep.uid ? { ...x, key: e.target.value } : x,
                        ),
                      }))
                    }
                    className="h-8 text-xs"
                  />
                  <Input
                    aria-label={`Giá trị thông số bổ sung ${idx + 1}`}
                    placeholder="Giá trị (VD: Sodium Azide 0.05%)"
                    value={ep.value}
                    onChange={(e) =>
                      setForm((p) => ({
                        ...p,
                        extraParams: p.extraParams.map((x) =>
                          x.uid === ep.uid ? { ...x, value: e.target.value } : x,
                        ),
                      }))
                    }
                    className="h-8 text-xs"
                  />
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    className="size-8 shrink-0 text-destructive"
                    onClick={() =>
                      setForm((p) => ({
                        ...p,
                        extraParams: p.extraParams.filter(
                          (x) => x.uid !== ep.uid,
                        ),
                      }))
                    }
                    aria-label={`Xóa thông số bổ sung ${idx + 1}`}
                  >
                    <Trash2 className="size-3.5" aria-hidden="true" />
                  </Button>
                </div>
              ))}
            </div>
          </fieldset>

          {/* Nhóm 3: Bảng đối chiếu kết quả mẫu ngoại kiểm */}
          <fieldset className="space-y-2.5 rounded-md border border-border bg-background p-3.5">
            <legend className="px-1 text-xs font-semibold text-foreground">
              Bảng đối chiếu kết quả gốc vs thử lại &amp; Dự kiến số ống
            </legend>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-[11px] text-muted-foreground">
                {editingBatchId
                  ? "Các dòng đã lưu được cập nhật trực tiếp theo mã mẫu; bạn có thể thêm dòng đối chiếu mới."
                  : "Có thể bỏ trống nếu đợt tách chiết từ mẫu gộp nội bộ / vật liệu chuẩn không kèm bảng đối chiếu."}
              </span>
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-7 px-2 text-xs"
                onClick={() =>
                  setForm((p) => ({
                    ...p,
                    comparisons: [...p.comparisons, emptyComparisonRow()],
                  }))
                }
              >
                <Plus className="size-3.5" aria-hidden="true" />
                <span>Thêm mẫu đối chiếu</span>
              </Button>
            </div>

            {form.comparisons.map((row, idx) => (
              <div
                key={row.uid}
                className="space-y-2 rounded-md border border-border bg-card p-3"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-semibold text-foreground">
                    Mẫu đối chiếu #{idx + 1}
                    {row.persisted ? (
                      <span className="ml-1.5 font-normal text-muted-foreground">
                        (đã lưu)
                      </span>
                    ) : null}
                  </span>
                  {!row.persisted ? (
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      className="h-7 px-2 text-xs text-destructive"
                      onClick={() =>
                        setForm((p) => ({
                          ...p,
                          comparisons: p.comparisons.filter(
                            (x) => x.uid !== row.uid,
                          ),
                        }))
                      }
                    >
                      <Trash2 className="size-3.5" aria-hidden="true" />
                      <span>Xóa dòng</span>
                    </Button>
                  ) : null}
                </div>

                <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                  <div className="space-y-1">
                    <Label
                      htmlFor={`${baseId}-c-code-${row.uid}`}
                      className="text-[11px]"
                    >
                      Mã mẫu ngoại kiểm (không dùng | / \)
                    </Label>
                    <Input
                      id={`${baseId}-c-code-${row.uid}`}
                      value={row.eqa_sample_code}
                      placeholder="EQA-HBV-01"
                      className="h-8 text-xs"
                      onChange={(e) =>
                        setForm((p) => ({
                          ...p,
                          comparisons: p.comparisons.map((x) =>
                            x.uid === row.uid
                              ? { ...x, eqa_sample_code: e.target.value }
                              : x,
                          ),
                        }))
                      }
                    />
                  </div>
                  <div className="space-y-1">
                    <Label
                      htmlFor={`${baseId}-c-role-${row.uid}`}
                      className="text-[11px]"
                    >
                      Vai trò mẫu
                    </Label>
                    <Select
                      id={`${baseId}-c-role-${row.uid}`}
                      value={row.sample_role}
                      className="h-8 text-xs"
                      onChange={(e) =>
                        setForm((p) => ({
                          ...p,
                          comparisons: p.comparisons.map((x) =>
                            x.uid === row.uid
                              ? {
                                  ...x,
                                  sample_role: e.target
                                    .value as AliquotSampleRole,
                                }
                              : x,
                          ),
                        }))
                      }
                    >
                      <option value="POSITIVE">Chứng Dương</option>
                      <option value="NEGATIVE">Chứng Âm</option>
                      <option value="MIXED">Hỗn hợp (Dương &amp; Âm)</option>
                    </Select>
                  </div>
                  <div className="flex items-end pb-1">
                    <label className="inline-flex cursor-pointer items-center gap-2 text-xs">
                      <input
                        type="checkbox"
                        checked={row.is_concordant}
                        onChange={(e) =>
                          setForm((p) => ({
                            ...p,
                            comparisons: p.comparisons.map((x) =>
                              x.uid === row.uid
                                ? { ...x, is_concordant: e.target.checked }
                                : x,
                            ),
                          }))
                        }
                        className="size-4 accent-primary"
                      />
                      <span>Kết quả tương đồng</span>
                    </label>
                  </div>

                  <div className="space-y-1">
                    <Label
                      htmlFor={`${baseId}-c-prov-${row.uid}`}
                      className="text-[11px]"
                    >
                      Kết quả đơn vị ngoại kiểm
                    </Label>
                    <Input
                      id={`${baseId}-c-prov-${row.uid}`}
                      value={row.provider_result}
                      className="h-8 text-xs"
                      onChange={(e) =>
                        setForm((p) => ({
                          ...p,
                          comparisons: p.comparisons.map((x) =>
                            x.uid === row.uid
                              ? { ...x, provider_result: e.target.value }
                              : x,
                          ),
                        }))
                      }
                    />
                  </div>
                  <div className="space-y-1">
                    <Label
                      htmlFor={`${baseId}-c-ret-${row.uid}`}
                      className="text-[11px]"
                    >
                      Kết quả thử lại tại PXN
                    </Label>
                    <Input
                      id={`${baseId}-c-ret-${row.uid}`}
                      value={row.retest_result}
                      className="h-8 text-xs"
                      onChange={(e) =>
                        setForm((p) => ({
                          ...p,
                          comparisons: p.comparisons.map((x) =>
                            x.uid === row.uid
                              ? { ...x, retest_result: e.target.value }
                              : x,
                          ),
                        }))
                      }
                    />
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <div className="space-y-1">
                      <Label
                        htmlFor={`${baseId}-c-pos-${row.uid}`}
                        className="text-[11px]"
                      >
                        Số ống Dương (D)
                      </Label>
                      <Input
                        id={`${baseId}-c-pos-${row.uid}`}
                        type="number"
                        min={0}
                        max={200}
                        value={row.positive_tube_count}
                        className="h-8 text-xs"
                        onChange={(e) =>
                          setForm((p) => ({
                            ...p,
                            comparisons: p.comparisons.map((x) =>
                              x.uid === row.uid
                                ? { ...x, positive_tube_count: e.target.value }
                                : x,
                            ),
                          }))
                        }
                      />
                    </div>
                    <div className="space-y-1">
                      <Label
                        htmlFor={`${baseId}-c-neg-${row.uid}`}
                        className="text-[11px]"
                      >
                        Số ống Âm (A)
                      </Label>
                      <Input
                        id={`${baseId}-c-neg-${row.uid}`}
                        type="number"
                        min={0}
                        max={200}
                        value={row.negative_tube_count}
                        className="h-8 text-xs"
                        onChange={(e) =>
                          setForm((p) => ({
                            ...p,
                            comparisons: p.comparisons.map((x) =>
                              x.uid === row.uid
                                ? { ...x, negative_tube_count: e.target.value }
                                : x,
                            ),
                          }))
                        }
                      />
                    </div>
                  </div>
                </div>
              </div>
            ))}

            {!editingBatchId ? (
              <label className="flex min-h-[34px] cursor-pointer items-center gap-2 pt-1 text-xs font-medium text-primary">
                <input
                  type="checkbox"
                  checked={form.auto_generate_tubes}
                  onChange={(e) =>
                    setForm((p) => ({
                      ...p,
                      auto_generate_tubes: e.target.checked,
                    }))
                  }
                  className="size-4 accent-primary"
                />
                <span>
                  Tự động sinh mã ống lưu ngay sau khi tạo đợt (theo số ống D/A đã khai báo)
                </span>
              </label>
            ) : null}
          </fieldset>
        </form>
      </RightDrawer>
      ) : null}

      {/* ================================================================= */}
      {/* RIGHT DRAWER (720px) CHI TIẾT ĐỢT TÁCH CHIẾT                      */}
      {/* ================================================================= */}
      <RightDrawer
        open={Boolean(detailBatchId)}
        onClose={() => setDetailBatchId(null)}
        title={
          detailQuery.data
            ? `Đợt tách chiết ${detailQuery.data.batch.batch_code}`
            : "Chi tiết đợt tách chiết"
        }
        description={
          detailQuery.data
            ? `${detailQuery.data.batch.eqa_provider} · Đợt ${detailQuery.data.batch.eqa_round_code}`
            : undefined
        }
        size="lg"
        badge={
          detailQuery.data ? (
            <Badge
              variant={
                ALIQUOT_BATCH_STATUS_META[detailQuery.data.batch.status].variant
              }
            >
              {ALIQUOT_BATCH_STATUS_META[detailQuery.data.batch.status].label}
            </Badge>
          ) : undefined
        }
        footer={
          detailQuery.data &&
          canWrite &&
          !isViewer &&
          detailQuery.data.batch.status !== "ARCHIVED" ? (
            <Button
              type="button"
              size="sm"
              onClick={() => openGenerateModal(detailQuery.data!.batch)}
            >
              <Sparkles className="size-3.5" aria-hidden="true" />
              <span>Sinh mã ống tự động</span>
            </Button>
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
                  "Không thể tải chi tiết đợt tách chiết.",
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
            <span>Đang tải chi tiết đợt tách chiết…</span>
          </div>
        ) : detailQuery.data ? (
          <div className="space-y-5 text-xs">
            <div className="grid grid-cols-2 gap-3 rounded-md border border-border bg-background p-3 sm:grid-cols-4">
              <div>
                <div className="text-muted-foreground">Ngày tách chiết</div>
                <div className="font-semibold tabular-nums">
                  {formatDateVn(detailQuery.data.batch.aliquot_date)}
                </div>
              </div>
              <div>
                <div className="text-muted-foreground">Hạn sử dụng</div>
                <div className="font-semibold tabular-nums">
                  {formatDateVn(detailQuery.data.batch.expiry_date)}
                </div>
              </div>
              <div>
                <div className="text-muted-foreground">Thể tích / Nhiệt độ</div>
                <div className="font-semibold tabular-nums">
                  {formatFiniteNumber(
                    detailQuery.data.batch.aliquot_volume_ul,
                    1,
                    " µL",
                  )}{" "}
                  ·{" "}
                  {formatFiniteNumber(
                    detailQuery.data.batch.storage_temp_c,
                    1,
                    "°C",
                  )}
                </div>
              </div>
              <div>
                <div className="text-muted-foreground">Ly tâm</div>
                <div className="font-semibold tabular-nums">
                  {detailQuery.data.batch.centrifuge_rpm !== null
                    ? `${detailQuery.data.batch.centrifuge_rpm} rpm`
                    : "—"}{" "}
                  ·{" "}
                  {formatFiniteNumber(
                    detailQuery.data.batch.centrifuge_minutes,
                    1,
                    " phút",
                  )}
                </div>
              </div>
              <div className="col-span-2 sm:col-span-4">
                <div className="text-muted-foreground">Sinh phẩm thử lại</div>
                <div className="font-medium">
                  {detailQuery.data.batch.retest_reagent_name}
                  {detailQuery.data.batch.retest_reagent_lot
                    ? ` · Lô ${detailQuery.data.batch.retest_reagent_lot}`
                    : ""}
                  {detailQuery.data.batch.retest_reagent_expiry
                    ? ` · HSD ${formatDateVn(detailQuery.data.batch.retest_reagent_expiry)}`
                    : ""}
                </div>
              </div>
              {detailQuery.data.batch.process_notes ? (
                <div className="col-span-2 sm:col-span-4">
                  <div className="text-muted-foreground">Ghi chú quy trình</div>
                  <div className="whitespace-pre-wrap text-foreground">
                    {detailQuery.data.batch.process_notes}
                  </div>
                </div>
              ) : null}
            </div>

            {Object.keys(detailQuery.data.batch.extra_params_json ?? {}).length >
            0 ? (
              <div className="space-y-1">
                <h3 className="font-semibold text-foreground">
                  Thông số bổ sung
                </h3>
                <div className="flex flex-wrap gap-1.5">
                  {Object.entries(detailQuery.data.batch.extra_params_json).map(
                    ([k, v]) => (
                      <Badge key={k} variant="outline">
                        {k}: {typeof v === "string" ? v : JSON.stringify(v)}
                      </Badge>
                    ),
                  )}
                </div>
              </div>
            ) : null}

            <div className="space-y-1.5">
              <h3 className="font-semibold text-foreground">
                Bảng đối chiếu mẫu ngoại kiểm ({detailQuery.data.comparisons.length})
              </h3>
              <div tabIndex={0} role="region" aria-label="Bảng đối chiếu trong đợt" className="clinical-table-wrap">
                <table className="clinical-table">
                  <caption className="sr-only">
                    Bảng đối chiếu kết quả mẫu ngoại kiểm và kết quả thử lại trong đợt tách chiết
                  </caption>
                  <thead>
                    <tr>
                      <th scope="col">Mã mẫu</th>
                      <th scope="col">Vai trò</th>
                      <th scope="col">KQ Ngoại kiểm</th>
                      <th scope="col">KQ Thử lại</th>
                      <th scope="col">Tương đồng</th>
                      <th scope="col" className="num-col">
                        Dự kiến (D / A)
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {detailQuery.data.comparisons.length === 0 ? (
                      <tr>
                        <td colSpan={6} className="py-4 text-center text-muted-foreground">
                          Chưa khai báo mẫu đối chiếu.
                        </td>
                      </tr>
                    ) : (
                      detailQuery.data.comparisons.map((c) => (
                        <tr key={c.id}>
                          <th scope="row" className="font-mono font-semibold">
                            {c.eqa_sample_code}
                          </th>
                          <td>{ALIQUOT_SAMPLE_ROLE_LABELS[c.sample_role]}</td>
                          <td>{c.provider_result}</td>
                          <td>{c.retest_result}</td>
                          <td>
                            <Badge variant={c.is_concordant ? "success" : "destructive"}>
                              {c.is_concordant ? "Tương đồng" : "Lệch"}
                            </Badge>
                          </td>
                          <td className="num-col">
                            {c.positive_tube_count}D / {c.negative_tube_count}A
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>

            <div className="space-y-1.5">
              <h3 className="font-semibold text-foreground">
                Danh sách ống đã sinh ({detailQuery.data.tubes.length})
              </h3>
              <div tabIndex={0} role="region" aria-label="Danh sách ống trong đợt" className="clinical-table-wrap max-h-[260px]">
                <table className="clinical-table">
                  <caption className="sr-only">
                    Danh sách mã ống mẫu nội kiểm đã sinh trong đợt tách chiết
                  </caption>
                  <thead>
                    <tr>
                      <th scope="col">Mã ống</th>
                      <th scope="col">Loại</th>
                      <th scope="col">Vị trí</th>
                      <th scope="col">Trạng thái</th>
                    </tr>
                  </thead>
                  <tbody>
                    {detailQuery.data.tubes.length === 0 ? (
                      <tr>
                        <td colSpan={4} className="py-4 text-center text-muted-foreground">
                          Chưa sinh ống lưu nào cho đợt này.
                        </td>
                      </tr>
                    ) : (
                      detailQuery.data.tubes.map((tb) => (
                        <tr key={tb.id}>
                          <th scope="row" className="font-mono font-semibold">
                            {tb.tube_code}
                          </th>
                          <td>
                            <Badge
                              variant={
                                ALIQUOT_CONTROL_TYPE_META[tb.control_type].variant
                              }
                            >
                              {ALIQUOT_CONTROL_TYPE_META[tb.control_type].label}
                            </Badge>
                          </td>
                          <td>{tb.storage_location ?? "—"}</td>
                          <td>
                            <Badge variant={ALIQUOT_TUBE_STATUS_META[tb.status].variant}>
                              {ALIQUOT_TUBE_STATUS_META[tb.status].label}
                            </Badge>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        ) : null}
      </RightDrawer>

      {/* ================================================================= */}
      {/* MODAL SINH MÃ ỐNG TỰ ĐỘNG ([Mã ngoại kiểm]/D1..Dn & A1..An)       */}
      {/* ================================================================= */}
      {canWrite && !isViewer ? (
        <>
      <ModalDialog
        open={Boolean(genBatch)}
        onClose={closeGenerateModal}
        title="Sinh mã ống tách chiết tự động"
        description={
          genBatch
            ? `Đợt ${genBatch.batch_code} — mã ống được cấp nối tiếp trên máy chủ chống trùng lặp (tối đa 200 ống/lần).`
            : ""
        }
        preventClose={generateTubesMutation.isPending}
      >
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (generateTubesMutation.isPending) return;
            generateTubesMutation.mutate();
          }}
        >
          {generateTubesMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  generateTubesMutation.error,
                  "Không thể sinh mã ống tự động.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}

          <fieldset className="space-y-2">
            <legend className="text-xs font-semibold text-foreground">
              Phương thức sinh mã ống
            </legend>
            <label className="flex cursor-pointer items-start gap-2 rounded-md border border-border p-2.5 text-xs">
              <input
                type="radio"
                name={`${baseId}-gen-mode`}
                checked={genMode === "auto"}
                disabled={(genBatch?.comparisons_count ?? 0) === 0}
                onChange={() => setGenMode("auto")}
                className="mt-0.5 size-4 accent-primary"
              />
              <span>
                <strong className="block text-foreground">
                  Tự động theo bảng đối chiếu của đợt (
                  {genBatch?.comparisons_count ?? 0} mẫu)
                </strong>
                <span className="text-muted-foreground">
                  Sinh đúng số ống Dương (D) &amp; Âm (A) đã khai báo trong bảng đối chiếu.
                </span>
              </span>
            </label>
            <label className="flex cursor-pointer items-start gap-2 rounded-md border border-border p-2.5 text-xs">
              <input
                type="radio"
                name={`${baseId}-gen-mode`}
                checked={genMode === "custom"}
                onChange={() => setGenMode("custom")}
                className="mt-0.5 size-4 accent-primary"
              />
              <span>
                <strong className="block text-foreground">
                  Tùy chỉnh mã mẫu &amp; số lượng ống sinh thêm
                </strong>
                <span className="text-muted-foreground">
                  Chọn mã mẫu gốc, số lượng ống chứng Dương (D) và chứng Âm (A).
                </span>
              </span>
            </label>
          </fieldset>

          {genMode === "custom" ? (
            <div className="space-y-3 rounded-md border border-border bg-background p-3">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-g-code`} className="text-xs">
                  Mã mẫu ngoại kiểm gốc{" "}
                  <span aria-hidden="true" className="text-destructive">*</span>
                </Label>
                <Input
                  id={`${baseId}-g-code`}
                  required
                  value={genSampleCode}
                  onChange={(e) => setGenSampleCode(e.target.value)}
                  placeholder="Ví dụ: EQA-HBS-01 (không chứa |, /, \)"
                />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-g-pos`} className="text-xs">
                    Số ống Chứng Dương (/D)
                  </Label>
                  <Input
                    id={`${baseId}-g-pos`}
                    type="number"
                    min={0}
                    max={200}
                    value={genPosCount}
                    onChange={(e) => setGenPosCount(e.target.value)}
                  />
                </div>
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-g-neg`} className="text-xs">
                    Số ống Chứng Âm (/A)
                  </Label>
                  <Input
                    id={`${baseId}-g-neg`}
                    type="number"
                    min={0}
                    max={200}
                    value={genNegCount}
                    onChange={(e) => setGenNegCount(e.target.value)}
                  />
                </div>
              </div>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-g-vol`} className="text-xs">
                    Thể tích (µL)
                  </Label>
                  <Input
                    id={`${baseId}-g-vol`}
                    type="number"
                    step="0.01"
                    min={0.01}
                    max={1000000}
                    value={genVolumeUl}
                    onChange={(e) => setGenVolumeUl(e.target.value)}
                  />
                </div>
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-g-exp`} className="text-xs">
                    Hạn dùng
                  </Label>
                  <Input
                    id={`${baseId}-g-exp`}
                    type="date"
                    value={genExpiryDate}
                    onChange={(e) => setGenExpiryDate(e.target.value)}
                  />
                </div>
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-g-loc`} className="text-xs">
                    Vị trí lưu
                  </Label>
                  <Input
                    id={`${baseId}-g-loc`}
                    value={genStorageLoc}
                    onChange={(e) => setGenStorageLoc(e.target.value)}
                    placeholder="Hộp 1 · -20°C"
                  />
                </div>
              </div>
              <div className="rounded bg-card px-2.5 py-1.5 text-xs text-muted-foreground">
                Mẫu mã dự kiến:{" "}
                <code className="font-mono font-semibold text-foreground">
                  {previewCodeSample}
                </code>
              </div>
            </div>
          ) : null}

          <div className="flex items-center justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-dialog-autofocus=""
              disabled={generateTubesMutation.isPending}
              onClick={closeGenerateModal}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              size="sm"
              disabled={generateTubesMutation.isPending}
            >
              {generateTubesMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : (
                <Sparkles className="size-3.5" aria-hidden="true" />
              )}
              <span>Sinh mã ống</span>
            </Button>
          </div>
        </form>
      </ModalDialog>

      {/* ================================================================= */}
      {/* MODAL CẬP NHẬT TRẠNG THÁI ỐNG LƯU                                 */}
      {/* ================================================================= */}
      <ModalDialog
        open={Boolean(tubeTarget)}
        onClose={closeTubeStatusModal}
        title={
          tubeTarget
            ? `Cập nhật ống ${tubeTarget.tube_code}`
            : "Cập nhật trạng thái ống"
        }
        description="Ống đã sử dụng không thể hoàn; ống đã hủy hoặc hết hạn không thể khôi phục về Sẵn dùng."
        preventClose={updateTubeStatusMutation.isPending}
      >
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (updateTubeStatusMutation.isPending) return;
            updateTubeStatusMutation.mutate();
          }}
        >
          {updateTubeStatusMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  updateTubeStatusMutation.error,
                  "Không thể cập nhật trạng thái ống.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}

          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-ts-st`} className="text-xs">
              Trạng thái ống
            </Label>
            <Select
              id={`${baseId}-ts-st`}
              value={tubeNextStatus}
              onChange={(e) =>
                setTubeNextStatus(e.target.value as AliquotTubeStatus)
              }
            >
              {allowedTubeNextStatuses.map((st) => (
                <option key={st} value={st}>
                  {ALIQUOT_TUBE_STATUS_META[st].label}
                </option>
              ))}
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-ts-loc`} className="text-xs">
              Vị trí bảo quản
            </Label>
            <Input
              id={`${baseId}-ts-loc`}
              maxLength={200}
              value={tubeLocation}
              onChange={(e) => setTubeLocation(e.target.value)}
              placeholder="Ví dụ: Tủ âm sâu -20°C · Khay B"
            />
          </div>

          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-ts-note`} className="text-xs">
              Ghi chú cập nhật (tùy chọn, không nhập thông tin bệnh nhân)
            </Label>
            <Textarea
              id={`${baseId}-ts-note`}
              rows={2}
              maxLength={500}
              value={tubeStatusNote}
              onChange={(e) => setTubeStatusNote(e.target.value)}
              placeholder="Ví dụ: Hủy do vỡ ống / hết hạn bảo quản…"
            />
          </div>

          <div className="flex items-center justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-dialog-autofocus=""
              disabled={updateTubeStatusMutation.isPending}
              onClick={closeTubeStatusModal}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              size="sm"
              disabled={updateTubeStatusMutation.isPending}
            >
              {updateTubeStatusMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : null}
              <span>Lưu trạng thái</span>
            </Button>
          </div>
        </form>
      </ModalDialog>
        </>
      ) : null}
    </div>
  );
}
