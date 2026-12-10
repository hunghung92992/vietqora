import * as React from "react";
import { Link } from "react-router-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  AlertTriangle,
  CalendarClock,
  CheckCircle2,
  Clock,
  Edit3,
  ExternalLink,
  History,
  Loader2,
  Lock,
  LockOpen,
  Plus,
  Power,
  RefreshCw,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-react";

import {
  formatDateTimeVn,
  shiftIsoDate,
} from "@/components/mod003_iqc/constants";
import {
  COMPLIANCE_STATUS_META,
  HARD_LOCK_EVENT_META,
  HARD_LOCK_TRIGGER_META,
  HARD_LOCK_UNLOCK_MODE_LABELS,
  IQC_DEPARTMENT_OPTIONS,
  SCHEDULE_FREQUENCY_LABELS,
  WEEKDAY_OPTIONS,
  extractApiErrorMessage,
  formatDepartmentLabel,
  shortUuid,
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
  CreateIqcScheduleRequest,
  IqcScheduleFrequency,
  IqcScheduleItemDto,
  UpdateIqcScheduleRequest,
} from "@/lib/types";
import { cn } from "@/lib/utils";

export interface IqcScheduleLockTabProps {
  isViewer: boolean;
  canManageIqc: boolean;
  canEmergencyUnlockHardlock: boolean;
  hasCapaModule: boolean;
}

type UnlockMethodChoice = "PASS_RERUN" | "CAPA_LINKED" | "EMERGENCY";

interface ScheduleFormState {
  chain_id: string;
  frequency: IqcScheduleFrequency;
  shifts: string[];
  newShiftTime: string;
  weekdays: number[];
  grace_minutes: string;
  hard_lock_enabled: boolean;
  auto_lock_on_reject: boolean;
  auto_lock_on_overdue: boolean;
  is_active: boolean;
  notes: string;
}

const DEFAULT_SCHEDULE_FORM: ScheduleFormState = {
  chain_id: "",
  frequency: "DAILY",
  shifts: ["07:30"],
  newShiftTime: "14:00",
  weekdays: [1, 2, 3, 4, 5, 6],
  grace_minutes: "30",
  hard_lock_enabled: true,
  auto_lock_on_reject: true,
  auto_lock_on_overdue: false,
  is_active: true,
  notes: "",
};

function formatShiftRuleSummary(schedule: IqcScheduleItemDto): string {
  const shifts = Array.isArray(schedule.shift_rule?.shifts)
    ? schedule.shift_rule.shifts
    : [];
  const weekdays = Array.isArray(schedule.shift_rule?.weekdays)
    ? schedule.shift_rule.weekdays
    : [];
  const shiftPart = shifts.length > 0 ? shifts.join(", ") : "08:00 (mặc định)";
  const dayPart =
    weekdays.length > 0 && weekdays.length < 7
      ? weekdays
          .map((d) => WEEKDAY_OPTIONS.find((w) => w.value === d)?.short ?? `T${d}`)
          .join(",")
      : "Tất cả ngày";
  return `${shiftPart} · ${dayPart}`;
}

