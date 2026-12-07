import type {
  IqcChartPointDto,
  IqcOperationalChainDto,
  IqcStepTargetDto,
  IqcTargetDto,
} from "@/lib/types";
import {
  formatDateVn,
  normalizeRunStatus,
  vietnamIsoDateFromInstant,
} from "@/components/mod003_iqc/constants";

export type LevelNumber = 1 | 2 | 3;

export const MAX_CHART_CHAIN_BATCH = 24;
export const CLSI_C24_MIN_POINTS = 20;
const OVERLAP_MEAN_GAP_SD = 1.5;
const OVERLAP_SD_RATIO = 1.5;

export interface LevelVisualStyle {
  levelNo: LevelNumber;
  stroke: string;
  tintBg: string;
  tintBorder: string;
  label: string;
  shortLabel: string;
}

export const LEVEL_STYLES: Record<LevelNumber, LevelVisualStyle> = {
  1: {
    levelNo: 1,
    stroke: "#0f4c81",
    tintBg: "#eff6ff",
    tintBorder: "#93c5fd",
    label: "Mức 1",
    shortLabel: "L1",
  },
  2: {
    levelNo: 2,
    stroke: "#0f766e",
    tintBg: "#f0fdfa",
    tintBorder: "#5eead4",
    label: "Mức 2",
    shortLabel: "L2",
  },
  3: {
    levelNo: 3,
    stroke: "#7c3aed",
    tintBg: "#f5f3ff",
    tintBorder: "#c4b5fd",
    label: "Mức 3",
    shortLabel: "L3",
  },
};

export interface LotVisualStyle {
  rank: number;
  symbol: "circle" | "diamond" | "triangle" | "rect";
  lineType: "solid" | "dashed" | "dotted" | number[];
  shapeLabel: string;
  shortLineLabel: string;
}

export const LOT_VISUAL_STYLES: readonly LotVisualStyle[] = [
  {
    rank: 0,
    symbol: "circle",
    lineType: "solid",
    shapeLabel: "Tròn · nét liền",
    shortLineLabel: "Nét liền",
  },
  {
    rank: 1,
    symbol: "diamond",
    lineType: "dashed",
    shapeLabel: "Thoi · nét đứt",
    shortLineLabel: "Nét đứt",
  },
  {
    rank: 2,
    symbol: "triangle",
    lineType: [6, 3, 2, 3],
    shapeLabel: "Tam giác · chấm gạch",
    shortLineLabel: "Chấm gạch",
  },
  {
    rank: 3,
    symbol: "rect",
    lineType: "dotted",
    shapeLabel: "Vuông · nét chấm",
    shortLineLabel: "Nét chấm",
  },
];

export function formatClinicalNumber(
  val: number | null | undefined,
  minDecimals = 2,
  maxDecimals = 4,
): string {
  if (val === null || val === undefined || !Number.isFinite(val)) return "—";
  const fixed = val.toFixed(maxDecimals);
  const dotIdx = fixed.indexOf(".");
  if (dotIdx < 0) return fixed;
  let end = fixed.length;
  const minEnd = minDecimals > 0 ? dotIdx + 1 + minDecimals : dotIdx;
  while (end > minEnd && fixed[end - 1] === "0") {
    end -= 1;
  }
  if (end === dotIdx + 1 && minDecimals === 0) {
    end = dotIdx;
  }
  return fixed.slice(0, end);
}

export interface PlottedIqcPoint {
  point: IqcChartPointDto;
  target: IqcTargetDto | null;
  lotNumber: string;
  qcLotId: string;
  chainId: string;
  levelNo: LevelNumber;
  seriesName: string;
  resetOnLotChange: boolean;
}

export interface ChartSeriesInput {
  chain: IqcOperationalChainDto;
  seriesName: string;
  levelStyle: LevelVisualStyle;
  lotStyle: LotVisualStyle;
  targets: IqcTargetDto[];
  points: PlottedIqcPoint[];
}

export interface SeriesSummaryStats {
  chainId: string;
  seriesName: string;
  levelNo: LevelNumber;
  lotNumber: string;
  qcLotId: string;
  levelStyle: LevelVisualStyle;
  lotStyle: LotVisualStyle;
  isActiveOnDay: boolean;
  dateRangeLabel: string;
  totalCount: number;
  validCount: number;
  excludedCount: number;
  passCount: number;
  warningCount: number;
  rejectCount: number;
  violatedPointCount: number;
  ruleViolationCount: number;
  lowNWarning: boolean;
  targetMean: number | null;
  targetSd: number | null;
  observedMean: number | null;
  observedSd: number | null;
  cvPct: number | null;
  teaPercent: number | null;
  targetCount: number;
  stepExpected: string | null;
  stepTolerance: number | null;
  stepPassPct: number | null;
}

