import type { BuiltChartSpec } from "./chartTypes";
import { buildDetectionCompareCharts } from "./coreDetectionCompareCharts";
import { buildLinearityRefCharts } from "./coreLinearityRefCharts";
import { buildPrecisionMuCharts } from "./corePrecisionCharts";
import { buildExtendedGroupBChart } from "./extendedGroupBCharts";
import { buildExtendedGroupCChart } from "./extendedGroupCCharts";

export type { BuiltChartSpec, ChartTableRow, ValidationChartOption } from "./chartTypes";

export function buildProtocolCharts(
  protocolCode: string,
  inputPayload: Record<string, unknown>,
  metrics: Record<string, unknown>,
): BuiltChartSpec[] {
  const code = protocolCode.toUpperCase();
  const extendedB = buildExtendedGroupBChart(code, inputPayload, metrics);
  const extendedC = buildExtendedGroupCChart(code, inputPayload, metrics);
  return (
    buildPrecisionMuCharts(code, inputPayload, metrics) ??
    (extendedB ? [extendedB] : null) ??
    (extendedC ? [extendedC] : null) ??
    buildLinearityRefCharts(code, inputPayload, metrics) ??
    buildDetectionCompareCharts(code, inputPayload, metrics) ??
    []
  );
}
