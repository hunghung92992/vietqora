import * as React from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Database,
  Play,
  RefreshCw,
  ShieldAlert,
} from "lucide-react";

import {
  LeveyJenningsChart,
  type LeveyJenningsPoint,
} from "@/components/charts/LeveyJenningsChart";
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
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient, type IqcChainDto } from "@/lib/api";

interface SampleQcDataset {
  id: string;
  analyteName: string;
  levelLabel: string;
  instrumentName: string;
  methodName: string;
  unit: string;
  mean: number;
  sd: number;
  points: LeveyJenningsPoint[];
}

const SAMPLE_DATASETS: SampleQcDataset[] = [
  {
    id: "glucose-l1",
    analyteName: "Glucose",
    levelLabel: "Mức 1 (Bình thường)",
    instrumentName: "Cobas c503 #01",
    methodName: "Hexokinase (UV)",
    unit: "mmol/L",
    mean: 5.5,
    sd: 0.11,
    points: [
      { id: "p01", runLabel: "N01", runDate: "2026-11-10", value: 5.48, sdi: -0.18, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p02", runLabel: "N02", runDate: "2026-11-11", value: 5.54, sdi: 0.36, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p03", runLabel: "N03", runDate: "2026-11-12", value: 5.42, sdi: -0.73, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p04", runLabel: "N04", runDate: "2026-11-13", value: 5.61, sdi: 1.0, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p05", runLabel: "N05", runDate: "2026-11-14", value: 5.39, sdi: -1.0, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p06", runLabel: "N06", runDate: "2026-11-15", value: 5.52, sdi: 0.18, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p07", runLabel: "N07", runDate: "2026-11-16", value: 5.75, sdi: 2.27, status: "WARNING", rules: ["1_2s"], lotCode: "QC-GLU-26A" },
      { id: "p08", runLabel: "N08", runDate: "2026-11-17", value: 5.47, sdi: -0.27, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p09", runLabel: "N09", runDate: "2026-11-18", value: 5.58, sdi: 0.73, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p10", runLabel: "N10", runDate: "2026-11-19", value: 5.74, sdi: 2.18, status: "WARNING", rules: ["1_2s"], lotCode: "QC-GLU-26A" },
      { id: "p11", runLabel: "N11", runDate: "2026-11-20", value: 5.77, sdi: 2.45, status: "REJECTION", rules: ["2_2s"], lotCode: "QC-GLU-26A" },
      { id: "p12", runLabel: "N12", runDate: "2026-11-21", value: 5.49, sdi: -0.09, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p13", runLabel: "N13", runDate: "2026-11-22", value: 5.44, sdi: -0.55, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p14", runLabel: "N14", runDate: "2026-11-23", value: 5.53, sdi: 0.27, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p15", runLabel: "N15", runDate: "2026-11-24", value: 5.87, sdi: 3.36, status: "REJECTION", rules: ["1_3s"], lotCode: "QC-GLU-26A" },
      { id: "p16", runLabel: "N16", runDate: "2026-11-25", value: 5.51, sdi: 0.09, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p17", runLabel: "N17", runDate: "2026-11-26", value: 5.46, sdi: -0.36, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p18", runLabel: "N18", runDate: "2026-11-27", value: 5.21, sdi: -2.64, status: "WARNING", rules: ["1_2s"], lotCode: "QC-GLU-26A" },
      { id: "p19", runLabel: "N19", runDate: "2026-11-28", value: 5.55, sdi: 0.45, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
      { id: "p20", runLabel: "N20", runDate: "2026-11-29", value: 5.49, sdi: -0.09, status: "PASS", rules: [], lotCode: "QC-GLU-26A" },
    ],
  },
  {
    id: "creatinine-l2",
    analyteName: "Creatinine",
    levelLabel: "Mức 2 (Bệnh lý)",
    instrumentName: "Cobas c503 #01",
    methodName: "Enzymatic",
    unit: "µmol/L",
    mean: 350.0,
    sd: 10.5,
    points: [
      { id: "c01", runLabel: "N01", runDate: "2026-11-15", value: 348.2, sdi: -0.17, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
      { id: "c02", runLabel: "N02", runDate: "2026-11-16", value: 353.5, sdi: 0.33, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
      { id: "c03", runLabel: "N03", runDate: "2026-11-17", value: 362.1, sdi: 1.15, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
      { id: "c04", runLabel: "N04", runDate: "2026-11-18", value: 364.8, sdi: 1.41, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
      { id: "c05", runLabel: "N05", runDate: "2026-11-19", value: 363.2, sdi: 1.26, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
      { id: "c06", runLabel: "N06", runDate: "2026-11-20", value: 366.9, sdi: 1.61, status: "REJECTION", rules: ["4_1s"], lotCode: "QC-CRE-26B" },
      { id: "c07", runLabel: "N07", runDate: "2026-11-21", value: 351.0, sdi: 0.1, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
      { id: "c08", runLabel: "N08", runDate: "2026-11-22", value: 325.4, sdi: -2.34, status: "WARNING", rules: ["1_2s"], lotCode: "QC-CRE-26B" },
      { id: "c09", runLabel: "N09", runDate: "2026-11-23", value: 373.8, sdi: 2.27, status: "REJECTION", rules: ["R_4s"], lotCode: "QC-CRE-26B" },
      { id: "c10", runLabel: "N10", runDate: "2026-11-24", value: 347.6, sdi: -0.23, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
      { id: "c11", runLabel: "N11", runDate: "2026-11-25", value: 352.4, sdi: 0.23, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
      { id: "c12", runLabel: "N12", runDate: "2026-11-26", value: 349.1, sdi: -0.09, status: "PASS", rules: [], lotCode: "QC-CRE-26B" },
    ],
  },
];

export function IqcPage() {
  const { session } = useAuth();
  const [selectedSampleId, setSelectedSampleId] = React.useState(SAMPLE_DATASETS[0].id);
  const [selectedChain, setSelectedChain] = React.useState<IqcChainDto | null>(null);

  const chainsQuery = useQuery({
    queryKey: ["iqc-chains", session?.access_token ?? "anon"],
    queryFn: () => apiClient.listIqcChains(),
    retry: 0,
  });

  const evaluateMutation = useMutation({
    mutationFn: (chainId: string) =>
      apiClient.evaluateIqcChain(chainId, {
        run_date: new Date().toISOString().slice(0, 10),
        run_index: 1,
      }),
  });

  const activeDataset =
    SAMPLE_DATASETS.find((d) => d.id === selectedSampleId) ?? SAMPLE_DATASETS[0];

  const cvPercent = ((activeDataset.sd / activeDataset.mean) * 100).toFixed(2);
  const passCount = activeDataset.points.filter((p) => p.status === "PASS").length;
  const warningCount = activeDataset.points.filter((p) => p.status === "WARNING").length;
  const rejectionCount = activeDataset.points.filter((p) => p.status === "REJECTION").length;
  const passRate = ((passCount / activeDataset.points.length) * 100).toFixed(1);

  const apiError = chainsQuery.error instanceof ApiError ? chainsQuery.error : null;

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-2xl font-bold tracking-tight text-foreground">
              Nội kiểm IQC Nâng cao
            </h1>
            <Badge variant="outline" className="font-mono text-xs">
              MOD-003
            </Badge>
          </div>
          <p className="mt-1 text-sm text-muted-foreground">
            Biểu đồ Levey-Jennings chuẩn CLSI C24, đánh giá đa quy tắc Westgard
            (12 quy tắc + 7T / Across-Level) kết nối API Rust.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {SAMPLE_DATASETS.map((ds) => (
            <Button
              key={ds.id}
              type="button"
              size="sm"
              variant={ds.id === activeDataset.id ? "default" : "outline"}
              onClick={() => setSelectedSampleId(ds.id)}
            >
              {ds.analyteName} ({ds.levelLabel.split(" ")[1]})
            </Button>
          ))}
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={() => chainsQuery.refetch()}
            disabled={chainsQuery.isFetching}
          >
            <RefreshCw
              className={`size-3.5 ${chainsQuery.isFetching ? "animate-spin" : ""}`}
              aria-hidden="true"
            />
            <span>Đồng bộ API</span>
          </Button>
        </div>
      </div>

      {/* KPI Metrics Row */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Giá trị trung bình (Mean) / SD</CardDescription>
            <CardTitle className="text-xl font-bold tabular-nums">
              {activeDataset.mean.toFixed(2)} ± {activeDataset.sd.toFixed(2)}{" "}
              <span className="text-sm font-normal text-muted-foreground">
                {activeDataset.unit}
              </span>
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground tabular-nums">
            CV mục tiêu: <strong className="text-foreground">{cvPercent}%</strong> •{" "}
            {activeDataset.methodName}
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Tỷ lệ đạt (PASS)</CardDescription>
            <CardTitle className="flex items-center gap-2 text-xl font-bold text-emerald-700 tabular-nums">
              <CheckCircle2 className="size-5" aria-hidden="true" />
              {passRate}%
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground tabular-nums">
            {passCount}/{activeDataset.points.length} điểm đo trong ngưỡng kiểm soát
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Cảnh báo Westgard (WARNING)</CardDescription>
            <CardTitle className="flex items-center gap-2 text-xl font-bold text-amber-700 tabular-nums">
              <AlertTriangle className="size-5" aria-hidden="true" />
              {warningCount}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Quy tắc cảnh báo sớm (1_2s) cần theo dõi
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Vi phạm loại bỏ (REJECTION)</CardDescription>
            <CardTitle className="flex items-center gap-2 text-xl font-bold text-destructive tabular-nums">
              <ShieldAlert className="size-5" aria-hidden="true" />
              {rejectionCount}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Yêu cầu chặn trả kết quả & ghi nhận CAPA
          </CardContent>
        </Card>
      </div>

      {/* Main Levey-Jennings Chart */}
      <Card>
        <CardHeader className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between border-b pb-4">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <Activity className="size-4 text-primary" aria-hidden="true" />
              <span>
                Biểu đồ Levey-Jennings — {activeDataset.analyteName} ({activeDataset.levelLabel})
              </span>
            </CardTitle>
            <CardDescription className="mt-1">
              Thiết bị: <strong>{activeDataset.instrumentName}</strong> • Phương pháp:{" "}
              <strong>{activeDataset.methodName}</strong> • Đơn vị: {activeDataset.unit}
            </CardDescription>
          </div>
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <Badge variant="success">● Đạt (PASS)</Badge>
            <Badge variant="warning">▲ Cảnh báo (1_2s)</Badge>
            <Badge variant="destructive">◆ Loại bỏ (1_3s / 2_2s / R_4s / 4_1s)</Badge>
          </div>
        </CardHeader>

        <CardContent className="pt-4">
          <LeveyJenningsChart
            title={activeDataset.analyteName}
            unit={activeDataset.unit}
            mean={activeDataset.mean}
            sd={activeDataset.sd}
            points={activeDataset.points}
          />
        </CardContent>
      </Card>

      {/* Live Backend API Connection Panel (MOD-003) */}
      <div className="grid gap-6 lg:grid-cols-5">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <Database className="size-4 text-primary" aria-hidden="true" />
              <span>Chuỗi IQC từ Rust API</span>
            </CardTitle>
            <CardDescription>
              Kết nối trực tiếp <code className="font-mono text-xs">GET /api/v1/iqc/chains</code>{" "}
              qua RLS TenantTx.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            {chainsQuery.isPending ? (
              <p className="text-sm text-muted-foreground">
                Đang tải danh sách chuỗi IQC…
              </p>
            ) : apiError ? (
              <Alert variant={apiError.isUnauthorized ? "warning" : "destructive"}>
                <AlertTriangle aria-hidden="true" />
                <AlertTitle>{apiError.code}</AlertTitle>
                <AlertDescription>
                  {apiError.detail}
                  {apiError.isUnauthorized
                    ? " Vui lòng đăng nhập tại trang /login để đính kèm Bearer JWT."
                    : ""}
                </AlertDescription>
              </Alert>
            ) : chainsQuery.data && chainsQuery.data.length > 0 ? (
              <div className="space-y-2">
                {chainsQuery.data.map((chain) => (
                  <div
                    key={chain.id}
                    className={`flex items-center justify-between rounded-md border p-2.5 text-xs ${
                      selectedChain?.id === chain.id
                        ? "border-primary bg-accent/50"
                        : "bg-background"
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="font-mono font-semibold text-foreground truncate">
                        {chain.id}
                      </div>
                      <div className="text-muted-foreground">
                        Trạng thái: {chain.is_active ? "Đang hoạt động" : "Tạm ngưng"}
                      </div>
                    </div>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => {
                        setSelectedChain(chain);
                        evaluateMutation.mutate(chain.id);
                      }}
                      disabled={evaluateMutation.isPending}
                    >
                      <Play className="size-3" aria-hidden="true" />
                      <span>Đánh giá</span>
                    </Button>
                  </div>
                ))}
              </div>
            ) : (
              <div className="rounded-md border border-dashed p-4 text-sm text-muted-foreground">
                Kết nối API thành công nhưng Lab hiện chưa có chuỗi IQC nào trong{" "}
                <code className="font-mono text-xs">iqc_chains</code>. Đang hiển thị
                dữ liệu chuẩn CLSI C24 mẫu ở biểu đồ bên trên.
              </div>
            )}

            {evaluateMutation.isError && evaluateMutation.error instanceof ApiError ? (
              <Alert variant="destructive">
                <AlertTriangle aria-hidden="true" />
                <AlertTitle>Đánh giá Westgard: {evaluateMutation.error.code}</AlertTitle>
                <AlertDescription>{evaluateMutation.error.detail}</AlertDescription>
              </Alert>
            ) : null}

            {evaluateMutation.isSuccess ? (
              <Alert variant="success">
                <CheckCircle2 aria-hidden="true" />
                <AlertTitle>
                  Động cơ {evaluateMutation.data.engine_version} đã đánh giá{" "}
                  {evaluateMutation.data.evaluated} điểm đo
                </AlertTitle>
                <AlertDescription>
                  Run ID: <code className="font-mono text-xs">{evaluateMutation.data.run_id}</code>
                </AlertDescription>
              </Alert>
            ) : null}
          </CardContent>
        </Card>

        {/* Recent Points & Violations Table */}
        <Card className="lg:col-span-3">
          <CardHeader>
            <CardTitle className="text-base">
              Danh sách điểm vi phạm & gần nhất ({activeDataset.analyteName})
            </CardTitle>
            <CardDescription>
              Làm tròn hiển thị theo quy tắc <code className="font-mono text-xs">ROUND_HALF_UP</code>;
              mã lô QC ẩn danh, không lưu PII bệnh nhân.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <div className="overflow-x-auto">
              <table className="w-full text-sm">
                <thead>
                  <tr className="border-b text-left text-xs font-semibold text-muted-foreground">
                    <th className="py-2 pr-3">Lượt</th>
                    <th className="py-2 pr-3">Ngày chạy</th>
                    <th className="py-2 pr-3 text-right">Giá trị ({activeDataset.unit})</th>
                    <th className="py-2 pr-3 text-right">SDI</th>
                    <th className="py-2 pr-3">Trạng thái</th>
                    <th className="py-2">Quy tắc Westgard</th>
                  </tr>
                </thead>
                <tbody className="divide-y">
                  {activeDataset.points
                    .filter((p) => p.status !== "PASS")
                    .concat(activeDataset.points.slice(-3))
                    .filter((item, idx, arr) => arr.findIndex((x) => x.id === item.id) === idx)
                    .map((p) => (
                      <tr key={p.id} className="hover:bg-muted/40">
                        <td className="py-2.5 pr-3 font-mono text-xs font-semibold">
                          {p.runLabel}
                        </td>
                        <td className="py-2.5 pr-3 text-xs text-muted-foreground tabular-nums">
                          {p.runDate}
                        </td>
                        <td className="py-2.5 pr-3 text-right font-mono tabular-nums">
                          {p.value.toFixed(2)}
                        </td>
                        <td className="py-2.5 pr-3 text-right font-mono tabular-nums">
                          {p.sdi >= 0 ? "+" : ""}
                          {p.sdi.toFixed(2)}
                        </td>
                        <td className="py-2.5 pr-3">
                          <Badge
                            variant={
                              p.status === "REJECTION"
                                ? "destructive"
                                : p.status === "WARNING"
                                  ? "warning"
                                  : "success"
                            }
                          >
                            {p.status}
                          </Badge>
                        </td>
                        <td className="py-2.5 font-mono text-xs">
                          {p.rules.length > 0 ? p.rules.join(", ") : "—"}
                        </td>
                      </tr>
                    ))}
                </tbody>
              </table>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