export interface TimelineSlot {
  slotIdx: number;
  measuredAt: string;
  timestampMs: number;
  batchIds: string[];
  items: PlottedIqcPoint[];
}

export interface DividerMarker {
  slotIdx: number;
  kind: "lot" | "target";
  label: string;
  compactLabel: string;
}

export interface LotBridgeLink {
  levelNo: LevelNumber;
  fromSeriesName: string;
  toSeriesName: string;
  fromSlot: number;
  fromItem: PlottedIqcPoint;
  toSlot: number;
  toItem: PlottedIqcPoint;
}

export interface StepDeltaInfo {
  actualIdx: number;
  expectedIdx: number;
  delta: number;
  tolerance: number;
  expectedLabel: string;
  levels: string[];
}

export interface StepCompatibilityInfo {
  canUseRawScale: boolean;
  hasDifferentExpected: boolean;
  hasDifferentTolerances: boolean;
  orderedLevels: string[];
  maxTolerance: number;
  commonTolerance: number | null;
}

export function buildSeriesNames(
  chains: IqcOperationalChainDto[],
): Map<string, string> {
  const counts = new Map<string, number>();
  for (const c of chains) {
    const base = `Mức ${c.level_no} · ${c.lot_number}`;
    counts.set(base, (counts.get(base) ?? 0) + 1);
  }
  const seen = new Map<string, number>();
  const names = new Map<string, string>();
  for (const c of chains) {
    const base = `Mức ${c.level_no} · ${c.lot_number}`;
    if ((counts.get(base) ?? 0) <= 1) {
      names.set(c.id, base);
    } else {
      const idx = (seen.get(base) ?? 0) + 1;
      seen.set(base, idx);
      names.set(c.id, `${base} (#${idx})`);
    }
  }
  return names;
}

export function assignLotVisualStyles(
  chains: IqcOperationalChainDto[],
  earliestTsByChain?: Map<string, number>,
): Map<string, LotVisualStyle> {
  const assignedByLotId = new Map<string, LotVisualStyle>();
  const byLevel = new Map<LevelNumber, IqcOperationalChainDto[]>();
  for (const c of chains) {
    const list = byLevel.get(c.level_no) ?? [];
    list.push(c);
    byLevel.set(c.level_no, list);
  }

  const sortedLevels = Array.from(byLevel.keys()).sort((a, b) => a - b);
  for (const lvl of sortedLevels) {
    const levelChains = [...(byLevel.get(lvl) ?? [])].sort((a, b) => {
      const tsA = earliestTsByChain?.get(a.id) ?? Number.MAX_SAFE_INTEGER;
      const tsB = earliestTsByChain?.get(b.id) ?? Number.MAX_SAFE_INTEGER;
      if (tsA !== tsB) return tsA - tsB;
      const effA = a.target?.effective_from ?? "9999-12-31";
      const effB = b.target?.effective_from ?? "9999-12-31";
      if (effA !== effB) return effA.localeCompare(effB);
      return a.lot_number.localeCompare(b.lot_number, "vi");
    });

    const usedRanksInLevel = new Set<number>();
    for (const c of levelChains) {
      const existing = assignedByLotId.get(c.qc_lot_id);
      if (existing) {
        usedRanksInLevel.add(existing.rank);
      }
    }

    let nextRank = 0;
    for (const c of levelChains) {
      if (assignedByLotId.has(c.qc_lot_id)) continue;
      while (usedRanksInLevel.has(nextRank)) {
        nextRank += 1;
      }
      const style = LOT_VISUAL_STYLES[nextRank % LOT_VISUAL_STYLES.length];
      assignedByLotId.set(c.qc_lot_id, {
        ...style,
        rank: nextRank,
      });
      usedRanksInLevel.add(nextRank);
      nextRank += 1;
    }
  }

  return assignedByLotId;
}

