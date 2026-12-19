import * as React from "react";
import { useQuery } from "@tanstack/react-query";

import { useAuth } from "@/contexts/auth-context";
import { validationApi } from "./api";
import type { LifecycleAction } from "./components/DossierBar";
import { PROTOCOL_EDITOR_REGISTRY } from "./editors/registry";
import { getValidationPermissions, isDossierEditableStatus } from "./permissions";
import { getProtocolGuide } from "./protocolGuides";
import type { ComputeStudyResponse, MuPullResponse, VerifyHashResponse } from "./types";
import { type ActiveContextRef, useValidationMutations } from "./useValidationMutations";
import { extractResultEnvelope } from "./utils";

function cloneJsonObject(obj: Record<string, unknown>): Record<string, unknown> {
  return JSON.parse(JSON.stringify(obj)) as Record<string, unknown>;
}

export function useValidationWorkspace() {
  const { me, isSuperAdmin } = useAuth();
  const permissions = React.useMemo(() => getValidationPermissions(me), [me]);

  const [statusFilter, setStatusFilter] = React.useState("");
  const [targetFilter, setTargetFilter] = React.useState("");
  const [selectedDossierId, setSelectedDossierId] = React.useState("");
  const [activeProtocol, setActiveProtocol] = React.useState("EP15_A3");
  const [drawerMode, setDrawerMode] = React.useState<"create" | "edit" | null>(null);
  const [lifecycleAction, setLifecycleAction] = React.useState<LifecycleAction | null>(null);
  const [draftInput, setDraftInput] = React.useState<Record<string, unknown>>({});
  const [draftIsSample, setDraftIsSample] = React.useState(false);
  const [previewResult, setPreviewResult] = React.useState<ComputeStudyResponse | null>(null);
  const [muPullData, setMuPullData] = React.useState<MuPullResponse | null>(null);
  const [verifyResult, setVerifyResult] = React.useState<VerifyHashResponse | null>(null);
  const [notice, setNotice] = React.useState<string | null>(null);
  const [actionError, setActionError] = React.useState<string | null>(null);

  const activeCtxRef = React.useRef<ActiveContextRef>({
    dossierId: selectedDossierId,
    protocol: activeProtocol,
  });
  activeCtxRef.current = { dossierId: selectedDossierId, protocol: activeProtocol };

  const labReady = !(isSuperAdmin && !me?.super_context);

  const protocolsQuery = useQuery({
    queryKey: ["validation", "protocols"],
    queryFn: () => validationApi.listProtocols(),
    enabled: labReady,
  });

  const guidesQuery = useQuery({
    queryKey: ["validation", "guides"],
    queryFn: () => validationApi.listGuides(),
    enabled: labReady,
  });
  const guidesByProtocol = React.useMemo(
    () => new Map((guidesQuery.data ?? []).map((guide) => [guide.protocol_code, guide])),
    [guidesQuery.data],
  );

  const dossiersQuery = useQuery({
    queryKey: ["validation", "dossiers", statusFilter, targetFilter],
    queryFn: () =>
      validationApi.listDossiers({
        status: statusFilter || undefined,
        target_type: targetFilter || undefined,
        limit: 100,
      }),
    enabled: labReady,
  });

  const dossiers = dossiersQuery.data?.items ?? [];

  const dossierQuery = useQuery({
    queryKey: ["validation", "dossier", selectedDossierId],
    queryFn: () => validationApi.getDossier(selectedDossierId),
    enabled: Boolean(selectedDossierId),
  });

  React.useEffect(() => {
    if (dossiersQuery.isFetching || dossiersQuery.isPending) return;
    if (dossiers.length === 0) {
      if (selectedDossierId && (statusFilter || targetFilter)) {
        setSelectedDossierId("");
      }
      return;
    }
    if (!selectedDossierId) {
      setSelectedDossierId(dossiers[0].id);
      return;
    }
    if (
      !dossiers.some((d) => d.id === selectedDossierId) &&
      dossierQuery.data?.id !== selectedDossierId
    ) {
      setSelectedDossierId(dossiers[0].id);
    }
  }, [
    dossiers,
    dossiersQuery.isFetching,
    dossiersQuery.isPending,
    dossierQuery.data?.id,
    selectedDossierId,
    statusFilter,
    targetFilter,
  ]);

  const catalogsQuery = useQuery({
    queryKey: ["validation", "catalogs"],
    queryFn: () => validationApi.listCatalogOptions(),
    enabled: drawerMode !== null && permissions.canWrite,
  });

  const dossier = dossierQuery.data ?? null;
  const protocols = protocolsQuery.data?.protocols ?? [];
  const activeProto = React.useMemo(
    () =>
      protocols.find((p) => p.code.toUpperCase() === activeProtocol.toUpperCase()) ??
      protocols[0] ??
      null,
    [protocols, activeProtocol],
  );
  const currentStudy = React.useMemo(
    () =>
      (dossier?.studies ?? []).find(
        (s) => s.protocol_code.toUpperCase() === activeProtocol.toUpperCase(),
      ) ?? null,
    [dossier?.studies, activeProtocol],
  );

  React.useEffect(() => {
    setPreviewResult(null);
    setActionError(null);
    setMuPullData(null);
    if (currentStudy && Object.keys(currentStudy.input_payload).length > 0) {
      setDraftInput(cloneJsonObject(currentStudy.input_payload));
      setDraftIsSample(currentStudy.is_sample_data);
    } else {
      setDraftInput({});
      setDraftIsSample(false);
    }
  }, [selectedDossierId, activeProtocol, currentStudy?.id, currentStudy?.updated_at]);

  const mutations = useValidationMutations({
    activeCtxRef,
    dossier,
    activeProto,
    activeProtocol,
    currentStudy,
    draftInput,
    statusFilter,
    targetFilter,
    setStatusFilter,
    setTargetFilter,
    setDrawerMode,
    setSelectedDossierId,
    setLifecycleAction,
    setDraftInput,
    setDraftIsSample,
    setPreviewResult,
    setMuPullData,
    setVerifyResult,
    setNotice,
    setActionError,
  });

  const canEditStudy =
    permissions.canWrite && Boolean(dossier) && isDossierEditableStatus(dossier?.status);
  const plugin = PROTOCOL_EDITOR_REGISTRY[activeProtocol.toUpperCase()];
  const activeEnvelope = previewResult
    ? extractResultEnvelope(previewResult.result_payload)
    : extractResultEnvelope(currentStudy?.result_payload);
  const activeVerdict = previewResult?.verdict ?? currentStudy?.verdict ?? null;

  const handleLoadSample = () => {
    if (!activeProto) return;
    const sample = cloneJsonObject(activeProto.sample_payload);
    setDraftInput(sample);
    setDraftIsSample(true);
    setActionError(null);
    if (canEditStudy) {
      mutations.saveStudyMut.mutate({ isSample: true, payload: sample, runCompute: true });
    }
  };

  const handlePullSource = () => {
    if (activeProtocol.toUpperCase() === "ISO_20914_MU") {
      mutations.muPullMut.mutate({});
      return;
    }
    setNotice(getProtocolGuide(activeProtocol).pullSourceHint);
  };

  const handleApplyExcelPaste = (rawText: string): string | null => {
    if (!plugin?.applyExcelPaste) {
      return "Chuẩn này không hỗ trợ dán ma trận Excel.";
    }
    const res = plugin.applyExcelPaste(draftInput, rawText);
    if (res.error) return res.error;
    if (res.next) {
      setDraftInput(res.next);
      setDraftIsSample(false);
      setPreviewResult(null);
      setNotice("Đã nạp dữ liệu từ bảng Excel vào biểu mẫu.");
    }
    return null;
  };

  return {
    labReady, permissions,
    statusFilter, setStatusFilter, targetFilter, setTargetFilter,
    selectedDossierId, setSelectedDossierId, activeProtocol, setActiveProtocol,
    drawerMode, setDrawerMode, lifecycleAction, setLifecycleAction,
    draftInput, setDraftInput, draftIsSample, setDraftIsSample,
    previewResult, setPreviewResult, muPullData, verifyResult, setVerifyResult,
    notice, setNotice, actionError,
    protocolsQuery, guidesQuery, guidesByProtocol, dossiersQuery, dossierQuery, catalogsQuery,
    dossiers, dossier, protocols, activeProto, currentStudy,
    canEditStudy, plugin, activeEnvelope, activeVerdict,
    ...mutations,
    handleLoadSample, handlePullSource, handleApplyExcelPaste,
  };
}