export function IqcScheduleLockTab({
  isViewer,
  canManageIqc,
  canEmergencyUnlockHardlock,
  hasCapaModule,
}: IqcScheduleLockTabProps) {
  const queryClient = useQueryClient();
  const baseId = React.useId();
  const todayVn = useVietnamToday();

  // --- Bộ lọc Tuân thủ & Lịch chạy ---
  const [complianceDate, setComplianceDate] = React.useState<string>(todayVn);
  const [department, setDepartment] = React.useState<string>("");
  const [equipmentId, setEquipmentId] = React.useState<string>("");
  const [onlyActiveLocks, setOnlyActiveLocks] = React.useState<boolean>(true);

  const [feedback, setFeedback] = React.useState<{
    tone: "success" | "destructive" | "warning";
    message: string;
  } | null>(null);

  // --- Drawer tạo / sửa lịch chạy ---
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [editingSchedule, setEditingSchedule] =
    React.useState<IqcScheduleItemDto | null>(null);
  const [scheduleForm, setScheduleForm] = React.useState<ScheduleFormState>(
    DEFAULT_SCHEDULE_FORM,
  );
  const [formError, setFormError] = React.useState<string | null>(null);

  // --- Dialog xóa lịch ---
  const [deleteTarget, setDeleteTarget] =
    React.useState<IqcScheduleItemDto | null>(null);

  // --- Dialog xác nhận Bật/Tắt chế độ Khóa cứng toàn Lab ---
  const [pendingPolicyTarget, setPendingPolicyTarget] =
    React.useState<boolean | null>(null);
  const [lastPolicyTarget, setLastPolicyTarget] = React.useState<boolean>(false);
  const [policyReason, setPolicyReason] = React.useState("");

  // --- Dialog khóa thủ công ---
  const [manualLockOpen, setManualLockOpen] = React.useState(false);
  const [manualLockScheduleId, setManualLockScheduleId] = React.useState("");
  const [manualLockReason, setManualLockReason] = React.useState("");
  const [manualLockTouched, setManualLockTouched] = React.useState(false);

  // --- Dialog gỡ Hard-Lock (3 phương thức) ---
  const [unlockTarget, setUnlockTarget] =
    React.useState<IqcScheduleItemDto | null>(null);
  const [unlockMethod, setUnlockMethod] =
    React.useState<UnlockMethodChoice>("PASS_RERUN");
  const [unlockRunId, setUnlockRunId] = React.useState<string>("");
  const [unlockCapaId, setUnlockCapaId] = React.useState<string>("");
  const [unlockReason, setUnlockReason] = React.useState<string>("");
  const [unlockEmergencyAck, setUnlockEmergencyAck] = React.useState(false);
  const [unlockTouched, setUnlockTouched] = React.useState(false);

  // Queries nền
  const chainsQuery = useQuery({
    queryKey: ["iqc-catalog-chains-schedule"],
    queryFn: () => apiClient.listIqcChains({ is_active: true }),
    staleTime: 60_000,
  });

  const schedulesQuery = useQuery({
    queryKey: ["iqc-schedules", "all"],
    queryFn: () => apiClient.listIqcSchedules({}),
  });

  const complianceQuery = useQuery({
    queryKey: ["iqc-schedules-compliance", complianceDate, department, equipmentId],
    queryFn: () =>
      apiClient.getIqcScheduleCompliance({
        on: complianceDate || undefined,
        department: department || undefined,
        equipment_id: equipmentId || undefined,
      }),
    enabled: Boolean(complianceDate) && complianceDate <= todayVn,
  });

  const hardLocksQuery = useQuery({
    queryKey: ["iqc-hard-locks", equipmentId, onlyActiveLocks],
    queryFn: () =>
      apiClient.listIqcHardLocks({
        equipment_id: equipmentId || undefined,
        only_active: onlyActiveLocks,
        include_events: true,
        events_limit: 50,
      }),
  });

  const policyQuery = useQuery({
    queryKey: ["iqc-hard-lock-policy"],
    queryFn: () => apiClient.getIqcHardLockPolicy(),
  });

  // Khi mở hộp thoại gỡ Hard-Lock: tải lịch sử chạy gần nhất (không lọc status=PASS ở mức batch để không bỏ sót mức đạt trong batch hỗn hợp) + danh sách SKPH IQC
  const unlockCandidateRunsQuery = useQuery({
    queryKey: [
      "iqc-unlock-pass-runs",
      unlockTarget?.chain_id,
      unlockTarget?.hard_locked_at,
    ],
    queryFn: () => {
      if (!unlockTarget) throw new Error("Missing target");
      const fromDay = shiftIsoDate(todayVn, -14);
      return apiClient.getIqcHistory({
        equipment_id: unlockTarget.equipment_id,
        test_id: unlockTarget.test_id,
        qc_lot_id: unlockTarget.qc_lot_id,
        from: fromDay,
        to: todayVn,
      });
    },
    enabled: Boolean(unlockTarget) && unlockMethod === "PASS_RERUN",
  });

  const unlockCapaQuery = useQuery({
    queryKey: ["iqc-unlock-capa-list", unlockTarget?.equipment_id],
    queryFn: () => apiClient.listCapaIncidents({ source_type: "IQC" }),
    enabled:
      Boolean(unlockTarget) && unlockMethod === "CAPA_LINKED" && hasCapaModule,
  });

  const candidatePassRuns = React.useMemo(() => {
    if (!unlockTarget || !unlockCandidateRunsQuery.data) return [];
    const lockedMs = unlockTarget.hard_locked_at
      ? new Date(unlockTarget.hard_locked_at).getTime()
      : 0;
    const rows: { id: string; measured_at: string; value: number | null; qual_value: string | null }[] = [];
    for (const batch of unlockCandidateRunsQuery.data.items) {
      const measuredMs = new Date(batch.measured_at).getTime();
      const createdMs = batch.created_at ? new Date(batch.created_at).getTime() : 0;
      for (const pt of batch.points) {
        if (
          pt.chain_id === unlockTarget.chain_id &&
          pt.status === "PASS" &&
          !pt.is_excluded &&
          (measuredMs > lockedMs || createdMs > lockedMs)
        ) {
          rows.push({
            id: pt.id,
            measured_at: batch.measured_at,
            value: pt.value,
            qual_value: pt.qual_value,
          });
        }
      }
    }
    return rows;
  }, [unlockTarget, unlockCandidateRunsQuery.data]);

  const candidateCapaTickets = React.useMemo(() => {
    if (!unlockTarget || !unlockCapaQuery.data) return [];
    const lockedMs = unlockTarget.hard_locked_at
      ? new Date(unlockTarget.hard_locked_at).getTime()
      : 0;
    return unlockCapaQuery.data.items
      .filter((t) => t.source_type === "IQC")
      .sort((a, b) => {
        const aOpen = Number(a.status !== "CLOSED");
        const bOpen = Number(b.status !== "CLOSED");
        if (aOpen !== bOpen) return bOpen - aOpen;
        const aMatch = Number(a.equipment_id === unlockTarget.equipment_id);
        const bMatch = Number(b.equipment_id === unlockTarget.equipment_id);
        if (aMatch !== bMatch) return bMatch - aMatch;
        const aRecent = Number(new Date(a.created_at).getTime() >= lockedMs);
        const bRecent = Number(new Date(b.created_at).getTime() >= lockedMs);
        return bRecent - aRecent;
      });
  }, [unlockTarget, unlockCapaQuery.data]);

  const allSchedules = React.useMemo(
    () => schedulesQuery.data?.items ?? [],
    [schedulesQuery.data],
  );
  const schedules = React.useMemo(
    () =>
      allSchedules.filter((s) => {
        if (department && s.department !== department) return false;
        if (equipmentId && s.equipment_id !== equipmentId) return false;
        return true;
      }),
    [allSchedules, department, equipmentId],
  );
  const visibleHardLocks = React.useMemo(() => {
    const raw = hardLocksQuery.data?.locks ?? [];
    if (!department) return raw;
    return raw.filter((item) => item.department === department);
  }, [hardLocksQuery.data, department]);
  const scheduledChainIds = React.useMemo(
    () => new Set(allSchedules.map((s) => s.chain_id)),
    [allSchedules],
  );
  const availableChainsForCreate = React.useMemo(
    () => (chainsQuery.data ?? []).filter((c) => !scheduledChainIds.has(c.id)),
    [chainsQuery.data, scheduledChainIds],
  );

  const equipmentOptions = React.useMemo(() => {
    const map = new Map<string, string>();
    for (const c of chainsQuery.data ?? []) {
      map.set(c.equipment_id, c.equipment_name);
    }
    for (const s of allSchedules) {
      map.set(s.equipment_id, s.equipment_name);
    }
    return Array.from(map.entries())
      .map(([id, name]) => ({ id, name }))
      .sort((a, b) => a.name.localeCompare(b.name, "vi"));
  }, [chainsQuery.data, allSchedules]);

  const departmentOptions = React.useMemo(() => {
    const map = new Map<string, string>();
    for (const d of IQC_DEPARTMENT_OPTIONS) map.set(d.value, d.label);
    for (const s of allSchedules) {
      if (s.department && !map.has(s.department)) {
        map.set(s.department, formatDepartmentLabel(s.department));
      }
    }
    return Array.from(map.entries()).map(([value, label]) => ({ value, label }));
  }, [allSchedules]);

  const lockableSchedules = React.useMemo(
    () => allSchedules.filter((s) => s.is_active && !s.hard_lock_active),
    [allSchedules],
  );

  const invalidateAll = () => {
    void queryClient.invalidateQueries({ queryKey: ["iqc-schedules"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-schedules-compliance"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-hard-locks"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-hard-lock-policy"] });
    void queryClient.invalidateQueries({ queryKey: ["mod003-iqc"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-unlock-pass-runs"] });
    void queryClient.invalidateQueries({ queryKey: ["iqc-unlock-capa-list"] });
  };

  // Mutations
  const saveScheduleMutation = useMutation({
    mutationFn: async () => {
      const graceNum = Number.parseInt(scheduleForm.grace_minutes, 10);
      if (!Number.isFinite(graceNum) || graceNum < 0 || graceNum > 1440) {
        throw new Error("Thời gian ân hạn phải là số nguyên từ 0 đến 1440 phút.");
      }
      const shiftRule = {
        shifts: scheduleForm.shifts,
        weekdays: scheduleForm.weekdays,
      };
      if (editingSchedule) {
        const payload: UpdateIqcScheduleRequest = {
          frequency: scheduleForm.frequency,
          shift_rule: shiftRule,
          grace_minutes: graceNum,
          hard_lock_enabled: scheduleForm.hard_lock_enabled,
          auto_lock_on_reject: scheduleForm.auto_lock_on_reject,
          auto_lock_on_overdue: scheduleForm.auto_lock_on_overdue,
          is_active: scheduleForm.is_active,
          notes: scheduleForm.notes.trim(),
        };
        return apiClient.updateIqcSchedule(editingSchedule.id, payload);
      }
      if (!scheduleForm.chain_id) {
        throw new Error("Vui lòng chọn chuỗi IQC cần thiết lập lịch chạy.");
      }
      const payload: CreateIqcScheduleRequest = {
        chain_id: scheduleForm.chain_id,
        frequency: scheduleForm.frequency,
        shift_rule: shiftRule,
        grace_minutes: graceNum,
        hard_lock_enabled: scheduleForm.hard_lock_enabled,
        auto_lock_on_reject: scheduleForm.auto_lock_on_reject,
        auto_lock_on_overdue: scheduleForm.auto_lock_on_overdue,
        is_active: scheduleForm.is_active,
        notes: scheduleForm.notes.trim() || undefined,
      };
      return apiClient.createIqcSchedule(payload);
    },
    onSuccess: (item) => {
      setDrawerOpen(false);
      setEditingSchedule(null);
      setFormError(null);
      setFeedback({
        tone: "success",
        message: editingSchedule
          ? `Đã cập nhật lịch chạy IQC cho ${item.equipment_name} · ${item.test_code} Mức ${item.level_no}.`
          : `Đã tạo lịch chạy IQC cho ${item.equipment_name} · ${item.test_code} Mức ${item.level_no}.`,
      });
      invalidateAll();
    },
    onError: (err) => {
      setFormError(extractApiErrorMessage(err, "Không thể lưu cấu hình lịch chạy IQC."));
    },
  });

  const toggleActiveMutation = useMutation({
    mutationFn: (s: IqcScheduleItemDto) =>
      apiClient.updateIqcSchedule(s.id, { is_active: !s.is_active }),
    onSuccess: (item) => {
      setFeedback({
        tone: "success",
        message: item.is_active
          ? `Đã bật lịch chạy ${item.test_code} Mức ${item.level_no}.`
          : `Đã tạm ngưng lịch chạy ${item.test_code} Mức ${item.level_no}.`,
      });
      invalidateAll();
    },
    onError: (err) => {
      setFeedback({
        tone: "destructive",
        message: extractApiErrorMessage(err, "Không thể thay đổi trạng thái lịch chạy."),
      });
    },
  });

  const deleteScheduleMutation = useMutation({
    mutationFn: (id: string) => apiClient.deleteIqcSchedule(id),
    onSuccess: () => {
      setDeleteTarget(null);
      setFeedback({
        tone: "success",
        message: "Đã xóa lịch chạy IQC.",
      });
      invalidateAll();
    },
  });

  const updatePolicyMutation = useMutation({
    mutationFn: (nextEnabled: boolean) =>
      apiClient.updateIqcHardLockPolicy({
        enabled: nextEnabled,
        reason: policyReason.trim() || undefined,
      }),
    onSuccess: (res) => {
      queryClient.setQueryData(["iqc-hard-lock-policy"], res);
      setPendingPolicyTarget(null);
      setPolicyReason("");
      setFeedback({
        tone: res.enabled ? "success" : "warning",
        message: res.enabled
          ? "Đã bật chế độ Khóa cứng (Hard-Lock) toàn phòng xét nghiệm."
          : "Đã tắt chế độ Khóa cứng (Hard-Lock) — hệ thống chỉ ghi nhận cảnh báo vi phạm, không tự động chặn kênh xét nghiệm.",
      });
      invalidateAll();
    },
  });

  const evaluateOverdueMutation = useMutation({
    mutationFn: () =>
      apiClient.evaluateOverdueIqcHardLocks({
        on: complianceDate || undefined,
        equipment_id: equipmentId || undefined,
      }),
    onSuccess: (res) => {
      setFeedback({
        tone: res.locked_count > 0 ? "warning" : "success",
        message:
          res.locked_count > 0
            ? `Đã đánh giá quá hạn ngày ${res.on}: kích hoạt Hard-Lock trên ${res.locked_count} chuỗi quá hạn.`
            : `Đã đánh giá quá hạn ngày ${res.on}: không phát sinh kênh Hard-Lock mới.`,
      });
      invalidateAll();
    },
    onError: (err) => {
      setFeedback({
        tone: "destructive",
        message: extractApiErrorMessage(err, "Không thể đánh giá quá hạn Hard-Lock."),
      });
    },
  });

  const manualLockMutation = useMutation({
    mutationFn: () =>
      apiClient.manualLockIqcHardLock({
        schedule_id: manualLockScheduleId,
        reason: manualLockReason.trim(),
      }),
    onSuccess: (res) => {
      setManualLockOpen(false);
      setManualLockScheduleId("");
      setManualLockReason("");
      setManualLockTouched(false);
      setFeedback({
        tone: "warning",
        message: `Đã bật Hard-Lock thủ công cho ${res.schedule.equipment_name} · ${res.schedule.test_code} Mức ${res.schedule.level_no}.`,
      });
      invalidateAll();
    },
  });

  const unlockMutation = useMutation({
    mutationFn: () => {
      if (!unlockTarget) throw new Error("Thiếu lịch cần gỡ khóa.");
      const isEmergency = unlockMethod === "EMERGENCY";
      const trimmedCapaId = unlockCapaId.trim();
      return apiClient.unlockIqcHardLock({
        schedule_id: unlockTarget.id,
        mode: isEmergency ? "EMERGENCY" : "STANDARD",
        reason: unlockReason.trim(),
        resolution_run_id:
          unlockMethod === "PASS_RERUN" && unlockRunId ? unlockRunId : undefined,
        capa_ticket_id:
          unlockMethod === "CAPA_LINKED" && trimmedCapaId ? trimmedCapaId : undefined,
      });
    },
    onSuccess: (res) => {
      const modeLabel = res.schedule.last_unlock_mode
        ? HARD_LOCK_UNLOCK_MODE_LABELS[res.schedule.last_unlock_mode]
        : "Thành công";
      setUnlockTarget(null);
      setUnlockReason("");
      setUnlockRunId("");
      setUnlockCapaId("");
      setUnlockEmergencyAck(false);
      setUnlockTouched(false);
      setFeedback({
        tone: "success",
        message: `Đã gỡ Hard-Lock (${modeLabel}) cho ${res.schedule.equipment_name} · ${res.schedule.test_code} Mức ${res.schedule.level_no}.`,
      });
      invalidateAll();
    },
  });

  const closeScheduleDrawer = () => {
    setDrawerOpen(false);
    setEditingSchedule(null);
    setFormError(null);
  };

  const closeManualLockModal = () => {
    manualLockMutation.reset();
    setManualLockOpen(false);
  };

  const closeUnlockModal = () => {
    unlockMutation.reset();
    setUnlockTarget(null);
  };

  const openCreateDrawer = () => {
    setEditingSchedule(null);
    setScheduleForm({
      ...DEFAULT_SCHEDULE_FORM,
      chain_id: availableChainsForCreate[0]?.id ?? "",
    });
    setFormError(null);
    setDrawerOpen(true);
  };

  const openEditDrawer = (s: IqcScheduleItemDto) => {
    setEditingSchedule(s);
    setScheduleForm({
      chain_id: s.chain_id,
      frequency: s.frequency,
      shifts:
        Array.isArray(s.shift_rule?.shifts) && s.shift_rule.shifts.length > 0
          ? [...s.shift_rule.shifts]
          : ["08:00"],
      newShiftTime: "14:00",
      weekdays:
        Array.isArray(s.shift_rule?.weekdays) && s.shift_rule.weekdays.length > 0
          ? [...s.shift_rule.weekdays]
          : [1, 2, 3, 4, 5, 6, 7],
      grace_minutes: String(s.grace_minutes),
      hard_lock_enabled: s.hard_lock_enabled,
      auto_lock_on_reject: s.auto_lock_on_reject,
      auto_lock_on_overdue: s.auto_lock_on_overdue,
      is_active: s.is_active,
      notes: s.notes ?? "",
    });
    setFormError(null);
    setDrawerOpen(true);
  };

  const openManualLockModal = (presetScheduleId?: string) => {
    manualLockMutation.reset();
    setManualLockScheduleId(
      presetScheduleId ?? lockableSchedules[0]?.id ?? "",
    );
    setManualLockReason("");
    setManualLockTouched(false);
    setManualLockOpen(true);
  };

  const openUnlockModal = (s: IqcScheduleItemDto) => {
    unlockMutation.reset();
    setUnlockTarget(s);
    setUnlockMethod("PASS_RERUN");
    setUnlockRunId("");
    setUnlockCapaId("");
    setUnlockReason("");
    setUnlockEmergencyAck(false);
    setUnlockTouched(false);
  };

  const handleAddShiftTime = () => {
    const t = scheduleForm.newShiftTime.trim();
    if (!/^\d{2}:\d{2}$/.test(t)) return;
    if (scheduleForm.shifts.includes(t) || scheduleForm.shifts.length >= 12) return;
    setScheduleForm((prev) => ({
      ...prev,
      shifts: [...prev.shifts, t].sort(),
    }));
  };

  const handleRemoveShiftTime = (timeStr: string) => {
    setScheduleForm((prev) => ({
      ...prev,
      shifts: prev.shifts.filter((x) => x !== timeStr),
    }));
  };

  const handleToggleWeekday = (day: number) => {
    setScheduleForm((prev) => {
      const exists = prev.weekdays.includes(day);
      const next = exists
        ? prev.weekdays.filter((d) => d !== day)
        : [...prev.weekdays, day].sort((a, b) => a - b);
      return { ...prev, weekdays: next };
    });
  };

  const compSummary = complianceQuery.data?.summary;
  const policyLoaded = Boolean(policyQuery.data) && !policyQuery.isError;
  const hardLockPolicyEnabled = policyQuery.data?.enabled ?? true;
  const switchChecked = policyLoaded && hardLockPolicyEnabled;
  const isHardLockOff = policyLoaded && !hardLockPolicyEnabled;
  const hardLockActionsBlocked =
    policyQuery.isLoading || policyQuery.isError || !hardLockPolicyEnabled;
  const isRefreshing =
    complianceQuery.isFetching ||
    schedulesQuery.isFetching ||
    hardLocksQuery.isFetching ||
    policyQuery.isFetching;
  const dialogPolicyTarget = pendingPolicyTarget ?? lastPolicyTarget;
  const activeLockCount = department
    ? visibleHardLocks.filter((item) => item.hard_lock_active).length
    : (hardLocksQuery.data?.active_count ?? 0);
  const manualReasonError =
    manualLockTouched && manualLockReason.trim().length < 5
      ? "Lý do khóa Hard-Lock cần tối thiểu 5 ký tự (không nhập thông tin bệnh nhân)."
      : null;
  const unlockReasonError =
    unlockTouched && unlockReason.trim().length < 5
      ? "Lý do gỡ Hard-Lock cần tối thiểu 5 ký tự (không nhập thông tin bệnh nhân)."
      : null;
  const unlockCapaError =
    unlockTouched && unlockMethod === "CAPA_LINKED" && !unlockCapaId.trim()
      ? "Vui lòng chọn phiếu SKPH nguồn IQC hợp lệ để gỡ khóa."
      : null;

  return (
    <div className="min-w-0 space-y-5">
      {feedback ? (
        <Alert variant={feedback.tone}>
          {feedback.tone === "success" ? (
            <CheckCircle2 className="size-4" aria-hidden="true" />
          ) : feedback.tone === "warning" ? (
            <AlertTriangle className="size-4" aria-hidden="true" />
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
      {/* PHẦN 1: TUÂN THỦ LỊCH CHẠY IQC THEO NGÀY                          */}
      {/* ================================================================= */}
      <Card>
        <CardHeader className="border-b border-border pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5">
              <CardTitle className="flex items-center gap-2 text-base">
                <CalendarClock className="size-4 text-primary" aria-hidden="true" />
                Tình trạng Lịch Chạy QC
              </CardTitle>
              <CardDescription>
                Theo dõi số lượt nội kiểm hoàn thành so với lịch ca trực theo ngày và bộ phận.
              </CardDescription>
            </div>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => {
                void complianceQuery.refetch();
                void schedulesQuery.refetch();
                void hardLocksQuery.refetch();
                void policyQuery.refetch();
              }}
              disabled={isRefreshing}
            >
              <RefreshCw
                className={cn("size-3.5", isRefreshing && "animate-spin")}
                aria-hidden="true"
              />
              <span>Làm mới</span>
            </Button>
          </div>
        </CardHeader>

        <CardContent className="space-y-4 p-4">
          <search aria-label="Bộ lọc tuân thủ lịch chạy IQC">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-comp-date`} className="text-xs">
                  Ngày đánh giá (tối đa hôm nay)
                </Label>
                <Input
                  id={`${baseId}-comp-date`}
                  type="date"
                  max={todayVn}
                  value={complianceDate}
                  onChange={(e) => setComplianceDate(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-comp-dept`} className="text-xs">
                  Khoa / Bộ phận
                </Label>
                <Select
                  id={`${baseId}-comp-dept`}
                  value={department}
                  onChange={(e) => setDepartment(e.target.value)}
                >
                  <option value="">Tất cả khoa</option>
                  {departmentOptions.map((d) => (
                    <option key={d.value} value={d.value}>
                      {d.label}
                    </option>
                  ))}
                </Select>
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-comp-eq`} className="text-xs">
                  Máy xét nghiệm
                </Label>
                <Select
                  id={`${baseId}-comp-eq`}
                  value={equipmentId}
                  onChange={(e) => setEquipmentId(e.target.value)}
                >
                  <option value="">Tất cả máy</option>
                  {equipmentOptions.map((eq) => (
                    <option key={eq.id} value={eq.id}>
                      {eq.name}
                    </option>
                  ))}
                </Select>
              </div>
            </div>
          </search>

          {complianceDate > todayVn ? (
            <Alert variant="warning">
              <AlertTriangle className="size-4" aria-hidden="true" />
              <AlertDescription>
                Không thể đánh giá tuân thủ lịch cho ngày ở tương lai.
              </AlertDescription>
            </Alert>
          ) : null}

          {/* Thẻ tóm tắt tuân thủ */}
          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4 lg:grid-cols-7">
            <div className="rounded-md border border-border bg-background px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Tổng lịch</div>
              <div className="text-base font-bold tabular-nums">
                {compSummary?.total ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Đạt</div>
              <div className="text-base font-bold tabular-nums text-success">
                {compSummary?.pass ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Cảnh báo</div>
              <div className="text-base font-bold tabular-nums text-amber-700">
                {compSummary?.warning ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Từ chối</div>
              <div className="text-base font-bold tabular-nums text-destructive">
                {compSummary?.reject ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Quá hạn</div>
              <div className="text-base font-bold tabular-nums text-destructive">
                {compSummary?.overdue ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-border bg-background px-3 py-2">
              <div className="text-[11px] text-muted-foreground">Chờ chạy</div>
              <div className="text-base font-bold tabular-nums text-muted-foreground">
                {compSummary?.pending ?? 0}
              </div>
            </div>
            <div className="rounded-md border border-destructive/25 bg-destructive/5 px-3 py-2">
              <div className="text-[11px] font-medium text-destructive">
                Đang Hard-Lock
              </div>
              <div className="text-base font-bold tabular-nums text-destructive">
                {compSummary?.hard_locked ?? 0}
              </div>
            </div>
          </div>

          {/* Bảng ma trận tuân thủ */}
          <div
            tabIndex={0}
            role="region"
            aria-label="Bảng tình trạng tuân thủ lịch chạy IQC"
            className="clinical-table-wrap max-h-[340px]"
          >
            <table className="clinical-table">
              <caption className="sr-only">
                Tình trạng tuân thủ lịch chạy nội kiểm theo từng máy xét nghiệm và chuỗi IQC
              </caption>
              <thead>
                <tr>
                  <th scope="col">Máy / Chuỗi IQC</th>
                  <th scope="col">Khoa</th>
                  <th scope="col">Tần suất</th>
                  <th scope="col" className="num-col">
                    Tiến độ lượt
                  </th>
                  <th scope="col">Mốc kế tiếp</th>
                  <th scope="col">Lượt gần nhất</th>
                  <th scope="col">Trạng thái tuân thủ</th>
                </tr>
              </thead>
              <tbody>
                {complianceQuery.isError ? (
                  <tr>
                    <td colSpan={7} className="p-3">
                      <Alert variant="destructive">
                        <AlertCircle className="size-4" aria-hidden="true" />
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                          <span>
                            {extractApiErrorMessage(
                              complianceQuery.error,
                              "Không thể tải dữ liệu tuân thủ lịch chạy IQC.",
                            )}
                          </span>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={() => void complianceQuery.refetch()}
                          >
                            Thử lại
                          </Button>
                        </AlertDescription>
                      </Alert>
                    </td>
                  </tr>
                ) : complianceQuery.isLoading ? (
                  <tr>
                    <td colSpan={7} className="py-6 text-center text-muted-foreground">
                      <span className="inline-flex items-center gap-2">
                        <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                        Đang đánh giá tuân thủ lịch chạy…
                      </span>
                    </td>
                  </tr>
                ) : (complianceQuery.data?.items.length ?? 0) === 0 ? (
                  <tr>
                    <td colSpan={7} className="py-6 text-center text-muted-foreground">
                      Chưa có lịch chạy IQC đang hoạt động cho bộ lọc hiện tại.
                    </td>
                  </tr>
                ) : (
                  complianceQuery.data!.items.map((item) => {
                    const meta = COMPLIANCE_STATUS_META[item.compliance_status];
                    return (
                      <tr key={item.schedule_id}>
                        <th scope="row" className="min-w-[200px]">
                          <div className="font-medium text-foreground">
                            {item.equipment_name} · {item.test_code} Mức {item.level_no}
                          </div>
                          <div className="text-[11px] text-muted-foreground">
                            Lô {item.lot_number} · Ân hạn {item.grace_minutes} phút
                          </div>
                        </th>
                        <td>{formatDepartmentLabel(item.department)}</td>
                        <td>{SCHEDULE_FREQUENCY_LABELS[item.frequency]}</td>
                        <td className="num-col">
                          <span className="font-semibold">
                            {item.completed_runs}/{item.required_runs}
                          </span>
                          <span className="ml-1 text-[11px] text-muted-foreground">
                            (đến hạn: {item.due_runs_by_now})
                          </span>
                        </td>
                        <td className="whitespace-nowrap tabular-nums text-xs">
                          {item.next_due_time ?? "—"}
                        </td>
                        <td className="whitespace-nowrap text-xs">
                          {item.latest_measured_at ? (
                            <span className="tabular-nums">
                              {formatDateTimeVn(item.latest_measured_at)}
                            </span>
                          ) : (
                            "—"
                          )}
                        </td>
                        <td>
                          <div className="flex flex-wrap items-center gap-1.5">
                            <Badge variant={meta.variant}>{meta.label}</Badge>
                            {item.hard_lock_active ? (
                              <Badge variant="destructive" className="gap-1">
                                <Lock className="size-3" aria-hidden="true" />
                                Hard-Lock
                              </Badge>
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
      {/* PHẦN 2: QUẢN LÝ HARD-LOCK & LỊCH SỬ SỰ KIỆN                       */}
      {/* ================================================================= */}
      <Card>
        <CardHeader className="border-b border-border pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5">
              <CardTitle className="flex flex-wrap items-center gap-2 text-base">
                <ShieldAlert
                  className="size-4 shrink-0 text-destructive"
                  aria-hidden="true"
                />
                Quản lý Khóa cứng (Hard-Lock)
                {hardLocksQuery.isError ? (
                  <Badge variant="destructive">Lỗi tải trạng thái</Badge>
                ) : hardLocksQuery.isLoading ? (
                  <Badge variant="secondary">Đang kiểm tra…</Badge>
                ) : activeLockCount > 0 ? (
                  <Badge variant="destructive" className="tabular-nums">
                    {activeLockCount} đang khóa
                  </Badge>
                ) : (
                  <Badge variant="success">0 đang khóa</Badge>
                )}
              </CardTitle>
              <CardDescription>
                Tự động chặn trả kết quả khi vi phạm REJECT hoặc quá hạn lịch chạy; gỡ khóa
                qua lượt chạy lại PASS, phiếu SKPH hợp lệ hoặc chế độ khẩn cấp có kiểm toán.
              </CardDescription>
            </div>

            {canManageIqc && !isViewer ? (
              <div className="flex flex-wrap items-center gap-2">
                <div className="inline-flex min-h-[32px] items-center gap-2 rounded-md border border-border bg-background px-2.5 py-1">
                  <label
                    htmlFor={`${baseId}-hl-policy-switch`}
                    className={cn(
                      "select-none text-xs font-medium text-foreground",
                      policyQuery.isLoading ||
                        policyQuery.isError ||
                        updatePolicyMutation.isPending
                        ? "cursor-not-allowed opacity-70"
                        : "cursor-pointer",
                    )}
                  >
                    Khóa cứng
                  </label>
                  <button
                    id={`${baseId}-hl-policy-switch`}
                    type="button"
                    role="switch"
                    aria-checked={switchChecked}
                    disabled={
                      policyQuery.isLoading ||
                      policyQuery.isError ||
                      updatePolicyMutation.isPending
                    }
                    onClick={() => {
                      const nextTarget = !hardLockPolicyEnabled;
                      updatePolicyMutation.reset();
                      setPolicyReason("");
                      setLastPolicyTarget(nextTarget);
                      setPendingPolicyTarget(nextTarget);
                    }}
                    className={cn(
                      "relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border-2 border-transparent transition-colors focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:cursor-not-allowed disabled:opacity-50",
                      !policyLoaded
                        ? "bg-muted-foreground/40"
                        : hardLockPolicyEnabled
                          ? "bg-primary"
                          : "bg-slate-500",
                    )}
                  >
                    <span
                      aria-hidden="true"
                      className={cn(
                        "pointer-events-none block size-5 rounded-full bg-white shadow-sm transition-transform",
                        switchChecked ? "translate-x-5" : "translate-x-0",
                      )}
                    />
                  </button>
                  <Badge
                    variant={
                      policyQuery.isError
                        ? "destructive"
                        : policyQuery.isLoading
                          ? "secondary"
                          : hardLockPolicyEnabled
                            ? "success"
                            : "warning"
                    }
                    className="whitespace-nowrap"
                  >
                    {policyQuery.isError
                      ? "Lỗi tải"
                      : policyQuery.isLoading
                        ? "Đang tải…"
                        : hardLockPolicyEnabled
                          ? "Đang bật"
                          : "Đang tắt"}
                  </Badge>
                </div>

                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  title={
                    isHardLockOff
                      ? "Khóa cứng đang tắt — không thể tự động khóa quá hạn"
                      : department
                        ? "Đánh giá quá hạn áp dụng cho toàn phòng xét nghiệm (hoặc theo máy đang lọc)"
                        : undefined
                  }
                  disabled={
                    hardLockActionsBlocked ||
                    evaluateOverdueMutation.isPending ||
                    complianceDate > todayVn
                  }
                  onClick={() => evaluateOverdueMutation.mutate()}
                >
                  {evaluateOverdueMutation.isPending ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Clock className="size-3.5" aria-hidden="true" />
                  )}
                  <span>Đánh giá quá hạn</span>
                </Button>
                <Button
                  type="button"
                  variant="destructive"
                  size="sm"
                  title={
                    isHardLockOff
                      ? "Khóa cứng đang tắt — bật lại chế độ Khóa cứng để khóa thủ công"
                      : undefined
                  }
                  disabled={
                    hardLockActionsBlocked ||
                    schedulesQuery.isLoading ||
                    lockableSchedules.length === 0
                  }
                  onClick={() => openManualLockModal()}
                >
                  <Lock className="size-3.5" aria-hidden="true" />
                  <span>Khóa thủ công</span>
                </Button>
              </div>
            ) : (
              <div className="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
                <span>Chế độ:</span>
                {policyQuery.isError ? (
                  <Badge variant="destructive">Lỗi tải trạng thái</Badge>
                ) : policyQuery.isLoading ? (
                  <Badge variant="secondary">Đang kiểm tra…</Badge>
                ) : (
                  <Badge variant={hardLockPolicyEnabled ? "success" : "warning"}>
                    {hardLockPolicyEnabled ? "Đang bật" : "Đang tắt"}
                  </Badge>
                )}
              </div>
            )}
          </div>
        </CardHeader>

        <CardContent className="space-y-4 p-4">
          {policyQuery.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                <span>
                  {extractApiErrorMessage(
                    policyQuery.error,
                    "Không thể tải cấu hình Bật/Tắt Khóa cứng của phòng xét nghiệm.",
                  )}
                </span>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => void policyQuery.refetch()}
                >
                  Thử lại
                </Button>
              </AlertDescription>
            </Alert>
          ) : isHardLockOff ? (
            <Alert variant="warning">
              <AlertTriangle className="size-4" aria-hidden="true" />
              <AlertDescription className="space-y-1">
                <p className="font-medium">
                  Khóa cứng đang tắt — hệ thống chỉ ghi nhận cảnh báo vi phạm, không tự động chặn kênh xét nghiệm
                </p>
                {policyQuery.data?.updated_at ? (
                  <p className="text-[11px] text-amber-900/80">
                    Cập nhật lúc{" "}
                    <span className="tabular-nums">
                      {formatDateTimeVn(policyQuery.data.updated_at)}
                    </span>
                    {policyQuery.data.updated_by_name
                      ? ` bởi ${policyQuery.data.updated_by_name}`
                      : ""}
                    {policyQuery.data.reason
                      ? ` · Lý do: ${policyQuery.data.reason}`
                      : ""}
                  </p>
                ) : null}
              </AlertDescription>
            </Alert>
          ) : null}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <label className="inline-flex min-h-[36px] cursor-pointer items-center gap-2 text-xs font-medium text-foreground">
              <input
                type="checkbox"
                checked={onlyActiveLocks}
                onChange={(e) => setOnlyActiveLocks(e.target.checked)}
                className="size-4 accent-primary"
              />
              <span>Chỉ hiển thị kênh đang bị Hard-Lock</span>
            </label>
            <span className="text-xs text-muted-foreground tabular-nums">
              Hiển thị {visibleHardLocks.length} kênh cấu hình Hard-Lock
            </span>
          </div>

          <div
            tabIndex={0}
            role="region"
            aria-label="Danh sách kênh và máy đang bị Hard-Lock"
            className="clinical-table-wrap max-h-[340px]"
          >
            <table className="clinical-table">
              <caption className="sr-only">
                Danh sách kênh xét nghiệm đang bật hoặc đang bị khóa cứng Hard-Lock
              </caption>
              <thead>
                <tr>
                  <th scope="col">Máy / Chuỗi IQC</th>
                  <th scope="col">Trạng thái</th>
                  <th scope="col">Nguyên nhân khóa</th>
                  <th scope="col">Thời điểm &amp; Lượt vi phạm</th>
                  <th scope="col">Lý do chi tiết</th>
                  {canManageIqc && !isViewer ? <th scope="col">Thao tác</th> : null}
                </tr>
              </thead>
              <tbody>
                {hardLocksQuery.isError ? (
                  <tr>
                    <td
                      colSpan={canManageIqc && !isViewer ? 6 : 5}
                      className="p-3"
                    >
                      <Alert variant="destructive">
                        <AlertCircle className="size-4" aria-hidden="true" />
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                          <span>
                            {extractApiErrorMessage(
                              hardLocksQuery.error,
                              "Không thể tải danh sách kênh Hard-Lock — chưa thể xác nhận trạng thái an toàn trả kết quả.",
                            )}
                          </span>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={() => void hardLocksQuery.refetch()}
                          >
                            Thử lại
                          </Button>
                        </AlertDescription>
                      </Alert>
                    </td>
                  </tr>
                ) : hardLocksQuery.isLoading ? (
                  <tr>
                    <td
                      colSpan={canManageIqc && !isViewer ? 6 : 5}
                      className="py-6 text-center text-muted-foreground"
                    >
                      Đang tải trạng thái Hard-Lock…
                    </td>
                  </tr>
                ) : visibleHardLocks.length === 0 ? (
                  <tr>
                    <td
                      colSpan={canManageIqc && !isViewer ? 6 : 5}
                      className="py-6 text-center text-muted-foreground"
                    >
                      {onlyActiveLocks
                        ? "Hiện không có kênh xét nghiệm nào đang bị Hard-Lock."
                        : "Chưa có lịch chạy nào bật chế độ Hard-Lock."}
                    </td>
                  </tr>
                ) : (
                  visibleHardLocks.map((item) => {
                    const triggerMeta = item.hard_lock_trigger
                      ? HARD_LOCK_TRIGGER_META[item.hard_lock_trigger]
                      : null;
                    return (
                      <tr
                        key={item.id}
                        className={cn(
                          item.hard_lock_active && "bg-destructive/[0.03]",
                        )}
                      >
                        <th scope="row" className="min-w-[190px]">
                          <div className="font-medium text-foreground">
                            {item.equipment_name} · {item.test_code} Mức{" "}
                            {item.level_no}
                          </div>
                          <div className="text-[11px] text-muted-foreground">
                            Lô {item.lot_number} ·{" "}
                            {formatDepartmentLabel(item.department)}
                          </div>
                        </th>
                        <td>
                          {item.hard_lock_active ? (
                            <Badge variant="destructive" className="gap-1">
                              <Lock className="size-3" aria-hidden="true" />
                              Đang khóa cứng
                            </Badge>
                          ) : (
                            <Badge variant="success">Đang mở</Badge>
                          )}
                        </td>
                        <td>
                          {item.hard_lock_active && triggerMeta ? (
                            <Badge variant={triggerMeta.variant}>
                              {triggerMeta.label}
                            </Badge>
                          ) : item.last_unlock_mode ? (
                            <span className="text-xs text-muted-foreground">
                              Lần gỡ gần nhất:{" "}
                              {HARD_LOCK_UNLOCK_MODE_LABELS[item.last_unlock_mode]}
                            </span>
                          ) : (
                            "—"
                          )}
                        </td>
                        <td className="text-xs">
                          {item.hard_lock_active ? (
                            <>
                              <div className="tabular-nums">
                                {formatDateTimeVn(item.hard_locked_at)}
                              </div>
                              <div className="text-[11px] text-muted-foreground">
                                {item.hard_locked_by_name ?? "Hệ thống"}
                                {item.hard_lock_run_id ? (
                                  <>
                                    {" "}
                                    · Run{" "}
                                    <code className="font-mono">
                                      {shortUuid(item.hard_lock_run_id)}
                                    </code>
                                  </>
                                ) : null}
                              </div>
                            </>
                          ) : item.last_unlocked_at ? (
                            <div className="text-muted-foreground tabular-nums">
                              Gỡ lúc {formatDateTimeVn(item.last_unlocked_at)}
                            </div>
                          ) : (
                            "—"
                          )}
                        </td>
                        <td className="max-w-[280px] text-xs">
                          <span className="break-words">
                            {item.hard_lock_active
                              ? item.hard_lock_reason ?? "—"
                              : item.last_unlock_reason ?? "—"}
                          </span>
                        </td>
                        {canManageIqc && !isViewer ? (
                          <td>
                            {item.hard_lock_active ? (
                              <Button
                                type="button"
                                variant="default"
                                size="sm"
                                className="h-7 px-2.5 text-xs"
                                onClick={() => openUnlockModal(item)}
                              >
                                <LockOpen className="size-3.5" aria-hidden="true" />
                                <span>Gỡ Hard-Lock</span>
                              </Button>
                            ) : (
                              <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                className="h-7 px-2.5 text-xs text-destructive hover:text-destructive"
                                title={
                                  isHardLockOff
                                    ? "Khóa cứng đang tắt — bật lại chế độ Khóa cứng để khóa thủ công"
                                    : undefined
                                }
                                disabled={!item.is_active || hardLockActionsBlocked}
                                onClick={() => openManualLockModal(item.id)}
                              >
                                <Lock className="size-3.5" aria-hidden="true" />
                                <span>Khóa</span>
                              </Button>
                            )}
                          </td>
                        ) : null}
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>

          {/* Lịch sử sự kiện Hard-Lock */}
          <div className="space-y-2 border-t border-border pt-3">
            <h3
              id={`${baseId}-hl-events-heading`}
              className="flex items-center gap-1.5 text-sm font-semibold text-foreground"
            >
              <History className="size-4 text-muted-foreground" aria-hidden="true" />
              Nhật ký sự kiện Khóa / Gỡ Hard-Lock gần nhất
            </h3>
            <div
              tabIndex={0}
              role="region"
              aria-labelledby={`${baseId}-hl-events-heading`}
              className="clinical-table-wrap max-h-[260px]"
            >
              <table className="clinical-table">
                <caption className="sr-only">
                  Nhật ký bất biến các sự kiện khóa cứng và gỡ khóa Hard-Lock
                </caption>
                <thead>
                  <tr>
                    <th scope="col">Thời điểm</th>
                    <th scope="col">Máy / Chuỗi</th>
                    <th scope="col">Sự kiện</th>
                    <th scope="col">Người thực hiện</th>
                    <th scope="col">Lý do &amp; Tham chiếu</th>
                  </tr>
                </thead>
                <tbody>
                  {(hardLocksQuery.data?.recent_events.length ?? 0) === 0 ? (
                    <tr>
                      <td colSpan={5} className="py-5 text-center text-muted-foreground">
                        Chưa ghi nhận sự kiện Hard-Lock nào.
                      </td>
                    </tr>
                  ) : (
                    hardLocksQuery.data!.recent_events.map((ev) => {
                      const evMeta = HARD_LOCK_EVENT_META[ev.event_type];
                      return (
                        <tr key={ev.id}>
                          <th scope="row" className="whitespace-nowrap tabular-nums text-xs">
                            {formatDateTimeVn(ev.created_at)}
                          </th>
                          <td className="whitespace-nowrap text-xs font-medium">
                            {ev.equipment_name} · {ev.test_code} Mức {ev.level_no}
                          </td>
                          <td>
                            <Badge variant={evMeta.variant}>{evMeta.label}</Badge>
                          </td>
                          <td className="text-xs">{ev.actor_name ?? "Hệ thống"}</td>
                          <td className="max-w-[320px] text-xs">
                            <div className="break-words">{ev.reason}</div>
                            {ev.trigger_run_id ||
                            ev.resolution_run_id ||
                            ev.capa_ticket_id ? (
                              <div className="mt-0.5 flex flex-wrap gap-2 text-[11px] text-muted-foreground">
                                {ev.trigger_run_id ? (
                                  <span>
                                    Run lỗi:{" "}
                                    <code className="font-mono">
                                      {shortUuid(ev.trigger_run_id)}
                                    </code>
                                  </span>
                                ) : null}
                                {ev.resolution_run_id ? (
                                  <span>
                                    Run đạt:{" "}
                                    <code className="font-mono">
                                      {shortUuid(ev.resolution_run_id)}
                                    </code>
                                  </span>
                                ) : null}
                                {ev.capa_ticket_id ? (
                                  hasCapaModule ? (
                                    <Link
                                      to={`/capa?id=${encodeURIComponent(ev.capa_ticket_id)}`}
                                      className="inline-flex items-center gap-0.5 text-primary hover:underline"
                                    >
                                      <span>
                                        SKPH {shortUuid(ev.capa_ticket_id)}
                                      </span>
                                      <ExternalLink className="size-3" aria-hidden="true" />
                                    </Link>
                                  ) : (
                                    <span className="font-mono">
                                      SKPH {shortUuid(ev.capa_ticket_id)}
                                    </span>
                                  )
                                ) : null}
                              </div>
                            ) : null}
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* ================================================================= */}
      {/* PHẦN 3: DANH SÁCH CẤU HÌNH LỊCH CHẠY IQC (CRUD QUẢN TRỊ)          */}
      {/* ================================================================= */}
      <Card>
        <CardHeader className="border-b border-border pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="space-y-0.5">
              <CardTitle className="text-base">Cấu hình lịch chạy IQC theo chuỗi</CardTitle>
              <CardDescription>
                Thiết lập tần suất, khung giờ ca trực, thời gian ân hạn và chính sách tự động
                khóa cứng cho từng chuỗi IQC.
              </CardDescription>
            </div>
            {canManageIqc && !isViewer ? (
              <Button
                type="button"
                size="sm"
                onClick={openCreateDrawer}
                disabled={
                  schedulesQuery.isLoading ||
                  chainsQuery.isLoading ||
                  availableChainsForCreate.length === 0
                }
              >
                <Plus className="size-4" aria-hidden="true" />
                <span>Thêm lịch chạy</span>
              </Button>
            ) : null}
          </div>
        </CardHeader>

        <CardContent className="p-4">
          <div
            tabIndex={0}
            role="region"
            aria-label="Bảng cấu hình lịch chạy IQC"
            className="clinical-table-wrap max-h-[380px]"
          >
            <table className="clinical-table">
              <caption className="sr-only">
                Danh sách cấu hình lịch chạy nội kiểm và quy tắc Hard-Lock
              </caption>
              <thead>
                <tr>
                  <th scope="col">Chuỗi IQC</th>
                  <th scope="col">Tần suất &amp; Ca chạy</th>
                  <th scope="col" className="num-col">
                    Ân hạn
                  </th>
                  <th scope="col">Chính sách Hard-Lock</th>
                  <th scope="col">Trạng thái</th>
                  {canManageIqc && !isViewer ? <th scope="col">Thao tác</th> : null}
                </tr>
              </thead>
              <tbody>
                {schedulesQuery.isError ? (
                  <tr>
                    <td
                      colSpan={canManageIqc && !isViewer ? 6 : 5}
                      className="p-3"
                    >
                      <Alert variant="destructive">
                        <AlertCircle className="size-4" aria-hidden="true" />
                        <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                          <span>
                            {extractApiErrorMessage(
                              schedulesQuery.error,
                              "Không thể tải danh sách cấu hình lịch chạy IQC.",
                            )}
                          </span>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={() => void schedulesQuery.refetch()}
                          >
                            Thử lại
                          </Button>
                        </AlertDescription>
                      </Alert>
                    </td>
                  </tr>
                ) : schedulesQuery.isLoading ? (
                  <tr>
                    <td
                      colSpan={canManageIqc && !isViewer ? 6 : 5}
                      className="py-6 text-center text-muted-foreground"
                    >
                      Đang tải cấu hình lịch chạy…
                    </td>
                  </tr>
                ) : schedules.length === 0 ? (
                  <tr>
                    <td
                      colSpan={canManageIqc && !isViewer ? 6 : 5}
                      className="py-6 text-center text-muted-foreground"
                    >
                      Chưa thiết lập lịch chạy IQC nào.
                    </td>
                  </tr>
                ) : (
                  schedules.map((s) => (
                    <tr key={s.id}>
                      <th scope="row" className="min-w-[200px]">
                        <div className="font-medium text-foreground">
                          {s.equipment_name} · {s.test_code} Mức {s.level_no}
                        </div>
                        <div className="text-[11px] text-muted-foreground">
                          Lô {s.lot_number} · {formatDepartmentLabel(s.department)}
                        </div>
                      </th>
                      <td className="text-xs">
                        <div className="font-medium">
                          {SCHEDULE_FREQUENCY_LABELS[s.frequency]}
                        </div>
                        <div className="text-[11px] text-muted-foreground">
                          {formatShiftRuleSummary(s)}
                        </div>
                      </td>
                      <td className="num-col">{s.grace_minutes} phút</td>
                      <td>
                        <div className="flex flex-wrap gap-1">
                          {s.hard_lock_enabled ? (
                            <>
                              <Badge variant="outline">Bật Hard-Lock</Badge>
                              {s.auto_lock_on_reject ? (
                                <Badge variant="destructive">Auto REJECT</Badge>
                              ) : null}
                              {s.auto_lock_on_overdue ? (
                                <Badge variant="warning">Auto Quá hạn</Badge>
                              ) : null}
                            </>
                          ) : (
                            <Badge variant="secondary">Không khóa cứng</Badge>
                          )}
                        </div>
                      </td>
                      <td>
                        <div className="flex flex-wrap gap-1">
                          <Badge variant={s.is_active ? "success" : "secondary"}>
                            {s.is_active ? "Đang bật" : "Tạm ngưng"}
                          </Badge>
                          {s.hard_lock_active ? (
                            <Badge variant="destructive">Đang khóa</Badge>
                          ) : null}
                        </div>
                      </td>
                      {canManageIqc && !isViewer ? (
                        <td>
                          <div className="flex items-center gap-1">
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              onClick={() => openEditDrawer(s)}
                              aria-label={`Sửa lịch chạy ${s.test_code} mức ${s.level_no}`}
                            >
                              <Edit3 className="size-3.5" aria-hidden="true" />
                              <span>Sửa</span>
                            </Button>
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon"
                              className="size-7"
                              disabled={
                                s.hard_lock_active || toggleActiveMutation.isPending
                              }
                              onClick={() => toggleActiveMutation.mutate(s)}
                              aria-label={
                                s.is_active
                                  ? `Tạm ngưng lịch ${s.test_code} mức ${s.level_no}`
                                  : `Kích hoạt lịch ${s.test_code} mức ${s.level_no}`
                              }
                            >
                              <Power
                                className={cn(
                                  "size-3.5",
                                  s.is_active ? "text-success" : "text-muted-foreground",
                                )}
                                aria-hidden="true"
                              />
                            </Button>
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon"
                              className="size-7 text-destructive hover:text-destructive"
                              disabled={s.hard_lock_active}
                              onClick={() => {
                                deleteScheduleMutation.reset();
                                setDeleteTarget(s);
                              }}
                              aria-label={`Xóa lịch ${s.test_code} mức ${s.level_no}`}
                            >
                              <Trash2 className="size-3.5" aria-hidden="true" />
                            </Button>
                          </div>
                        </td>
                      ) : null}
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </CardContent>
      </Card>

      {/* ================================================================= */}
      {/* RIGHT DRAWER & CÁC HỘP THOẠI QUẢN TRỊ LỊCH / HARD-LOCK            */}
      {/* ================================================================= */}
      {canManageIqc && !isViewer ? (
        <>
      <RightDrawer
        open={drawerOpen}
        onClose={closeScheduleDrawer}
        title={
          editingSchedule ? "Cập nhật lịch chạy IQC" : "Thiết lập lịch chạy IQC mới"
        }
        description={
          editingSchedule
            ? `${editingSchedule.equipment_name} · ${editingSchedule.test_code} Mức ${editingSchedule.level_no} (${editingSchedule.lot_number})`
            : "Chọn chuỗi IQC và quy tắc ca trực, ân hạn và cơ chế khóa cứng."
        }
        size="sm"
        preventClose={saveScheduleMutation.isPending}
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={saveScheduleMutation.isPending}
              onClick={closeScheduleDrawer}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              form={`${baseId}-sched-form`}
              size="sm"
              disabled={saveScheduleMutation.isPending}
            >
              {saveScheduleMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : null}
              <span>{editingSchedule ? "Lưu thay đổi" : "Tạo lịch chạy"}</span>
            </Button>
          </>
        }
      >
        <form
          id={`${baseId}-sched-form`}
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (saveScheduleMutation.isPending) return;
            setFormError(null);
            saveScheduleMutation.mutate();
          }}
        >
          {formError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>{formError}</AlertDescription>
            </Alert>
          ) : null}

          {!editingSchedule ? (
            <div className="space-y-1.5">
              <Label htmlFor={`${baseId}-sched-chain`} className="text-xs">
                Chuỗi IQC <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              <Select
                id={`${baseId}-sched-chain`}
                required
                value={scheduleForm.chain_id}
                onChange={(e) =>
                  setScheduleForm((prev) => ({ ...prev, chain_id: e.target.value }))
                }
              >
                {availableChainsForCreate.length === 0 ? (
                  <option value="">Tất cả chuỗi đang hoạt động đã có lịch</option>
                ) : null}
                {availableChainsForCreate.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.equipment_name} · {c.test_code} Mức {c.level_no} (
                    {c.lot_number})
                  </option>
                ))}
              </Select>
            </div>
          ) : null}

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor={`${baseId}-sched-freq`} className="text-xs">
                Tần suất chạy IQC
              </Label>
              <Select
                id={`${baseId}-sched-freq`}
                value={scheduleForm.frequency}
                onChange={(e) =>
                  setScheduleForm((prev) => ({
                    ...prev,
                    frequency: e.target.value as IqcScheduleFrequency,
                  }))
                }
              >
                <option value="PER_SHIFT">Theo ca trực</option>
                <option value="DAILY">Hằng ngày</option>
                <option value="WEEKLY">Hằng tuần</option>
                <option value="CUSTOM">Tùy chỉnh</option>
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor={`${baseId}-sched-grace`} className="text-xs">
                Thời gian ân hạn (phút, 0–1440)
              </Label>
              <Input
                id={`${baseId}-sched-grace`}
                type="number"
                min={0}
                max={1440}
                required
                value={scheduleForm.grace_minutes}
                onChange={(e) =>
                  setScheduleForm((prev) => ({
                    ...prev,
                    grace_minutes: e.target.value,
                  }))
                }
              />
            </div>
          </div>

          {/* Ca chạy HH:MM */}
          <div className="space-y-2">
            <Label htmlFor={`${baseId}-sched-time`} className="text-xs">
              Mốc giờ ca chạy (HH:MM, tối đa 12 mốc)
            </Label>
            <div className="flex items-center gap-2">
              <Input
                id={`${baseId}-sched-time`}
                type="time"
                value={scheduleForm.newShiftTime}
                onChange={(e) =>
                  setScheduleForm((prev) => ({
                    ...prev,
                    newShiftTime: e.target.value,
                  }))
                }
                className="w-36"
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={handleAddShiftTime}
              >
                <Plus className="size-3.5" aria-hidden="true" />
                <span>Thêm giờ</span>
              </Button>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {scheduleForm.shifts.length === 0 ? (
                <span className="text-xs text-muted-foreground">
                  Mặc định 08:00 nếu không khai báo mốc giờ.
                </span>
              ) : (
                scheduleForm.shifts.map((t) => (
                  <Badge key={t} variant="secondary" className="gap-1 pr-1 tabular-nums">
                    <span>{t}</span>
                    <button
                      type="button"
                      onClick={() => handleRemoveShiftTime(t)}
                      aria-label={`Xóa mốc giờ ${t}`}
                      className="rounded p-0.5 hover:bg-muted-foreground/20"
                    >
                      <X className="size-3" aria-hidden="true" />
                    </button>
                  </Badge>
                ))
              )}
            </div>
          </div>

          {/* Thứ áp dụng */}
          <fieldset className="space-y-1.5">
            <legend className="text-xs font-medium text-foreground">
              Ngày áp dụng trong tuần
            </legend>
            <div className="flex flex-wrap gap-1.5">
              {WEEKDAY_OPTIONS.map((w) => {
                const checked = scheduleForm.weekdays.includes(w.value);
                return (
                  <label
                    key={w.value}
                    className={cn(
                      "inline-flex min-h-[34px] cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition-colors",
                      checked
                        ? "border-primary bg-accent text-accent-foreground"
                        : "border-border bg-card text-muted-foreground",
                    )}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => handleToggleWeekday(w.value)}
                      className="size-3.5 accent-primary"
                    />
                    <span>{w.short}</span>
                  </label>
                );
              })}
            </div>
          </fieldset>

          {/* Chính sách Hard-Lock */}
          <fieldset className="space-y-2 rounded-md border border-border bg-background p-3">
            <legend className="px-1 text-xs font-semibold text-foreground">
              Chính sách Khóa cứng (Hard-Lock)
            </legend>
            {editingSchedule?.hard_lock_active ? (
              <p className="text-[11px] font-medium text-destructive">
                Chuỗi này đang bị Hard-Lock — không thể tắt lịch hoặc tắt Hard-Lock trước
                khi gỡ khóa.
              </p>
            ) : null}
            <label className="flex min-h-[32px] cursor-pointer items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={scheduleForm.hard_lock_enabled}
                disabled={Boolean(editingSchedule?.hard_lock_active)}
                onChange={(e) =>
                  setScheduleForm((prev) => ({
                    ...prev,
                    hard_lock_enabled: e.target.checked,
                  }))
                }
                className="size-4 accent-primary"
              />
              <span>Bật cơ chế Hard-Lock cho chuỗi này</span>
            </label>
            <label className="flex min-h-[32px] cursor-pointer items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={scheduleForm.auto_lock_on_reject}
                onChange={(e) =>
                  setScheduleForm((prev) => ({
                    ...prev,
                    auto_lock_on_reject: e.target.checked,
                  }))
                }
                className="size-4 accent-primary"
              />
              <span>Tự động Hard-Lock khi kết quả IQC vi phạm mức REJECT</span>
            </label>
            <label className="flex min-h-[32px] cursor-pointer items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={scheduleForm.auto_lock_on_overdue}
                onChange={(e) =>
                  setScheduleForm((prev) => ({
                    ...prev,
                    auto_lock_on_overdue: e.target.checked,
                  }))
                }
                className="size-4 accent-primary"
              />
              <span>Tự động Hard-Lock khi quá hạn lịch chạy (sau thời gian ân hạn)</span>
            </label>
            <label className="flex min-h-[32px] cursor-pointer items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={scheduleForm.is_active}
                disabled={Boolean(editingSchedule?.hard_lock_active)}
                onChange={(e) =>
                  setScheduleForm((prev) => ({
                    ...prev,
                    is_active: e.target.checked,
                  }))
                }
                className="size-4 accent-primary"
              />
              <span>Đang kích hoạt theo dõi lịch</span>
            </label>
          </fieldset>

          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-sched-notes`} className="text-xs">
              Ghi chú vận hành (tùy chọn, không nhập thông tin bệnh nhân)
            </Label>
            <Textarea
              id={`${baseId}-sched-notes`}
              rows={2}
              maxLength={1000}
              value={scheduleForm.notes}
              onChange={(e) =>
                setScheduleForm((prev) => ({ ...prev, notes: e.target.value }))
              }
              placeholder="Ghi chú ca trực hoặc hướng dẫn KTV (không nhập thông tin bệnh nhân)…"
            />
          </div>
        </form>
      </RightDrawer>

      {/* ================================================================= */}
      {/* DIALOG XÁC NHẬN BẬT / TẮT CHẾ ĐỘ KHÓA CỨNG TOÀN LAB               */}
      {/* ================================================================= */}
      <ConfirmDialog
        open={pendingPolicyTarget !== null}
        onClose={() => {
          updatePolicyMutation.reset();
          setPendingPolicyTarget(null);
          setPolicyReason("");
        }}
        onConfirm={() => {
          if (updatePolicyMutation.isPending || pendingPolicyTarget === null) {
            return;
          }
          updatePolicyMutation.mutate(pendingPolicyTarget);
        }}
        title={
          dialogPolicyTarget
            ? "Xác nhận bật chế độ Khóa cứng (Hard-Lock)"
            : "Xác nhận tắt chế độ Khóa cứng (Hard-Lock)"
        }
        description={
          dialogPolicyTarget
            ? "Hệ thống sẽ tự động khóa kênh xét nghiệm khi phát sinh vi phạm REJECT hoặc quá hạn lịch chạy theo cấu hình từng chuỗi."
            : "Khi tắt, hệ thống chỉ ghi nhận cảnh báo vi phạm và không tự động chặn kênh xét nghiệm. Lịch sử khóa cũ được giữ nguyên và vẫn có thể gỡ khóa các kênh đang khóa từ trước."
        }
        confirmLabel={dialogPolicyTarget ? "Bật Khóa cứng" : "Tắt Khóa cứng"}
        cancelLabel="Hủy bỏ"
        destructive={!dialogPolicyTarget}
        focusCancel
        busy={updatePolicyMutation.isPending}
      >
        <div className="space-y-3">
          {updatePolicyMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  updatePolicyMutation.error,
                  "Không thể cập nhật chế độ Khóa cứng.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}
          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-hl-policy-reason`} className="text-xs">
              Lý do thay đổi (tùy chọn — ghi Nhật ký Kiểm toán, không nhập thông tin bệnh nhân)
            </Label>
            <Textarea
              id={`${baseId}-hl-policy-reason`}
              rows={2}
              maxLength={1000}
              value={policyReason}
              onChange={(e) => setPolicyReason(e.target.value)}
              placeholder={
                pendingPolicyTarget
                  ? "Ví dụ: Hoàn tất hiệu chuẩn định kỳ, kích hoạt lại Khóa cứng…"
                  : "Ví dụ: Tạm tắt trong giai đoạn chạy thử nghiệm / hiệu chuẩn máy…"
              }
            />
          </div>
        </div>
      </ConfirmDialog>

      {/* ================================================================= */}
      {/* DIALOG XÓA LỊCH CHẠY                                              */}
      {/* ================================================================= */}
      <ConfirmDialog
        open={Boolean(deleteTarget)}
        onClose={() => {
          deleteScheduleMutation.reset();
          setDeleteTarget(null);
        }}
        onConfirm={() => {
          if (deleteTarget) deleteScheduleMutation.mutate(deleteTarget.id);
        }}
        title="Xác nhận xóa lịch chạy IQC"
        description={
          deleteTarget
            ? `Xóa lịch chạy của ${deleteTarget.equipment_name} · ${deleteTarget.test_code} Mức ${deleteTarget.level_no}. Lịch đã có lịch sử Hard-Lock sẽ không thể xóa (hãy chuyển sang Tạm ngưng).`
            : ""
        }
        confirmLabel="Xóa lịch chạy"
        cancelLabel="Hủy bỏ"
        destructive
        focusCancel
        busy={deleteScheduleMutation.isPending}
      >
        {deleteScheduleMutation.isError ? (
          <Alert variant="destructive">
            <AlertCircle className="size-4" aria-hidden="true" />
            <AlertDescription>
              {extractApiErrorMessage(
                deleteScheduleMutation.error,
                "Không thể xóa lịch chạy IQC.",
              )}
            </AlertDescription>
          </Alert>
        ) : null}
      </ConfirmDialog>

      {/* ================================================================= */}
      {/* DIALOG KHÓA THỦ CÔNG HARD-LOCK                                    */}
      {/* ================================================================= */}
      <ModalDialog
        open={manualLockOpen}
        onClose={closeManualLockModal}
        title="Kích hoạt Hard-Lock thủ công"
        description="Khóa cứng kênh xét nghiệm ngay lập tức và ghi vết kiểm toán rủi ro cao."
        preventClose={manualLockMutation.isPending}
      >
        <form
          noValidate
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (manualLockMutation.isPending) return;
            setManualLockTouched(true);
            if (!manualLockScheduleId) {
              document.getElementById(`${baseId}-ml-sched`)?.focus();
              return;
            }
            if (manualLockReason.trim().length < 5) {
              document.getElementById(`${baseId}-ml-reason`)?.focus();
              return;
            }
            manualLockMutation.mutate();
          }}
        >
          {manualLockMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  manualLockMutation.error,
                  "Không thể khóa thủ công Hard-Lock.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}

          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-ml-sched`} className="text-xs">
              Chọn kênh / lịch IQC <span aria-hidden="true" className="text-destructive">*</span>
            </Label>
            <Select
              id={`${baseId}-ml-sched`}
              required
              value={manualLockScheduleId}
              onChange={(e) => setManualLockScheduleId(e.target.value)}
            >
              {lockableSchedules.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.equipment_name} · {s.test_code} Mức {s.level_no} ({s.lot_number})
                </option>
              ))}
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-ml-reason`} className="text-xs">
              Lý do khóa cứng <span aria-hidden="true" className="text-destructive">*</span>
            </Label>
            <Textarea
              id={`${baseId}-ml-reason`}
              rows={3}
              required
              minLength={5}
              maxLength={1000}
              value={manualLockReason}
              aria-invalid={manualReasonError ? "true" : "false"}
              aria-describedby={manualReasonError ? `${baseId}-ml-err` : undefined}
              onBlur={() => setManualLockTouched(true)}
              onChange={(e) => setManualLockReason(e.target.value)}
              placeholder="Ví dụ: Nghi ngờ sai lệch kim hút / hóa chất, tạm khóa chờ hiệu chuẩn lại…"
            />
            {manualReasonError ? (
              <p id={`${baseId}-ml-err`} className="text-xs font-medium text-destructive" role="alert">
                {manualReasonError}
              </p>
            ) : null}
          </div>

          <div className="flex items-center justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-dialog-autofocus=""
              disabled={manualLockMutation.isPending}
              onClick={closeManualLockModal}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              variant="destructive"
              size="sm"
              disabled={manualLockMutation.isPending || !manualLockScheduleId}
            >
              {manualLockMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : (
                <Lock className="size-3.5" aria-hidden="true" />
              )}
              <span>Xác nhận Hard-Lock</span>
            </Button>
          </div>
        </form>
      </ModalDialog>

      {/* ================================================================= */}
      {/* DIALOG GỠ HARD-LOCK (3 PHƯƠNG THỨC: PASS_RERUN / CAPA / EMERGENCY) */}
      {/* ================================================================= */}
      <ModalDialog
        open={Boolean(unlockTarget)}
        onClose={closeUnlockModal}
        title="Gỡ Khóa cứng (Hard-Lock)"
        description={
          unlockTarget
            ? `${unlockTarget.equipment_name} · ${unlockTarget.test_code} Mức ${unlockTarget.level_no} (${unlockTarget.lot_number})`
            : ""
        }
        preventClose={unlockMutation.isPending}
        className="w-[min(94vw,38rem)]"
      >
        <form
          noValidate
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (unlockMutation.isPending) return;
            setUnlockTouched(true);
            if (unlockMethod === "CAPA_LINKED" && !unlockCapaId.trim()) {
              document.getElementById(`${baseId}-ul-capa`)?.focus();
              return;
            }
            if (unlockReason.trim().length < 5) {
              document.getElementById(`${baseId}-ul-reason`)?.focus();
              return;
            }
            if (unlockMethod === "EMERGENCY" && !unlockEmergencyAck) return;
            unlockMutation.mutate();
          }}
        >
          {unlockMutation.isError ? (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                {extractApiErrorMessage(
                  unlockMutation.error,
                  "Không thể gỡ Hard-Lock.",
                )}
              </AlertDescription>
            </Alert>
          ) : null}

          <fieldset className="space-y-2">
            <legend className="text-xs font-semibold text-foreground">
              Chọn phương thức gỡ Hard-Lock
            </legend>

            <label
              className={cn(
                "flex cursor-pointer items-start gap-2.5 rounded-md border p-2.5 text-xs transition-colors",
                unlockMethod === "PASS_RERUN"
                  ? "border-primary bg-accent/50"
                  : "border-border bg-card",
              )}
            >
              <input
                type="radio"
                name={`${baseId}-unlock-method`}
                value="PASS_RERUN"
                checked={unlockMethod === "PASS_RERUN"}
                onChange={() => setUnlockMethod("PASS_RERUN")}
                className="mt-0.5 size-4 accent-primary"
              />
              <span className="space-y-0.5">
                <span className="block font-semibold text-foreground">
                  1. Chạy lại đạt chuẩn (PASS_RERUN)
                </span>
                <span className="block text-muted-foreground">
                  Yêu cầu đã ghi nhận lượt chạy IQC đạt PASS trên đúng chuỗi sau thời điểm
                  khóa.
                </span>
              </span>
            </label>

            <label
              className={cn(
                "flex cursor-pointer items-start gap-2.5 rounded-md border p-2.5 text-xs transition-colors",
                unlockMethod === "CAPA_LINKED"
                  ? "border-primary bg-accent/50"
                  : "border-border bg-card",
              )}
            >
              <input
                type="radio"
                name={`${baseId}-unlock-method`}
                value="CAPA_LINKED"
                checked={unlockMethod === "CAPA_LINKED"}
                onChange={() => setUnlockMethod("CAPA_LINKED")}
                className="mt-0.5 size-4 accent-primary"
              />
              <span className="space-y-0.5">
                <span className="block font-semibold text-foreground">
                  2. Liên kết phiếu SKPH / CAPA (CAPA_LINKED)
                </span>
                <span className="block text-muted-foreground">
                  Chọn phiếu SKPH nguồn IQC gắn vi phạm gốc hoặc tạo mới sau thời điểm khóa
                  cho đúng thiết bị và chưa từng dùng để gỡ khóa.
                </span>
              </span>
            </label>

            {canEmergencyUnlockHardlock ? (
              <label
                className={cn(
                  "flex cursor-pointer items-start gap-2.5 rounded-md border p-2.5 text-xs transition-colors",
                  unlockMethod === "EMERGENCY"
                    ? "border-destructive bg-destructive/5"
                    : "border-border bg-card",
                )}
              >
                <input
                  type="radio"
                  name={`${baseId}-unlock-method`}
                  value="EMERGENCY"
                  checked={unlockMethod === "EMERGENCY"}
                  onChange={() => setUnlockMethod("EMERGENCY")}
                  className="mt-0.5 size-4 accent-destructive"
                />
                <span className="space-y-0.5">
                  <span className="block font-semibold text-destructive">
                    3. Gỡ khóa khẩn cấp (EMERGENCY)
                  </span>
                  <span className="block text-muted-foreground">
                    Áp dụng cờ quyền EMERGENCY_UNLOCK_HARDLOCK — bỏ qua điều kiện PASS/SKPH
                    và ghi vết kiểm toán rủi ro cao.
                  </span>
                </span>
              </label>
            ) : null}
          </fieldset>

          {/* Chi tiết phương thức 1: PASS_RERUN */}
          {unlockMethod === "PASS_RERUN" ? (
            <div className="space-y-1.5 rounded-md border border-border bg-background p-3">
              <Label htmlFor={`${baseId}-ul-run`} className="text-xs">
                Chọn lượt chạy PASS sau khi khóa (tùy chọn — để trống để tự khớp lượt mới nhất)
              </Label>
              <Select
                id={`${baseId}-ul-run`}
                value={unlockRunId}
                onChange={(e) => setUnlockRunId(e.target.value)}
              >
                <option value="">
                  Tự động khớp lượt PASS mới nhất sau thời điểm khóa
                </option>
                {candidatePassRuns.map((r) => (
                  <option key={r.id} value={r.id}>
                    {formatDateTimeVn(r.measured_at)} ·{" "}
                    {r.value !== null ? r.value : r.qual_value ?? "PASS"} (
                    {shortUuid(r.id)})
                  </option>
                ))}
              </Select>
              {unlockCandidateRunsQuery.isError ? (
                <p className="text-[11px] font-medium text-destructive" role="alert">
                  {extractApiErrorMessage(
                    unlockCandidateRunsQuery.error,
                    "Không thể tải danh sách lượt chạy lại PASS. Bạn vẫn có thể để trống để máy chủ tự khớp.",
                  )}
                </p>
              ) : unlockCandidateRunsQuery.isLoading ? (
                <p className="text-[11px] text-muted-foreground">
                  Đang tìm lượt chạy PASS gần nhất…
                </p>
              ) : candidatePassRuns.length === 0 ? (
                <p className="text-[11px] text-amber-800">
                  Chưa phát hiện lượt chạy PASS mới sau thời điểm khóa trong 14 ngày gần
                  đây. Hãy chạy lại IQC đạt ở Tab 1 hoặc chọn phương thức Liên kết SKPH.
                </p>
              ) : null}
            </div>
          ) : null}

          {/* Chi tiết phương thức 2: CAPA_LINKED */}
          {unlockMethod === "CAPA_LINKED" ? (
            <div className="space-y-1.5 rounded-md border border-border bg-background p-3">
              <Label htmlFor={`${baseId}-ul-capa`} className="text-xs">
                Phiếu SKPH nguồn IQC <span aria-hidden="true" className="text-destructive">*</span>
              </Label>
              {hasCapaModule ? (
                <Select
                  id={`${baseId}-ul-capa`}
                  required
                  value={unlockCapaId}
                  aria-invalid={unlockCapaError ? "true" : "false"}
                  aria-describedby={unlockCapaError ? `${baseId}-ul-capa-err` : undefined}
                  onChange={(e) => setUnlockCapaId(e.target.value)}
                >
                  <option value="">— Chọn phiếu SKPH nguồn IQC —</option>
                  {candidateCapaTickets.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.ticket_code} · {t.title} (
                      {t.status === "CLOSED"
                        ? "Đã đóng — dùng nếu gắn vi phạm gốc"
                        : t.status}
                      {t.equipment_name ? ` · ${t.equipment_name}` : ""})
                    </option>
                  ))}
                </Select>
              ) : (
                <Input
                  id={`${baseId}-ul-capa`}
                  required
                  value={unlockCapaId}
                  aria-invalid={unlockCapaError ? "true" : "false"}
                  aria-describedby={unlockCapaError ? `${baseId}-ul-capa-err` : undefined}
                  onChange={(e) => setUnlockCapaId(e.target.value)}
                  placeholder="Nhập mã UUID phiếu SKPH nguồn IQC…"
                />
              )}
              {unlockCapaError ? (
                <p
                  id={`${baseId}-ul-capa-err`}
                  className="text-xs font-medium text-destructive"
                  role="alert"
                >
                  {unlockCapaError}
                </p>
              ) : null}
              {hasCapaModule && unlockCapaQuery.isError ? (
                <p className="text-[11px] font-medium text-destructive" role="alert">
                  {extractApiErrorMessage(
                    unlockCapaQuery.error,
                    "Không thể tải danh sách phiếu SKPH nguồn IQC.",
                  )}
                </p>
              ) : hasCapaModule &&
              !unlockCapaQuery.isLoading &&
              candidateCapaTickets.length === 0 ? (
                <p className="text-[11px] text-amber-800">
                  Chưa có phiếu SKPH nguồn IQC nào đang mở. Bạn có thể mở phiếu mới tại{" "}
                  <Link to="/capa" className="font-semibold text-primary underline">
                    phân hệ SKPH / CAPA
                  </Link>
                  .
                </p>
              ) : null}
            </div>
          ) : null}

          {/* Chi tiết phương thức 3: EMERGENCY */}
          {unlockMethod === "EMERGENCY" ? (
            <Alert variant="destructive">
              <AlertTriangle className="size-4" aria-hidden="true" />
              <AlertTitle>Cảnh báo Gỡ khóa khẩn cấp</AlertTitle>
              <AlertDescription className="space-y-2">
                <p>
                  Thao tác này mở khóa kênh xét nghiệm mà chưa có lượt chạy lại PASS hoặc
                  phiếu SKPH. Toàn bộ lý do và người thực hiện sẽ bị khóa bất biến trong
                  Nhật ký Kiểm toán.
                </p>
                <label className="flex cursor-pointer items-center gap-2 font-medium text-destructive">
                  <input
                    type="checkbox"
                    checked={unlockEmergencyAck}
                    onChange={(e) => setUnlockEmergencyAck(e.target.checked)}
                    className="size-4 accent-destructive"
                  />
                  <span>
                    Tôi xác nhận có thẩm quyền EMERGENCY_UNLOCK_HARDLOCK và chịu trách nhiệm
                    chuyên môn.
                  </span>
                </label>
              </AlertDescription>
            </Alert>
          ) : null}

          <div className="space-y-1.5">
            <Label htmlFor={`${baseId}-ul-reason`} className="text-xs">
              Lý do gỡ khóa &amp; biện pháp đã thực hiện{" "}
              <span aria-hidden="true" className="text-destructive">*</span>
            </Label>
            <Textarea
              id={`${baseId}-ul-reason`}
              rows={3}
              required
              minLength={5}
              maxLength={1000}
              value={unlockReason}
              aria-invalid={unlockReasonError ? "true" : "false"}
              aria-describedby={unlockReasonError ? `${baseId}-ul-reason-err` : undefined}
              onBlur={() => setUnlockTouched(true)}
              onChange={(e) => setUnlockReason(e.target.value)}
              placeholder="Mô tả tối thiểu 5 ký tự (không nhập thông tin định danh bệnh nhân)…"
            />
            {unlockReasonError ? (
              <p
                id={`${baseId}-ul-reason-err`}
                className="text-xs font-medium text-destructive"
                role="alert"
              >
                {unlockReasonError}
              </p>
            ) : null}
          </div>

          <div className="flex items-center justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-dialog-autofocus=""
              disabled={unlockMutation.isPending}
              onClick={closeUnlockModal}
            >
              Hủy bỏ
            </Button>
            <Button
              type="submit"
              variant={unlockMethod === "EMERGENCY" ? "destructive" : "default"}
              size="sm"
              disabled={
                unlockMutation.isPending ||
                (unlockMethod === "EMERGENCY" && !unlockEmergencyAck)
              }
            >
              {unlockMutation.isPending ? (
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
              ) : (
                <LockOpen className="size-3.5" aria-hidden="true" />
              )}
              <span>
                {unlockMethod === "EMERGENCY"
                  ? "Xác nhận gỡ khẩn cấp"
                  : "Xác nhận gỡ Hard-Lock"}
              </span>
            </Button>
          </div>
        </form>
      </ModalDialog>
        </>
      ) : null}
    </div>
  );
}