export function computeSeriesSummaryStats(
  seriesList: ChartSeriesInput[],
): SeriesSummaryStats[] {
  return seriesList.map((s) => {
    const pts = s.points;
    let validCount = 0;
    let excludedCount = 0;
    let passCount = 0;
    let warningCount = 0;
    let rejectCount = 0;
    let violationCount = 0;
    let validPassCount = 0;
    const validNumbers: number[] = [];

    let minDate: string | null = null;
    let maxDate: string | null = null;

    for (const item of pts) {
      const dayIso = vietnamIsoDateFromInstant(item.point.measured_at);
      if (!minDate || dayIso < minDate) minDate = dayIso;
      if (!maxDate || dayIso > maxDate) maxDate = dayIso;

      const st = normalizeRunStatus(item.point.status);
      if (st === "PASS") passCount += 1;
      else if (st === "WARNING") warningCount += 1;
      else if (st === "REJECT") rejectCount += 1;

      violationCount += item.point.violations.length;

      if (item.point.is_excluded) {
        excludedCount += 1;
      } else {
        validCount += 1;
        if (st === "PASS") validPassCount += 1;
        if (item.point.value !== null && Number.isFinite(item.point.value)) {
          validNumbers.push(item.point.value);
        }
      }
    }

    const n = validNumbers.length;
    const observedMean =
      n > 0 ? validNumbers.reduce((acc, v) => acc + v, 0) / n : null;
    let observedSd: number | null = null;
    if (n >= 2 && observedMean !== null) {
      const ss = validNumbers.reduce(
        (acc, v) => acc + (v - observedMean) ** 2,
        0,
      );
      observedSd = Math.sqrt(ss / (n - 1));
    }
    const cvPct =
      observedSd !== null && observedMean !== null && observedMean !== 0
        ? (observedSd / Math.abs(observedMean)) * 100
        : null;

    const latestPointTarget =
      pts.length > 0 ? pts[pts.length - 1]?.target ?? null : null;
    const latestTarget =
      s.targets.length > 0
        ? s.targets[s.targets.length - 1]
        : s.chain.target ?? latestPointTarget;

    const dateRangeLabel =
      minDate && maxDate
        ? minDate === maxDate
          ? formatDateVn(minDate)
          : `${formatDateVn(minDate)} – ${formatDateVn(maxDate)}`
        : "—";

    const stepPassPct =
      validCount > 0 ? Math.round((validPassCount / validCount) * 1000) / 10 : null;

    return {
      chainId: s.chain.id,
      seriesName: s.seriesName,
      levelNo: s.chain.level_no,
      lotNumber: s.chain.lot_number,
      qcLotId: s.chain.qc_lot_id,
      levelStyle: s.levelStyle,
      lotStyle: s.lotStyle,
      isActiveOnDay: s.chain.is_active_on_day ?? true,
      dateRangeLabel,
      totalCount: pts.length,
      validCount,
      excludedCount,
      passCount,
      warningCount,
      rejectCount,
      violatedPointCount: warningCount + rejectCount,
      ruleViolationCount: violationCount,
      lowNWarning: validCount > 0 && validCount < CLSI_C24_MIN_POINTS,
      targetMean: latestTarget?.target_mean ?? null,
      targetSd: latestTarget?.target_sd ?? null,
      observedMean,
      observedSd,
      cvPct,
      teaPercent: latestTarget?.tea_percent ?? null,
      targetCount: s.targets.length,
      stepExpected: latestTarget?.step_target?.expected ?? null,
      stepTolerance: latestTarget?.step_target?.tolerance_steps ?? null,
      stepPassPct,
    };
  });
}

