import { useEffect, useId, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { useQueryClient } from "@tanstack/react-query";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { apiClient } from "@/lib/api";
import type { IqcOperationalChainDto, IqcRunResultDto, IqcWorklistPreviewDto, RecordIqcRunRequest } from "@/lib/types";
import {
  chainGroupKey, formatNumCompact, formatTeaCompact, groupOperationalChains, parseClinicalDecimal,
  vietnamDateTimeToUtcIso, vietnamIsoDateFromInstant, vietnamNowTimeHm, vietnamTodayIso,
} from "./constants";
import { downloadIqcTemplate, matchIqcRows, pastedIqcRows, readIqcWorkbook } from "./iqc-import";
import { IqcGrade, IqcRejectConfirm, IqcSavedRuns, IqcStatus, IqcSummary, type IqcSavedRun } from "./IqcReview";

const LEVELS = [1, 2, 3] as const;
const headCell = "border-b px-2 py-2 text-left font-medium";
const bodyCell = "border-b px-2 py-1.5 align-top";

interface DraftPoint {
  chain: IqcOperationalChainDto;
  raw: string;
}

interface DraftRun {
  key: string;
  name: string;
  points: DraftPoint[];
}

interface Props {
  source: "MANUAL" | "EXCEL";
  machineChains: IqcOperationalChainDto[];
  scopedChains: IqcOperationalChainDto[];
  runDate: string;
  time: string;
  acrossLevel: boolean;
  hasCapaModule: boolean;
  onBusy: (busy: boolean) => void;
  onFullMachine: () => void;
  onConfigure?: (chain: IqcOperationalChainDto) => void;
}

function hasEffectiveTarget(chain: IqcOperationalChainDto): boolean {
  const target = chain.target;
  if (!target) return false;
  if (chain.data_type !== "QUANT") return Boolean(target.step_target);
  return target.target_mean !== null && target.target_sd !== null && target.target_sd > 0;
}

function toPoint({ chain, raw }: DraftPoint) {
  if (!chain.target || !hasEffectiveTarget(chain)) return { error: "Chưa có mục tiêu hiệu lực." } as const;
  if (chain.data_type !== "QUANT") {
    if (!chain.target.step_target?.levels.includes(raw)) {
      return { error: "Kết quả không thuộc thang bậc đang hiệu lực." } as const;
    }
    return { input: { chain_id: chain.id, qual_value: raw } } as const;
  }
  const value = parseClinicalDecimal(raw);
  if (value === null || Math.abs(value) > 1e12) {
    return { error: "Nhập số hữu hạn trong khoảng ±10¹²." } as const;
  }
  return { input: { chain_id: chain.id, value } } as const;
}

function draftRuns(drafts: DraftRun[]) {
  return drafts.map((draft) => {
    const points = draft.points.map(toPoint);
    const errors = new Map(draft.points.flatMap(({ chain }, index) => {
      const point = points[index];
      return "error" in point ? [[chain.id, point.error] as const] : [];
    }));
    return { ...draft, errors, inputs: points.flatMap((point) => "input" in point ? [point.input] : []) };
  });
}

export function IqcWorklist({
  source, machineChains, scopedChains, runDate, time, acrossLevel, hasCapaModule, onBusy, onFullMachine, onConfigure,
}: Props) {
  const client = useQueryClient();
  const manualCaptionId = useId();
  const excelCaptionId = useId();
  const [values, setValues] = useState<Record<string, string>>({});
  const [lots, setLots] = useState<Record<string, string>>({});
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [selectedOnly, setSelectedOnly] = useState(false);
  const [search, setSearch] = useState("");
  const [enterDirection, setEnterDirection] = useState<"down" | "next">("down");
  const [pasted, setPasted] = useState("");
  const [rawFileRows, setRawFileRows] = useState<string[][]>([]);
  const [importError, setImportError] = useState("");
  const [reading, setReading] = useState(false);
  const importVersion = useRef(0);
  const [saveError, setSaveError] = useState("");
  const [saved, setSaved] = useState<IqcSavedRun[]>([]);
  const [submitting, setSubmitting] = useState(false);
  const saving = useRef(false);
  const [confirm, setConfirm] = useState<Review | null>(null);
  const [retry, setRetry] = useState(0);
  const [review, setReview] = useState<Review | null>(null);
  const [previewFailure, setPreviewFailure] = useState<{ key: string; message: string } | null>(null);
  const table = useRef<HTMLTableElement>(null);
  const groups = useMemo(() => groupOperationalChains(scopedChains), [scopedChains]);
  const machineGroups = useMemo(() => groupOperationalChains(machineChains), [machineChains]);

  const manualRows = groups.map((group) => ({
    group,
    cells: LEVELS.map((level) => {
      const candidates = group.levels.find((item) => item.level_no === level)?.chains ?? [];
      const choice = lots[`${group.key}:${level}`];
      const chain = candidates.find((candidate) => candidate.id === choice)
        ?? candidates.find(hasEffectiveTarget)
        ?? candidates[0];
      return { level, candidates, chain };
    }),
  }));
  const query = search.trim().toLocaleLowerCase("vi");
  const shownRows = manualRows.filter(({ group }) =>
    (!selectedOnly || selected.has(group.key))
    && `${group.test_code} ${group.test_name}`.toLocaleLowerCase("vi").includes(query),
  );

  const imported = useMemo(() => {
    try {
      return { rows: matchIqcRows(rawFileRows, machineChains, scopedChains), error: "" };
    } catch (error) {
      return { rows: [], error: error instanceof Error ? error.message : "Không thể đối chiếu tệp." };
    }
  }, [rawFileRows, machineChains, scopedChains]);

  const excelDrafts = new Map<string, DraftRun>();
  for (const row of imported.rows) {
    if (!row.chain || row.error) continue;
    const chain = row.chain;
    const key = chainGroupKey(chain.equipment_id, chain.test_id, chain.method_name);
    const draft = excelDrafts.get(key) ?? { key, name: chain.test_code, points: [] };
    draft.points.push({ chain, raw: row.value });
    excelDrafts.set(key, draft);
  }

  const drafts = draftRuns(source === "EXCEL" ? [...excelDrafts.values()] : manualRows.flatMap(({ group, cells }) => {
    if (!selected.has(group.key)) return [];
    const points = cells.flatMap(({ chain }) => {
      const raw = chain ? values[chain.id]?.trim() : "";
      return chain && raw ? [{ chain, raw }] : [];
    });
    return points.length ? [{ key: group.key, name: group.test_code, points }] : [];
  }));
  const valid = drafts.filter((draft) => !draft.errors.size);
  const inputKey = JSON.stringify(valid.map(({ inputs }) => inputs));
  const tooMany = valid.length > 250;
  const reviewKey = JSON.stringify([source, runDate, time, acrossLevel, retry, inputKey]);
  const hasImportErrors = source === "EXCEL" && (reading || Boolean(importError || imported.error) || imported.rows.some((row) => row.error));
  const activeReview = review?.key === reviewKey ? review : null;
  const activeFailure = previewFailure?.key === reviewKey ? previewFailure.message : null;

  useEffect(() => {
    if (inputKey === "[]" || tooMany) return;
    let current = true;
    const controller = new AbortController();
    const timer = window.setTimeout(async () => {
      try {
        const usesServerTime = !time && runDate === vietnamTodayIso();
        const stamp = usesServerTime ? undefined : vietnamDateTimeToUtcIso(runDate, time || vietnamNowTimeHm());
        if (stamp === null) throw new Error("Kiểm tra ngày và giờ chạy.");
        const points = JSON.parse(inputKey) as RecordIqcRunRequest["points"][];
        const runs = points.map((items): RecordIqcRunRequest => ({
          measured_at: stamp, source, across_level: acrossLevel, points: items,
        }));
        const rows = await apiClient.previewIqcWorklist(runs, controller.signal);
        if (rows.some((row) => "result" in row && vietnamIsoDateFromInstant(row.result.measured_at) !== runDate)) {
          throw new Error("Ngày chạy đã đổi. Kiểm tra ngày và đánh giá lại.");
        }
        if (current) {
          setPreviewFailure(null);
          setReview({ key: reviewKey, runs, rows });
        }
      } catch (error) {
        if (current) setPreviewFailure({
          key: reviewKey, message: error instanceof Error ? error.message : "Không thể đánh giá trước khi lưu.",
        });
      }
    }, 300);
    return () => { current = false; controller.abort(); window.clearTimeout(timer); };
  }, [source, runDate, time, acrossLevel, reviewKey, inputKey, tooMany]);

  const resultRows = new Map<string, IqcWorklistPreviewDto>();
  const grades = new Map<string, IqcRunResultDto["points"][number]>();
  const graded: IqcRunResultDto[] = [];
  activeReview?.rows.forEach((row, index) => {
    const draft = valid[index];
    if (!draft) return;
    resultRows.set(draft.key, row);
    if ("result" in row) {
      graded.push(row.result);
      row.result.points.forEach((point) => grades.set(point.chain_id, point));
    }
  });
  const fieldErrors = new Map(drafts.flatMap((draft) => [...draft.errors]));
  const canSave = Boolean(activeReview && drafts.length > 0 && graded.length === drafts.length && !hasImportErrors);
  const rejects = graded.filter((result) => result.status === "REJECT").length;

  function setPicked(key: string, checked: boolean) {
    setSelected((current) => {
      const next = new Set(current);
      if (checked) next.add(key);
      else next.delete(key);
      return next;
    });
  }

  function quickPick(mode: "all" | "today" | "clear") {
    const candidates = machineGroups.filter((group) =>
      group.allChains.some(hasEffectiveTarget)
      && (mode !== "today" || !group.allChains.some((chain) => chain.has_run_today)),
    );
    if (mode !== "clear") onFullMachine();
    setSelected(new Set(mode === "clear" ? [] : candidates.map((group) => group.key)));
  }

  function editValue(group: string, chain: string, raw: string) {
    setValues((previous) => ({ ...previous, [chain]: raw }));
    setPicked(group, true);
    setSaveError("");
  }

  function moveOnEnter(event: KeyboardEvent<HTMLInputElement | HTMLSelectElement>) {
    if (event.key !== "Enter" || event.altKey || event.ctrlKey || event.metaKey || event.nativeEvent.isComposing) return;
    const fields = Array.from(table.current?.querySelectorAll<HTMLElement>("[data-iqc-input]:not(:disabled)") ?? []);
    const field = event.currentTarget;
    const position = fields.indexOf(field);
    if (position === -1) return;
    const reverse = event.shiftKey;
    const next = enterDirection === "next"
      ? fields[reverse ? position - 1 : position + 1]
      : reverse
        ? [...fields.slice(0, position)].reverse().find((item) => item.dataset.level === field.dataset.level)
        : fields.slice(position + 1).find((item) => item.dataset.level === field.dataset.level);
    if (next) {
      event.preventDefault();
      next.focus();
      if (next instanceof HTMLInputElement) next.select();
    }
  }

  async function importFile(file: File) {
    const version = ++importVersion.current;
    setReading(true);
    setImportError("");
    setRawFileRows([]);
    try {
      const rows = await readIqcWorkbook(file);
      if (version === importVersion.current) setRawFileRows(rows);
    } catch (error) {
      if (version === importVersion.current) {
        setImportError(error instanceof Error ? error.message : "Không thể đọc tệp.");
      }
    } finally {
      if (version === importVersion.current) setReading(false);
    }
  }

  function applyPaste() {
    importVersion.current++;
    setReading(false);
    setImportError("");
    setRawFileRows([]);
    try {
      setRawFileRows(pastedIqcRows(pasted));
    } catch (error) {
      setImportError(error instanceof Error ? error.message : "Không thể đọc dữ liệu dán.");
    }
  }

  async function save(snapshot: Review) {
    if (saving.current || !canSave || snapshot.key !== reviewKey) return;
    saving.current = true;
    setSubmitting(true);
    onBusy(true);
    setSaveError("");
    try {
      const request = snapshot.runs.map((run, index) => ({
        ...run, measured_at: graded[index].measured_at, review_key: graded[index].review_key,
      }));
      const results = await apiClient.recordIqcWorklist(request);
      setSaved(results.map((result, index) => ({ name: valid[index].name, result })));
      if (source === "EXCEL") {
        setRawFileRows([]);
        setPasted("");
      } else {
        setValues((previous) => {
          const next = { ...previous };
          request.forEach((run) => run.points.forEach((point) => delete next[point.chain_id]));
          return next;
        });
      }
      await client.invalidateQueries({ queryKey: ["mod003-iqc"] });
    } catch (error) {
      setSaveError(error instanceof Error ? error.message : "Không thể lưu mẻ IQC.");
      setRetry((value) => value + 1);
    } finally {
      setConfirm(null);
      saving.current = false;
      setSubmitting(false);
      onBusy(false);
    }
  }

  return (
    <div className="space-y-3">
      <fieldset disabled={submitting} className="min-w-0 space-y-3">
        <legend className="sr-only">Nhập kết quả mẻ nội kiểm IQC</legend>
        {source === "MANUAL" ? (
          <>
            <div className="flex flex-wrap items-end gap-2 rounded-md border bg-card p-3">
              <div className="flex flex-wrap items-center gap-2">
                <Button type="button" size="sm" variant="outline" onClick={() => quickPick("all")}>Chọn tất cả (Full máy)</Button>
                <Button type="button" size="sm" variant="outline" onClick={() => quickPick("today")}>Chỉ chọn chưa chạy hôm nay</Button>
                <Button type="button" size="sm" variant="ghost" onClick={() => quickPick("clear")}>Bỏ chọn</Button>
              </div>
              <label className="grid gap-1 text-xs">Tìm mã hoặc tên xét nghiệm
                <Input type="search" value={search} onChange={(event) => setSearch(event.target.value)}
                  autoCorrect="off" autoCapitalize="none" spellCheck={false}
                  className="h-auto min-h-9 py-1.5 text-base sm:min-h-8 sm:py-1 sm:text-xs" />
              </label>
              <label className="grid gap-1 text-xs">Hướng phím Enter
                <Select value={enterDirection} className="h-auto min-h-9 py-1.5 text-base sm:min-h-8 sm:py-1 sm:text-xs"
                  onChange={(event) => setEnterDirection(event.target.value === "next" ? "next" : "down")}>
                  <option value="down">↓ Xuống dòng theo cùng mức</option>
                  <option value="next">→ Sang mức kế tiếp</option>
                </Select>
              </label>
              <label className="inline-flex min-h-8 cursor-pointer items-center gap-1.5 text-xs [@media(pointer:coarse)]:min-h-11">
                <input type="checkbox" className="size-4 accent-primary" checked={selectedOnly} onChange={(event) => setSelectedOnly(event.target.checked)} />
                Chỉ hiện mục đã chọn
              </label>
            </div>
            <div className="max-h-[min(70vh,680px)] max-w-full overflow-auto overscroll-contain rounded-md border bg-card" role="region" tabIndex={0} aria-labelledby={manualCaptionId}>
              <table className="w-full min-w-[760px] border-separate border-spacing-0 text-xs" ref={table}>
                <caption id={manualCaptionId} className="sr-only">Bảng lưới nhập mẻ IQC</caption>
                <thead className="sticky top-0 z-10 bg-slate-50">
                  <tr>
                    <th scope="col" className={headCell}>Chọn</th>
                    <th scope="col" className={headCell}>Xét nghiệm</th>
                    {LEVELS.map((level) => <th key={level} scope="col" className={headCell}>Mức {level}</th>)}
                    <th scope="col" className={headCell}>Đánh giá</th>
                  </tr>
                </thead>
                <tbody>
                  {shownRows.map(({ group, cells }) => {
                    const row = resultRows.get(group.key);
                    const hasAnyTarget = cells.some(({ chain }) => chain && hasEffectiveTarget(chain));
                    return (
                      <tr key={group.key} className={selected.has(group.key) ? "bg-primary/5" : undefined}>
                        <td className={bodyCell}>
                          <label className="inline-flex min-h-6 min-w-6 cursor-pointer items-center justify-center rounded [@media(pointer:coarse)]:min-h-11 [@media(pointer:coarse)]:min-w-11">
                            <input type="checkbox" className="size-4 accent-primary" checked={selected.has(group.key)}
                              disabled={!hasAnyTarget}
                              aria-label={`Chọn ${group.test_code}`}
                              onChange={(event) => setPicked(group.key, event.target.checked)} />
                          </label>
                        </td>
                        <th scope="row" className={`${bodyCell} w-40 text-left font-normal`}>
                          <span className="font-semibold">{group.test_code}</span>
                          <div>{group.test_name}</div>
                          {group.method_name && <div className="text-muted-foreground">{group.method_name}</div>}
                        </th>
                        {cells.map(({ level, candidates, chain }) => {
                          const hasFieldError = Boolean(chain && fieldErrors.has(chain.id));
                          const errId = chain ? `iqc-err-${chain.id}` : undefined;
                          return (
                          <td key={level} className={`${bodyCell} min-w-36`}>
                            {chain && (
                              <div className="space-y-1">
                                {candidates.length > 1 ? (
                                  <Select className="h-auto min-h-8 py-1 text-base sm:min-h-7 sm:text-xs" aria-label={`Lô ${group.test_code} mức ${level}`} value={chain.id}
                                    onChange={(event) => setLots((previous) => ({ ...previous, [`${group.key}:${level}`]: event.target.value }))}>
                                    {candidates.map((item) => (
                                      <option value={item.id} key={item.id}>
                                        {item.lot_number}{!hasEffectiveTarget(item) ? " · Chưa có mục tiêu" : ""}
                                      </option>
                                    ))}
                                  </Select>
                                ) : <span className="font-medium">{chain.lot_number}</span>}
                                {chain.target && hasEffectiveTarget(chain) ? (
                                  <>
                                    {chain.data_type === "QUANT" ? (
                                      <>
                                        <p className="text-muted-foreground tabular-nums">
                                          Mean {formatNumCompact(chain.target.target_mean)} · SD {formatNumCompact(chain.target.target_sd)} · TEa {formatTeaCompact(chain.target.tea_percent)}
                                        </p>
                                        <Input value={values[chain.id] ?? ""} inputMode="decimal" enterKeyHint="next"
                                          className="h-auto min-h-9 py-1.5 text-right text-base tabular-nums sm:min-h-8 sm:py-1 sm:text-xs"
                                          autoComplete="off" spellCheck={false}
                                          aria-label={`Kết quả ${group.test_code} mức ${level}`}
                                          aria-invalid={hasFieldError || undefined}
                                          aria-describedby={hasFieldError ? errId : undefined}
                                          data-iqc-input data-level={level}
                                          onKeyDown={moveOnEnter}
                                          onChange={(event) => editValue(group.key, chain.id, event.target.value)} />
                                      </>
                                    ) : (
                                      <>
                                        <p className="text-muted-foreground">
                                          Đích {chain.target.step_target?.expected} · ±{chain.target.step_target?.tolerance_steps} bậc
                                        </p>
                                        <Select value={values[chain.id] ?? ""} className="h-auto min-h-9 py-1.5 text-base sm:min-h-8 sm:py-1 sm:text-xs"
                                          aria-label={`Kết quả ${group.test_code} mức ${level}`}
                                          aria-invalid={hasFieldError || undefined}
                                          aria-describedby={hasFieldError ? errId : undefined}
                                          data-iqc-input data-level={level} onKeyDown={moveOnEnter}
                                          onChange={(event) => editValue(group.key, chain.id, event.target.value)}>
                                          <option value="">Chọn kết quả</option>
                                          {chain.target.step_target?.levels.map((item) => <option key={item}>{item}</option>)}
                                        </Select>
                                        <div className="flex flex-wrap gap-1">
                                          {chain.target.step_target?.levels.slice(0, 8).map((item) => (
                                            <Button key={item} type="button" size="sm" variant={values[chain.id] === item ? "default" : "outline"}
                                              tabIndex={-1} className="h-auto min-h-6 min-w-6 px-2 py-0.5 [@media(pointer:coarse)]:min-h-11 [@media(pointer:coarse)]:min-w-11"
                                              aria-pressed={values[chain.id] === item}
                                              onClick={() => editValue(group.key, chain.id, item)}>{item}</Button>
                                          ))}
                                        </div>
                                      </>
                                    )}
                                    {hasFieldError && <div id={errId} className="text-destructive">{fieldErrors.get(chain.id)}</div>}
                                    {grades.has(chain.id) && <IqcGrade point={grades.get(chain.id)!} />}
                                  </>
                                ) : (
                                  <p className="text-muted-foreground">
                                    Chưa có mục tiêu
                                    {onConfigure && chain.data_type !== "QUANT" && (
                                      <Button type="button" size="sm" variant="link" onClick={() => onConfigure(chain)}>Thiết lập</Button>
                                    )}
                                  </p>
                                )}
                              </div>
                            )}
                          </td>
                          );
                        })}
                        <td className={bodyCell}>
                          {row && ("result" in row ? <IqcStatus status={row.result.status} /> : <span className="text-destructive">{row.error}</span>)}
                        </td>
                      </tr>
                    );
                  })}
                  {!shownRows.length && <tr><td className="p-4 text-muted-foreground" colSpan={6}>Không có xét nghiệm phù hợp.</td></tr>}
                </tbody>
              </table>
            </div>
          </>
        ) : (
          <>
            <div className="grid gap-3 rounded-md border bg-card p-3 md:grid-cols-2">
              <div className="space-y-2">
                <label className="grid gap-1 text-xs">Tệp kết quả (.xlsx hoặc .csv)
                  <Input type="file" accept=".xlsx,.csv" className="text-base sm:text-sm" onChange={(event) => {
                    const file = event.target.files?.[0];
                    if (file) void importFile(file);
                    event.target.value = "";
                  }} />
                </label>
                <Button type="button" variant="outline" size="sm" disabled={!machineChains.length}
                  onClick={() => downloadIqcTemplate(machineChains)}>Tải file mẫu của máy (.csv)</Button>
                {reading && <p role="status" className="text-xs">Đang đọc tệp…</p>}
              </div>
              <div className="space-y-1.5">
                <label className="grid gap-1 text-xs">Dán trực tiếp từ Excel
                  <Textarea value={pasted} onChange={(event) => setPasted(event.target.value)}
                    className="min-h-16 text-base sm:text-sm" maxLength={200_000}
                    aria-describedby="iqc-paste-guide" />
                </label>
                <p id="iqc-paste-guide" className="text-xs text-muted-foreground">
                  Chọn một xét nghiệm để dán riêng các giá trị. Khi dán nhiều xét nghiệm, dùng các cột trong tệp mẫu.
                </p>
                <Button type="button" size="sm" variant="outline" disabled={!pasted.trim()} onClick={applyPaste}>Đối chiếu dữ liệu</Button>
              </div>
            </div>
            {(importError || imported.error) && <p role="alert" className="text-sm text-destructive">{importError || imported.error}</p>}
            {rawFileRows.length > 0 && (
              <div className="max-h-[min(70vh,680px)] max-w-full overflow-auto overscroll-contain rounded-md border bg-card" role="region" tabIndex={0} aria-labelledby={excelCaptionId}>
                <table className="w-full min-w-[640px] border-separate border-spacing-0 text-xs">
                  <caption id={excelCaptionId} className="sr-only">Bảng đối chiếu dữ liệu Excel</caption>
                  <thead className="sticky top-0 z-10 bg-slate-50"><tr>
                    <th className={headCell} scope="col">Dòng</th>
                    <th className={headCell} scope="col">Xét nghiệm</th>
                    <th className={headCell} scope="col">Lô QC</th>
                    <th className={headCell} scope="col">Mức</th>
                    <th className="border-b px-2 py-2 text-right font-medium" scope="col">Kết quả</th>
                    <th className={headCell} scope="col">Đối chiếu và đánh giá</th>
                  </tr></thead>
                  <tbody>
                    {imported.rows.map((row) => {
                      const chain = row.chain;
                      const key = chain && chainGroupKey(chain.equipment_id, chain.test_id, chain.method_name);
                      const grading = key ? resultRows.get(key) : undefined;
                      const grade = chain ? grades.get(chain.id) : undefined;
                      const reason = row.error || (chain && fieldErrors.get(chain.id)) || (grading && "error" in grading ? grading.error : null);
                      return (
                        <tr key={row.line}>
                          <th scope="row" className={`${bodyCell} text-left font-normal tabular-nums`}>{row.line}</th>
                          <td className={bodyCell}>{chain ? `${chain.test_code} · ${chain.test_name}` : row.test}</td>
                          <td className={bodyCell}>{chain?.lot_number ?? row.lot}</td>
                          <td className={`${bodyCell} tabular-nums`}>{chain?.level_no ?? row.level}</td>
                          <td className={`${bodyCell} text-right tabular-nums`}>{row.value}</td>
                          <td className={bodyCell}>{reason ? <span className="text-destructive">{reason}</span> : grade ? <IqcGrade point={grade} /> : "Đã đối chiếu"}</td>
                        </tr>
                      );
                    })}
                    {!imported.rows.length && <tr><td colSpan={6} className="p-3 text-muted-foreground">Chưa có dòng nhập kết quả.</td></tr>}
                  </tbody>
                </table>
              </div>
            )}
          </>
        )}
        <div className="flex flex-wrap items-center gap-3 rounded-md border bg-card p-3">
          <IqcSummary results={graded} />
          {drafts.length > 0 && !activeReview && !activeFailure && valid.length > 0 && !tooMany && <span role="status" className="text-xs">Đang đánh giá…</span>}
          <Button type="button" disabled={!canSave || submitting} onClick={() => {
            if (!activeReview || !canSave) return;
            if (rejects > 0) setConfirm(activeReview);
            else void save(activeReview);
          }}>{submitting ? "Đang lưu…" : "Lưu mẻ"}</Button>
        </div>
        {tooMany && <p role="alert" className="text-sm text-destructive">Tối đa 250 lượt mỗi mẻ.</p>}
        {activeFailure && <p role="alert" className="text-sm text-destructive">{activeFailure}
          <Button type="button" variant="link" size="sm" onClick={() => setRetry((value) => value + 1)}>Đánh giá lại</Button>
        </p>}
        {saveError && <p role="alert" className="text-sm text-destructive">{saveError}</p>}
      </fieldset>
      <IqcRejectConfirm count={confirm?.key === reviewKey ? rejects : 0} busy={submitting}
        onClose={() => setConfirm(null)} onSave={async () => { if (confirm) await save(confirm); }}
        hasCapaModule={hasCapaModule} />
      <IqcSavedRuns runs={saved} hasCapaModule={hasCapaModule} />
    </div>
  );
}

interface Review {
  key: string;
  runs: RecordIqcRunRequest[];
  rows: IqcWorklistPreviewDto[];
}
