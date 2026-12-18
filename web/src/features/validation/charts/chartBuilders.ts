import type { BuiltChartSpec } from "./chartTypes";
import { buildDetectionCompareCharts } from "./coreDetectionCompareCharts";
import { buildLinearityRefCharts } from "./coreLinearityRefCharts";
import { buildPrecisionMuCharts } from "./corePrecisionCharts";

export type { BuiltChartSpec, ChartTableRow, ValidationChartOption } from "./chartTypes";

export function buildProtocolCharts(
  protocolCode: string,
  inputPayload: Record<string, unknown>,
  metrics: Record<string, unknown>,
): BuiltChartSpec[] {
  const code = protocolCode.toUpperCase();
  return (
    buildPrecisionMuCharts(code, inputPayload, metrics) ??
    buildLinearityRefCharts(code, inputPayload, metrics) ??
    buildDetectionCompareCharts(code, inputPayload, metrics) ??
    []
  );
}