export function detectOverlappingLotDisparity(
  seriesList: ChartSeriesInput[],
): { hasDisparity: boolean; detail: string | null } {
  if (seriesList.length < 2) return { hasDisparity: false, detail: null };
  const levels = new Set(seriesList.map((s) => s.chain.level_no));
  if (levels.size !== 1) return { hasDisparity: false, detail: null };

  interface LotWindow {
    lotNumber: string;
    minDate: string | null;
    maxDate: string | null;
    mean: number | null;
    sd: number | null;
  }

  const windows: LotWindow[] = seriesList.map((s) => {
    let minDate: string | null = null;
    let maxDate: string | null = null;
    for (const item of s.points) {
      const d = vietnamIsoDateFromInstant(item.point.measured_at);
      if (!minDate || d < minDate) minDate = d;
      if (!maxDate || d > maxDate) maxDate = d;
    }
    const t =
      s.targets[s.targets.length - 1] ??
      s.chain.target ??
      s.points[s.points.length - 1]?.target ??
      null;
    return {
      lotNumber: s.chain.lot_number,
      minDate,
      maxDate,
      mean: t?.target_mean ?? null,
      sd: t?.target_sd ?? null,
    };
  });

  for (let i = 0; i < windows.length; i++) {
    for (let j = i + 1; j < windows.length; j++) {
      const a = windows[i];
      const b = windows[j];
      if (
        !a.minDate ||
        !a.maxDate ||
        !b.minDate ||
        !b.maxDate ||
        a.mean === null ||
        b.mean === null ||
        a.sd === null ||
        b.sd === null ||
        a.sd <= 0 ||
        b.sd <= 0
      ) {
        continue;
      }

      const overlaps = a.minDate <= b.maxDate && b.minDate <= a.maxDate;
      if (!overlaps) continue;

      const minSd = Math.min(a.sd, b.sd);
      const maxSd = Math.max(a.sd, b.sd);
      const meanGapSd = Math.abs(a.mean - b.mean) / minSd;
      const sdRatio = maxSd / minSd;

      if (meanGapSd > OVERLAP_MEAN_GAP_SD || sdRatio >= OVERLAP_SD_RATIO) {
        return {
          hasDisparity: true,
          detail: `Các lô ${a.lotNumber} và ${b.lotNumber} chạy trùng khoảng ngày nhưng có dải Mean/SD chênh lệch lớn — nên dùng Z-score (SDI) để so sánh công bằng.`,
        };
      }
    }
  }

  return { hasDisparity: false, detail: null };
}

export function computeStepDelta(
  item: PlottedIqcPoint,
  fallbackStep?: IqcStepTargetDto | null,
): StepDeltaInfo | null {
  const step = item.target?.step_target ?? fallbackStep ?? null;
  if (!step || step.levels.length === 0) return null;
  const expectedIdx = step.levels.indexOf(step.expected);
  if (expectedIdx < 0) return null;

  let actualIdx: number | null = null;
  if (item.point.qual_value != null) {
    const idx = step.levels.indexOf(item.point.qual_value);
    if (idx >= 0) actualIdx = idx;
  }
  if (
    actualIdx === null &&
    typeof item.point.value === "number" &&
    Number.isFinite(item.point.value)
  ) {
    actualIdx = Math.max(
      0,
      Math.min(step.levels.length - 1, Math.round(item.point.value)),
    );
  }
  if (actualIdx === null) return null;

  return {
    actualIdx,
    expectedIdx,
    delta: actualIdx - expectedIdx,
    tolerance: step.tolerance_steps,
    expectedLabel: step.expected,
    levels: step.levels,
  };
}

export function analyzeStepCompatibility(
  seriesList: ChartSeriesInput[],
): StepCompatibilityInfo {
  const scaleSignatures = new Set<string>();
  const expectedSet = new Set<string>();
  const toleranceSet = new Set<number>();
  const orderedLevels: string[] = [];

  const appendLevels = (lvls?: string[]) => {
    if (!lvls || lvls.length === 0) return;
    scaleSignatures.add(lvls.join("\0"));
    for (const l of lvls) {
      if (!orderedLevels.includes(l)) orderedLevels.push(l);
    }
  };

  for (const s of seriesList) {
    if (s.chain.target?.step_target) {
      appendLevels(s.chain.target.step_target.levels);
      expectedSet.add(s.chain.target.step_target.expected);
      toleranceSet.add(s.chain.target.step_target.tolerance_steps);
    }
    for (const t of s.targets) {
      if (t.step_target) {
        appendLevels(t.step_target.levels);
        expectedSet.add(t.step_target.expected);
        toleranceSet.add(t.step_target.tolerance_steps);
      }
    }
    for (const item of s.points) {
      if (item.target?.step_target) {
        appendLevels(item.target.step_target.levels);
        expectedSet.add(item.target.step_target.expected);
        toleranceSet.add(item.target.step_target.tolerance_steps);
      }
    }
  }

  for (const s of seriesList) {
    for (const item of s.points) {
      if (
        item.point.qual_value &&
        !orderedLevels.includes(item.point.qual_value)
      ) {
        orderedLevels.push(item.point.qual_value);
      }
    }
  }

  if (orderedLevels.length === 0) {
    orderedLevels.push("Âm tính", "Dương tính");
  }

  const tolerances = Array.from(toleranceSet);
  const maxTolerance = tolerances.length > 0 ? Math.max(...tolerances) : 0;
  const commonTolerance = tolerances.length === 1 ? tolerances[0] : null;

  return {
    canUseRawScale: scaleSignatures.size <= 1,
    hasDifferentExpected: expectedSet.size > 1,
    hasDifferentTolerances: tolerances.length > 1,
    orderedLevels,
    maxTolerance,
    commonTolerance,
  };
}

