import type { VerdictCode } from "../types";
import { fmtNum, fmtPct, isRecord, verdictBadgeMeta } from "../utils";

export interface SummaryRow {
  label: string;
  metricA: string;
  metricB: string;
  metricC: string;
  status: string;
}

export interface SummaryTableSpec {
  headers: [string, string, string, string, string];
  rows: SummaryRow[];
}

export function buildSummaryTable(
  protocolCode: string,
  metrics: Record<string, unknown>,
): SummaryTableSpec {
  const code = protocolCode.toUpperCase();

  if (code === "EP15_A3") {
    const levels = Array.isArray(metrics.levels) ? metrics.levels : [];
    return {
      headers: ["Mức QC / Mẫu", "S_r (CV_r%)", "S_WL / UVL_WL", "Bias / Độ đúng", "Kết luận"],
      rows: levels.filter(isRecord).map((lvl) => {
        const anova = isRecord(lvl.anova) ? lvl.anova : {};
        const uvl = isRecord(lvl.uvl) ? lvl.uvl : {};
        const trueness = isRecord(lvl.trueness) ? lvl.trueness : null;
        return {
          label: String(lvl.level_name ?? "Mức"),
          metricA: `${fmtNum(anova.s_r, 4)} (${fmtPct(anova.cv_r_pct)})`,
          metricB: `${fmtNum(anova.s_wl, 4)} / ${fmtNum(uvl.uvl_wl_sd, 4)}`,
          metricC: trueness
            ? `${fmtNum(trueness.bias_abs, 4)} (${fmtPct(trueness.bias_pct)})`
            : "Chưa đánh giá",
          status: verdictBadgeMeta(lvl.verdict as VerdictCode).label,
        };
      }),
    };
  }

  const unitLabel = (mode: unknown) => (mode === "PERCENT" ? "Tương đối (%)" : "Tuyệt đối");
  const ep17ModeLabel = (m: unknown) =>
    m === "ESTABLISH_PARAMETRIC"
      ? "Thiết lập tham số"
      : m === "ESTABLISH_NON_PARAMETRIC"
        ? "Thiết lập phi tham số"
        : "Xác nhận";
  const loqModelLabel = (m: unknown) =>
    m === "RMS" ? "RMS" : m === "CV_ONLY" ? "CV%" : "Westgard 2SD";
  const regMethodLabel = (m: unknown) =>
    m === "DEMING" ? "Deming" : m === "WEIGHTED_DEMING" ? "Weighted Deming" : "Passing-Bablok";

  if (code === "ISO_20914_MU") {
    return {
      headers: ["Thành phần MU", "Độ KĐBĐ chuẩn", "Tỷ trọng phương sai", "Độ KĐBĐ mở rộng U", "Đạt mục tiêu"],
      rows: [
        {
          label: "Tái lặp dài hạn (u_Rw)",
          metricA: fmtNum(metrics.u_rw, 4),
          metricB: fmtPct(metrics.share_rw_pct),
          metricC: `u_c = ${fmtNum(metrics.u_c, 4)}`,
          status: "Thành phần chính",
        },
        {
          label: "Chất chuẩn (u_cal)",
          metricA: fmtNum(metrics.u_cal, 4),
          metricB: fmtPct(metrics.share_cal_pct),
          metricC: `U = ${fmtNum(metrics.expanded_u, 4)}`,
          status: metrics.expanded_u_pct != null ? `U% = ${fmtPct(metrics.expanded_u_pct)}` : "—",
        },
        {
          label: "Độ chệch (u_bias)",
          metricA: fmtNum(metrics.u_bias, 4),
          metricB: fmtPct(metrics.share_bias_pct),
          metricC: unitLabel(metrics.unit_mode),
          status:
            metrics.meets_target === true
              ? "Đạt u_max"
              : metrics.meets_target === false
                ? "Vượt u_max"
                : "Chưa đặt u_max",
        },
      ],
    };
  }

  if (code === "EP06_ED2") {
    const levels = Array.isArray(metrics.level_results) ? metrics.level_results : [];
    return {
      headers: ["Mức nồng độ X", "TB quan sát Y", "Dự đoán WLS", "Sai lệch DL (%DL)", "Đạt ADL"],
      rows: levels.filter(isRecord).map((lvl) => ({
        label: fmtNum(lvl.x, 3),
        metricA: fmtNum(lvl.mean_y, 3),
        metricB: fmtNum(lvl.pred_y, 3),
        metricC: `${fmtNum(lvl.dl_abs, 3)} (${fmtPct(lvl.dl_pct)})`,
        status: lvl.pass === true ? "Đạt" : "Không đạt",
      })),
    };
  }

  if (code === "EP28_A3C") {
    if ("outside_count" in metrics) {
      const decisionMap: Record<string, string> = {
        ACCEPT_TRANSFERENCE: "Chấp nhận chuyển giao",
        COLLECT_SECOND_20: "Thu thập tiếp vòng 2 (20 mẫu)",
        REJECT_TRANSFERENCE: "Loại bỏ khoảng tham chiếu",
      };
      const rawDecision = String(metrics.decision ?? "");
      return {
        headers: ["Chỉ số chuyển giao", "Số mẫu n", "Ngoài khoảng [L, U]", "Tỷ lệ ngoài khoảng", "Quyết định"],
        rows: [
          {
            label: "Xác nhận n = 20",
            metricA: String(metrics.n ?? "—"),
            metricB: String(metrics.outside_count ?? "—"),
            metricC: fmtPct(metrics.outside_pct),
            status: decisionMap[rawDecision] ?? (rawDecision || "—"),
          },
        ],
      };
    }
    const lowerCi = Array.isArray(metrics.lower_ci_90) ? metrics.lower_ci_90 : [];
    const upperCi = Array.isArray(metrics.upper_ci_90) ? metrics.upper_ci_90 : [];
    return {
      headers: ["Giới hạn tham chiếu", "Giá trị ước lượng", "Khoảng tin cậy 90% CI", "Tỷ lệ CI/RI", "Kết luận"],
      rows: [
        {
          label: "Cận dưới (2.5%)",
          metricA: fmtNum(metrics.lower_limit, 3),
          metricB: `[${fmtNum(lowerCi[0], 3)}, ${fmtNum(lowerCi[1], 3)}]`,
          metricC: fmtNum(metrics.ci_to_ri_ratio_low, 3),
          status: `n = ${String(metrics.n ?? "—")}`,
        },
        {
          label: "Cận trên (97.5%)",
          metricA: fmtNum(metrics.upper_limit, 3),
          metricB: `[${fmtNum(upperCi[0], 3)}, ${fmtNum(upperCi[1], 3)}]`,
          metricC: fmtNum(metrics.ci_to_ri_ratio_high, 3),
          status: verdictBadgeMeta(metrics.verdict as VerdictCode).label,
        },
      ],
    };
  }

  if (code === "EP17_A2") {
    const det = isRecord(metrics.detection) ? metrics.detection : {};
    const loq = isRecord(metrics.loq) ? metrics.loq : null;
    const rows: SummaryRow[] = [
      {
        label: `Phát hiện (${ep17ModeLabel(det.mode)})`,
        metricA: `LoB = ${fmtNum(det.lob, 4)}`,
        metricB: `LoD = ${fmtNum(det.lod, 4)}`,
        metricC:
          det.blank_pass_rate != null
            ? `Trắng ${fmtPct(det.blank_pass_rate)} / Thấp ${fmtPct(det.low_pass_rate)}`
            : `SD_L = ${fmtNum(det.sd_l, 4)}`,
        status: verdictBadgeMeta(det.verdict as VerdictCode).label,
      },
    ];
    if (loq) {
      rows.push({
        label: `Định lượng LoQ (${loqModelLabel(loq.model)})`,
        metricA: `LoQ = ${fmtNum(loq.verified_loq, 4)}`,
        metricB: `Mục tiêu <= ${fmtPct(loq.goal_pct)}`,
        metricC: `${Array.isArray(loq.level_evaluations) ? loq.level_evaluations.length : 0} mức`,
        status: verdictBadgeMeta(loq.verdict as VerdictCode).label,
      });
    }
    return {
      headers: ["Hạng mục", "Giới hạn chính", "Thông số phụ", "Tỷ lệ / Chi tiết", "Kết luận"],
      rows,
    };
  }

  if (code === "EP12_ED3") {
    const posCi = Array.isArray(metrics.pos_ci_pct) ? metrics.pos_ci_pct : [];
    const negCi = Array.isArray(metrics.neg_ci_pct) ? metrics.neg_ci_pct : [];
    const ovCi = Array.isArray(metrics.overall_ci_pct) ? metrics.overall_ci_pct : [];
    return {
      headers: ["Chỉ số định tính", "Ước lượng (%)", "Wilson 95% CI", "Chỉ số bổ sung", "Mẫu đánh giá"],
      rows: [
        {
          label: String(metrics.pos_label ?? "PPA"),
          metricA: fmtPct(metrics.pos_pct),
          metricB: `[${fmtPct(posCi[0])}, ${fmtPct(posCi[1])}]`,
          metricC:
            metrics.lr_pos != null
              ? `LR+ = ${fmtNum(metrics.lr_pos, 2)}${metrics.ppv_pct != null ? ` · PPV ${fmtPct(metrics.ppv_pct)}` : ""}`
              : "—",
          status: `n = ${String(metrics.n_evaluated ?? "—")}`,
        },
        {
          label: String(metrics.neg_label ?? "NPA"),
          metricA: fmtPct(metrics.neg_pct),
          metricB: `[${fmtPct(negCi[0])}, ${fmtPct(negCi[1])}]`,
          metricC:
            metrics.lr_neg != null
              ? `LR- = ${fmtNum(metrics.lr_neg, 2)}${metrics.npv_pct != null ? ` · NPV ${fmtPct(metrics.npv_pct)}` : ""}`
              : "—",
          status: `Vùng xám: ${String(metrics.equivocal_count ?? 0)}`,
        },
        {
          label: String(metrics.overall_label ?? "OPA"),
          metricA: fmtPct(metrics.overall_pct),
          metricB: `[${fmtPct(ovCi[0])}, ${fmtPct(ovCi[1])}]`,
          metricC: `Kappa = ${fmtNum(metrics.kappa, 3)}`,
          status: verdictBadgeMeta(metrics.verdict as VerdictCode).label,
        },
      ],
    };
  }

  if (code === "EP09C") {
    const reg = isRecord(metrics.regression) ? metrics.regression : {};
    const ba = isRecord(metrics.bland_altman) ? metrics.bland_altman : {};
    const slopeCi = Array.isArray(reg.slope_ci95) ? reg.slope_ci95 : [];
    const intCi = Array.isArray(reg.intercept_ci95) ? reg.intercept_ci95 : [];
    return {
      headers: ["Phân tích EP09c", "Hệ số / TB chênh", "Khoảng tin cậy 95% / LoA", "Tương quan / SD", "Kết luận"],
      rows: [
        {
          label: `Hồi quy (${regMethodLabel(reg.method)})`,
          metricA: `y = ${fmtNum(reg.slope, 4)}x + ${fmtNum(reg.intercept, 4)}`,
          metricB: `Slope [${fmtNum(slopeCi[0], 3)}, ${fmtNum(slopeCi[1], 3)}]`,
          metricC: `r = ${fmtNum(reg.pearson_r, 4)}`,
          status: verdictBadgeMeta(reg.verdict as VerdictCode).label,
        },
        {
          label: "Bland-Altman",
          metricA: `Bias = ${fmtNum(ba.mean_diff, 4)}`,
          metricB: `LoA [${fmtNum(ba.loa_lower, 3)}, ${fmtNum(ba.loa_upper, 3)}]`,
          metricC: `SD_d = ${fmtNum(ba.sd_diff, 4)}`,
          status: `Int [${fmtNum(intCi[0], 3)}, ${fmtNum(intCi[1], 3)}]`,
        },
      ],
    };
  }

  if (code === "EP26_ED2") {
    return {
      headers: ["Thông số đổi lô", "Giá trị đo", "Ngưỡng RL / CD", "Độ trôi tích lũy", "Kết luận"],
      rows: [
        {
          label: `So sánh lô (${unitLabel(metrics.mode)})`,
          metricA: `TB = ${fmtNum(metrics.mean_diff, 4)} (SD ${fmtNum(metrics.sd_diff, 4)})`,
          metricB: `RL = ${fmtNum(metrics.rl, 3)} / CD = ${fmtNum(metrics.cd, 3)}`,
          metricC: `${fmtNum(metrics.cumulative_drift, 4)} (${fmtPct(metrics.within_cd_rate_pct)} trong CD)`,
          status: metrics.lot_accepted === true ? "Chấp nhận lô" : "Loại lô",
        },
      ],
    };
  }

  return { headers: ["Thông số", "Giá trị", "Chi tiết", "Ghi chú", "Kết luận"], rows: [] };
}
