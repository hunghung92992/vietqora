import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { useAuth } from "@/contexts/auth-context";
import { eqaApi } from "../api";
import type {
  CreateProgramRequest,
  CreateRoundRequest,
  EqaAssigneeOption,
  EqaPermissions,
  EqaProgram,
  EqaRound,
  UpdateProgramRequest,
} from "../types";
import { eqaErrorText } from "./assigneeUi";
import { AssignRoundDrawer } from "./AssignRoundDrawer";
import { ProgramDrawer } from "./ProgramDrawer";
import { ProgramsCard } from "./ProgramsCard";
import { RoundFormDrawer } from "./RoundFormDrawer";
import {
  ASSIGNEE_FILTER_ME,
  ASSIGNEE_FILTER_UNASSIGNED,
  RoundsCard,
} from "./RoundsCard";

const EMPTY_PROGRAMS: EqaProgram[] = [];
const EMPTY_ROUNDS: EqaRound[] = [];
const EMPTY_ASSIGNEES: EqaAssigneeOption[] = [];

export function ProgramsRoundsTab({ permissions }: { permissions: EqaPermissions }) {
  const { me, isSuperAdmin } = useAuth();
  const client = useQueryClient();
  const [programQuery, setProgramQuery] = React.useState("");
  const [department, setDepartment] = React.useState("");
  const [includeVoid, setIncludeVoid] = React.useState(false);
  const [programId, setProgramId] = React.useState("");
  const [assigneeFilter, setAssigneeFilter] = React.useState("");
  const [drawer, setDrawer] = React.useState<"program" | "round" | "assign" | null>(null);
  const [editingProgram, setEditingProgram] = React.useState<EqaProgram | null>(null);
  const [assigningRound, setAssigningRound] = React.useState<EqaRound | null>(null);
  const [message, setMessage] = React.useState<string | null>(null);
  const [exportError, setExportError] = React.useState<string | null>(null);
  const [exporting, setExporting] = React.useState(false);
  const year = new Date().getFullYear();
  const activeTenantId = me?.super_context?.target_tenant_id ?? me?.tenant.id ?? "";
  const queryEnabled = Boolean(me) && !(isSuperAdmin && !me?.super_context);

  React.useEffect(() => {
    setProgramQuery("");
    setDepartment("");
    setProgramId("");
    setAssigneeFilter("");
    setDrawer(null);
    setEditingProgram(null);
    setAssigningRound(null);
    setMessage(null);
    setExportError(null);
  }, [activeTenantId]);

  const assignees = useQuery({
    queryKey: ["eqa", "assignees"],
    queryFn: eqaApi.listAssignees,
    enabled: queryEnabled,
  });
  const allPrograms = useQuery({
    queryKey: ["eqa", "programs", "all"],
    queryFn: () => eqaApi.listPrograms({}),
    enabled: queryEnabled,
  });
  const programs = useQuery({
    queryKey: ["eqa", "programs", programQuery, department],
    queryFn: () =>
      eqaApi.listPrograms({
        q: programQuery || undefined,
        department: department || undefined,
      }),
    enabled: queryEnabled,
  });

  const roundParams = React.useMemo(() => {
    if (assigneeFilter === ASSIGNEE_FILTER_ME) {
      return {
        program_id: programId || undefined,
        include_void: includeVoid,
        assigned_to: me?.user.id,
      };
    }
    if (assigneeFilter === ASSIGNEE_FILTER_UNASSIGNED) {
      return {
        program_id: programId || undefined,
        include_void: includeVoid,
        unassigned: true,
      };
    }
    return {
      program_id: programId || undefined,
      include_void: includeVoid,
      assigned_to: assigneeFilter || undefined,
    };
  }, [programId, includeVoid, assigneeFilter, me?.user.id]);

  const rounds = useQuery({
    queryKey: ["eqa", "rounds", roundParams],
    queryFn: () => eqaApi.listRounds(roundParams),
    enabled: queryEnabled,
  });

  const saveProgram = useMutation({
    mutationFn: (payload: CreateProgramRequest | UpdateProgramRequest) =>
      editingProgram
        ? eqaApi.updateProgram(editingProgram.id, payload as UpdateProgramRequest)
        : eqaApi.createProgram(payload as CreateProgramRequest),
    onSuccess: () => {
      setDrawer(null);
      setEditingProgram(null);
      setMessage("Đã lưu chương trình EQA.");
      void client.invalidateQueries({ queryKey: ["eqa", "programs"] });
    },
  });
  const createRound = useMutation({
    mutationFn: (body: CreateRoundRequest) => eqaApi.createRound(body),
    onSuccess: () => {
      setDrawer(null);
      setMessage("Đã tạo đợt mẫu EQA.");
      void client.invalidateQueries({ queryKey: ["eqa", "rounds"] });
    },
  });
  const updateAssignee = useMutation({
    mutationFn: ({ roundId, assignedTo }: { roundId: string; assignedTo: string | null }) =>
      eqaApi.updateRoundAssignee(roundId, assignedTo),
    onSuccess: (updated) => {
      setDrawer(null);
      setAssigningRound(null);
      setMessage(
        updated.assigned_to_name
          ? `Đã phân công ${updated.assigned_to_name} thực hiện đợt ${updated.round_code}.`
          : `Đã gỡ phân công đợt ${updated.round_code}.`,
      );
      void client.invalidateQueries({ queryKey: ["eqa", "rounds"] });
      void client.invalidateQueries({ queryKey: ["eqa", "round", updated.id] });
      void client.invalidateQueries({ queryKey: ["eqa", "review-form", updated.id] });
    },
  });

  const handleExport = async () => {
    if (exporting) return;
    setExporting(true);
    setMessage(null);
    setExportError(null);
    try {
      await eqaApi.exportAnnualPlanDocx(year);
      setMessage(`Đã tải kế hoạch ngoại kiểm năm ${year}.`);
    } catch (error) {
      setExportError(eqaErrorText(error));
    } finally {
      setExporting(false);
    }
  };

  const items = programs.data ?? EMPTY_PROGRAMS;
  const allProgramItems = allPrograms.data ?? EMPTY_PROGRAMS;
  const activeProgramItems = React.useMemo(
    () => allProgramItems.filter((item) => item.is_active),
    [allProgramItems],
  );
  const roundItems = rounds.data ?? EMPTY_ROUNDS;
  const assigneeOptions = assignees.data ?? EMPTY_ASSIGNEES;

  return (
    <div className="space-y-4">
      {message ? (
        <Alert role="status">
          <AlertDescription>{message}</AlertDescription>
        </Alert>
      ) : null}
      {exportError ? (
        <Alert variant="destructive" role="alert">
          <AlertDescription>{exportError}</AlertDescription>
        </Alert>
      ) : null}
      {assignees.isError ? (
        <Alert variant="destructive" role="alert">
          <AlertDescription>
            Không thể tải danh sách người thực hiện: {eqaErrorText(assignees.error)}
          </AlertDescription>
        </Alert>
      ) : null}
      <div className="grid min-w-0 grid-cols-1 gap-4 2xl:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
        <ProgramsCard
          items={items}
          loading={programs.isPending}
          error={programs.isError ? programs.error : null}
          permissions={permissions}
          programQuery={programQuery}
          department={department}
          onQueryChange={setProgramQuery}
          onDepartmentChange={setDepartment}
          onSearchSubmit={() => void programs.refetch()}
          onAdd={() => {
            saveProgram.reset();
            setEditingProgram(null);
            setDrawer("program");
          }}
          onEdit={(program) => {
            saveProgram.reset();
            setEditingProgram(program);
            setDrawer("program");
          }}
        />
        <RoundsCard
          rounds={roundItems}
          programs={allProgramItems}
          assignees={assigneeOptions}
          loading={rounds.isPending}
          error={rounds.isError ? rounds.error : null}
          permissions={permissions}
          currentUserId={me?.user.id}
          year={year}
          exporting={exporting}
          programId={programId}
          assigneeFilter={assigneeFilter}
          includeVoid={includeVoid}
          onProgramChange={setProgramId}
          onAssigneeFilterChange={setAssigneeFilter}
          onIncludeVoidChange={setIncludeVoid}
          onExport={() => void handleExport()}
          onCreate={() => {
            createRound.reset();
            setDrawer("round");
          }}
          onAssign={(round) => {
            updateAssignee.reset();
            setAssigningRound(round);
            setDrawer("assign");
          }}
        />
      </div>

      {drawer === "program" ? (
        <ProgramDrawer
          key={`program-${editingProgram?.id ?? "new"}`}
          open
          program={editingProgram}
          saving={saveProgram.isPending}
          error={saveProgram.error}
          onClose={() => {
            if (saveProgram.isPending) return;
            saveProgram.reset();
            setDrawer(null);
            setEditingProgram(null);
          }}
          onSubmit={(payload) => saveProgram.mutate(payload)}
        />
      ) : null}
      {drawer === "round" ? (
        <RoundFormDrawer
          key="round-create"
          open
          programs={activeProgramItems}
          assignees={assigneeOptions}
          assigneesLoading={assignees.isPending}
          saving={createRound.isPending}
          error={createRound.error}
          onClose={() => {
            if (createRound.isPending) return;
            createRound.reset();
            setDrawer(null);
          }}
          onSubmit={(body) => createRound.mutate(body)}
        />
      ) : null}
      {drawer === "assign" && assigningRound ? (
        <AssignRoundDrawer
          key={`round-assign-${assigningRound.id}`}
          open
          round={assigningRound}
          assignees={assigneeOptions}
          assigneesLoading={assignees.isPending}
          assigneesError={assignees.isError}
          saving={updateAssignee.isPending}
          error={updateAssignee.error}
          onClose={() => {
            if (updateAssignee.isPending) return;
            updateAssignee.reset();
            setDrawer(null);
            setAssigningRound(null);
          }}
          onSubmit={(roundId, assignedTo) =>
            updateAssignee.mutate({ roundId, assignedTo })
          }
        />
      ) : null}
    </div>
  );
}
