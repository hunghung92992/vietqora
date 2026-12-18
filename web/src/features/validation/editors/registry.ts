import type * as React from "react";

import type { MuPullResponse } from "../types";
import { isRecord, parseTsvMatrix, parseTsvNumbers, parseTsvPairs } from "../utils";
import { Ep06Editor } from "./Ep06Editor";
import { Ep09Editor } from "./Ep09Editor";
import { Ep12Editor } from "./Ep12Editor";
import { Ep15Editor, type EditorProps } from "./Ep15Editor";
import { Ep17Editor } from "./Ep17Editor";
import { Ep26Editor } from "./Ep26Editor";
import { Ep28Editor } from "./Ep28Editor";
import { MuEditor, type MuEditorProps } from "./MuEditor";
import { CarryoverEditor, Ep05Editor, Ep10Editor } from "./GroupBQualityEditors";
import { Ep07Editor, Ep21Editor, Ep24Editor } from "./GroupBMethodEditors";
import { Ep34Editor, Ep35Editor } from "./GroupBDilutionSampleEditors";
import { ReagentEp12Editor, ReagentEp25Editor, ReagentEp26Editor } from "./GroupCReagentEditors";
import { Iso11133Editor, M100Editor, Mm03Editor } from "./GroupCMicroPcrEditors";

export interface PluginEditorExtraProps {
  muPullData?: MuPullResponse | null;
  muPullBusy?: boolean;
  onPullMu?: (opts: {
    from_date?: string;
    to_date?: string;
    unit_mode: "ABSOLUTE" | "PERCENT";
  }) => void;
}

export interface ProtocolEditorPlugin {
  Component: React.ComponentType<EditorProps & PluginEditorExtraProps>;
  applyExcelPaste?: (
    current: Record<string, unknown>,
    rawText: string,
  ) => { next?: Record<string, unknown>; error?: string };
}

/**
 * UI Plugin Registry mở cho Khối 9:
 * Gói 3.4B chỉ cần đăng ký thêm 14 chuẩn Nhóm B & C vào map này mà không sửa khung 9 khối.
 */
export const PROTOCOL_EDITOR_REGISTRY: Record<string, ProtocolEditorPlugin> = {
  EP15_A3: {
    Component: Ep15Editor,
    applyExcelPaste: (current, rawText) => {
      const matrix = parseTsvMatrix(rawText);
      if (matrix.length < 2 || matrix.some((row) => row.length < 2)) {
        return { error: "Cần tối thiểu 2 ngày, mỗi ngày tối thiểu 2 lần lặp số học." };
      }
      const levels = Array.isArray(current.levels) ? [...current.levels] : [];
      levels[0] = isRecord(levels[0])
        ? { ...levels[0], days: matrix }
        : {
            level_name: "QC Mức 1",
            days: matrix,
            claim: { unit: "SD", repeatability: 0.1, within_lab: 0.12 },
            allowable_bias_unit: "ABSOLUTE",
          };
      return {
        next: {
          alpha: typeof current.alpha === "number" ? current.alpha : 0.05,
          grubbs_alpha: typeof current.grubbs_alpha === "number" ? current.grubbs_alpha : 0.01,
          n_sample: levels.length,
          levels,
        },
      };
    },
  },
  ISO_20914_MU: {
    Component: MuEditor as React.ComponentType<MuEditorProps>,
  },
  EP06_ED2: {
    Component: Ep06Editor,
    applyExcelPaste: (current, rawText) => {
      const levels = parseTsvMatrix(rawText)
        .filter((row) => row.length >= 3)
        .map((row) => ({ x: row[0], replicates: row.slice(1) }));
      if (levels.length < 5) {
        return { error: "Cần ít nhất 5 dòng, mỗi dòng gồm cột X và tối thiểu 2 lần lặp Y." };
      }
      return {
        next: {
          adl: isRecord(current.adl) ? current.adl : { adl_pct: 5 },
          confidence_level:
            typeof current.confidence_level === "number" ? current.confidence_level : 0.9,
          levels,
        },
      };
    },
  },
  EP28_A3C: {
    Component: Ep28Editor,
    applyExcelPaste: (current, rawText) => {
      const values = parseTsvNumbers(rawText);
      if (values.length === 0) {
        return { error: "Không tìm thấy giá trị số hợp lệ trong nội dung đã dán." };
      }
      const mode = current.mode === "ESTABLISH_120" ? "ESTABLISH_120" : "VERIFY_20";
      return { next: { ...current, mode, values } };
    },
  },
  EP17_A2: {
    Component: Ep17Editor,
    applyExcelPaste: (current, rawText) => {
      const rows = parseTsvMatrix(rawText);
      if (rows.length === 0) return { error: "Không tìm thấy dòng số liệu hợp lệ." };
      const det = isRecord(current.detection) ? current.detection : { mode: "VERIFY" };
      const lowValues = rows[1] ?? [];
      return {
        next: {
          ...current,
          detection: {
            ...det,
            blank_values: rows[0],
            low_samples:
              lowValues.length > 0
                ? [{ sample_id: "LOW-1", values: lowValues }]
                : det.low_samples ?? [{ sample_id: "LOW-1", values: [] }],
          },
        },
      };
    },
  },
  EP12_ED3: { Component: Ep12Editor },
  EP09C: {
    Component: Ep09Editor,
    applyExcelPaste: (current, rawText) => {
      const pairs = parseTsvPairs(rawText);
      if (pairs.length < 3) return { error: "Cần tối thiểu 3 dòng gồm 2 cột số (X và Y)." };
      return {
        next: {
          ...current,
          method: current.method ?? "PASSING_BABLOK",
          lambda_ratio: typeof current.lambda_ratio === "number" ? current.lambda_ratio : 1,
          x: pairs.map(([x]) => x),
          y: pairs.map(([, y]) => y),
        },
      };
    },
  },
  EP26_ED2: {
    Component: Ep26Editor,
    applyExcelPaste: (current, rawText) => {
      const pairs = parseTsvPairs(rawText);
      if (pairs.length < 3) return { error: "Cần tối thiểu 3 dòng gồm 2 cột số (Lô cũ X và Lô mới Y)." };
      return {
        next: {
          ...current,
          mode: current.mode ?? "ABSOLUTE",
          cd: typeof current.cd === "number" ? current.cd : 4,
          rl: typeof current.rl === "number" ? current.rl : 2.6,
          x_current: pairs.map(([x]) => x),
          y_candidate: pairs.map(([, y]) => y),
        },
      };
    },
  },
  EP05_A3: { Component: Ep05Editor },
  EP07_EP37: { Component: Ep07Editor },
  EP10_A3: { Component: Ep10Editor },
  CARRYOVER: { Component: CarryoverEditor },
  EP21_ED2: { Component: Ep21Editor },
  EP24_A2: { Component: Ep24Editor },
  EP34_DILUTION: { Component: Ep34Editor },
  EP35_EP25_SAMPLE: { Component: Ep35Editor },
  REAGENT_EP26_LOT: { Component: ReagentEp26Editor },
  REAGENT_EP12_RAPID: { Component: ReagentEp12Editor },
  REAGENT_EP25_STABILITY: { Component: ReagentEp25Editor },
  REAGENT_ISO11133_MEDIA: { Component: Iso11133Editor },
  REAGENT_M100_AST: { Component: M100Editor },
  REAGENT_MM03_PCR: { Component: Mm03Editor },
};