export function buildChartTimeline(seriesList: ChartSeriesInput[]): {
  slots: TimelineSlot[];
  dividers: DividerMarker[];
  lotBridges: LotBridgeLink[];
} {
  const allItems: PlottedIqcPoint[] = [];
  for (const s of seriesList) {
    for (const item of s.points) {
      allItems.push(item);
    }
  }

  allItems.sort((a, b) => {
    const tDiff =
      Date.parse(a.point.measured_at) - Date.parse(b.point.measured_at);
    if (tDiff !== 0) return tDiff;
    if (a.levelNo !== b.levelNo) return a.levelNo - b.levelNo;
    return a.point.id.localeCompare(b.point.id);
  });

  // Gom nhóm theo batch_id để tất cả các mức trong cùng lượt chạy nằm cùng 1 trục dọc axisPointer
  const batchGroups = new Map<string, PlottedIqcPoint[]>();
  for (const item of allItems) {
    const list = batchGroups.get(item.point.batch_id) ?? [];
    list.push(item);
    batchGroups.set(item.point.batch_id, list);
  }

  interface RawSlot {
    measuredAt: string;
    timestampMs: number;
    batchIds: string[];
    items: PlottedIqcPoint[];
    chainIds: Set<string>;
  }

  const rawSlots: RawSlot[] = [];
  for (const [batchId, batchItems] of batchGroups.entries()) {
    // Đảm bảo nếu cùng batch_id có 2 điểm trùng chainId thì tách slot an toàn
    const bucketed: PlottedIqcPoint[][] = [];
    for (const item of batchItems) {
      const targetBucket = bucketed.find(
        (b) => !b.some((existing) => existing.chainId === item.chainId),
      );
      if (targetBucket) {
        targetBucket.push(item);
      } else {
        bucketed.push([item]);
      }
    }
    for (const bItems of bucketed) {
      bItems.sort((a, b) => {
        if (a.levelNo !== b.levelNo) return a.levelNo - b.levelNo;
        return a.lotNumber.localeCompare(b.lotNumber, "vi");
      });
      const earliest = bItems[0];
      rawSlots.push({
        measuredAt: earliest.point.measured_at,
        timestampMs: Date.parse(earliest.point.measured_at),
        batchIds: [batchId],
        items: bItems,
        chainIds: new Set(bItems.map((i) => i.chainId)),
      });
    }
  }

  rawSlots.sort((a, b) => {
    if (a.timestampMs !== b.timestampMs) return a.timestampMs - b.timestampMs;
    return a.batchIds[0].localeCompare(b.batchIds[0]);
  });

  // Gộp thêm các lượt khác batch_id nhưng trùng chính xác thời điểm measured_at và khác chuỗi
  const mergedSlots: RawSlot[] = [];
  for (const slot of rawSlots) {
    const prev = mergedSlots[mergedSlots.length - 1];
    const hasCollision =
      prev &&
      slot.items.some((it) => prev.chainIds.has(it.chainId));
    if (prev && prev.timestampMs === slot.timestampMs && !hasCollision) {
      prev.batchIds.push(...slot.batchIds);
      prev.items.push(...slot.items);
      prev.items.sort((a, b) => {
        if (a.levelNo !== b.levelNo) return a.levelNo - b.levelNo;
        return a.lotNumber.localeCompare(b.lotNumber, "vi");
      });
      for (const cid of slot.chainIds) prev.chainIds.add(cid);
    } else {
      mergedSlots.push(slot);
    }
  }

  const slots: TimelineSlot[] = mergedSlots.map((s, idx) => ({
    slotIdx: idx,
    measuredAt: s.measuredAt,
    timestampMs: s.timestampMs,
    batchIds: s.batchIds,
    items: s.items,
  }));

  // Phát hiện mốc đổi lô (chỉ gắn mốc lần đầu xuất hiện lô mới để tránh nhiễu khi chạy song song EP26-A)
  // & mốc đổi mục tiêu + cầu nối khi reset_on_lot_change = false
  const lastByLevel = new Map<
    LevelNumber,
    { slotIdx: number; item: PlottedIqcPoint }
  >();
  const seenLotsByLevel = new Map<LevelNumber, Set<string>>();
  const lastTargetByChain = new Map<string, string>();
  const lotEventsBySlot = new Map<
    number,
    Array<{ levelNo: LevelNumber; lotNumber: string; reset: boolean }>
  >();
  const targetEventsBySlot = new Map<
    number,
    Array<{ levelNo: LevelNumber; effectiveFrom: string }>
  >();
  const lotBridges: LotBridgeLink[] = [];

  for (const slot of slots) {
    for (const item of slot.items) {
      const seenLots = seenLotsByLevel.get(item.levelNo) ?? new Set<string>();
      const isNewLotAfterPrior =
        seenLots.size > 0 && !seenLots.has(item.qcLotId);
      const prevLevel = lastByLevel.get(item.levelNo);

      if (isNewLotAfterPrior && slot.slotIdx > 0 && prevLevel) {
        const list = lotEventsBySlot.get(slot.slotIdx) ?? [];
        list.push({
          levelNo: item.levelNo,
          lotNumber: item.lotNumber,
          reset: item.resetOnLotChange,
        });
        lotEventsBySlot.set(slot.slotIdx, list);

        if (
          prevLevel.slotIdx < slot.slotIdx &&
          !item.resetOnLotChange &&
          !prevLevel.item.point.is_excluded &&
          !item.point.is_excluded
        ) {
          lotBridges.push({
            levelNo: item.levelNo,
            fromSeriesName: prevLevel.item.seriesName,
            toSeriesName: item.seriesName,
            fromSlot: prevLevel.slotIdx,
            fromItem: prevLevel.item,
            toSlot: slot.slotIdx,
            toItem: item,
          });
        }
      }
      seenLots.add(item.qcLotId);
      seenLotsByLevel.set(item.levelNo, seenLots);
      lastByLevel.set(item.levelNo, { slotIdx: slot.slotIdx, item });

      const prevLimitId = lastTargetByChain.get(item.chainId);
      if (prevLimitId && prevLimitId !== item.point.control_limit_id) {
        const list = targetEventsBySlot.get(slot.slotIdx) ?? [];
        list.push({
          levelNo: item.levelNo,
          effectiveFrom: item.target?.effective_from ?? "",
        });
        targetEventsBySlot.set(slot.slotIdx, list);
      }
      lastTargetByChain.set(item.chainId, item.point.control_limit_id);
    }
  }

  const allEventSlots = Array.from(
    new Set([...lotEventsBySlot.keys(), ...targetEventsBySlot.keys()]),
  ).sort((a, b) => a - b);

  const dividers: DividerMarker[] = [];
  for (const slotIdx of allEventSlots) {
    const lotEvs = lotEventsBySlot.get(slotIdx);
    if (lotEvs && lotEvs.length > 0) {
      const uniqueLots = Array.from(new Set(lotEvs.map((e) => e.lotNumber)));
      const uniqueLevels = Array.from(new Set(lotEvs.map((e) => e.levelNo))).sort(
        (a, b) => a - b,
      );
      const anyContinuous = lotEvs.some((e) => !e.reset);
      const label =
        uniqueLots.length === 1
          ? `${anyContinuous ? "Đổi lô (nối)" : "Đổi lô"}: ${uniqueLots[0]}`
          : `Đổi lô (${uniqueLevels.map((l) => `L${l}`).join(", ")})`;
      const compactLabel =
        uniqueLots.length === 1
          ? `Lô ${uniqueLots[0]}`
          : `Đổi lô (${uniqueLevels.length})`;
      dividers.push({
        slotIdx,
        kind: "lot",
        label,
        compactLabel,
      });
      continue;
    }

    const targetEvs = targetEventsBySlot.get(slotIdx);
    if (targetEvs && targetEvs.length > 0) {
      const firstDate = targetEvs.find((e) => e.effectiveFrom)?.effectiveFrom;
      const label = firstDate
        ? `Mốc mới ${formatDateVn(firstDate)}`
        : "Đổi mốc mục tiêu";
      dividers.push({
        slotIdx,
        kind: "target",
        label,
        compactLabel: firstDate ? formatDateVn(firstDate).slice(0, 5) : "Mốc mới",
      });
    }
  }

  return { slots, dividers, lotBridges };
}
