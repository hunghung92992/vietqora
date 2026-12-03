import { Suspense, lazy } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Loader2 } from "lucide-react";

import { AuthProvider } from "@/contexts/auth-context";
import { AppShell } from "@/layouts/AppShell";

// Code-splitting bằng React.lazy cho toàn bộ các trang
const LoginPage = lazy(() =>
  import("@/pages/LoginPage").then((m) => ({ default: m.LoginPage })),
);
const RegisterLabPage = lazy(() =>
  import("@/pages/RegisterLabPage").then((m) => ({ default: m.RegisterLabPage })),
);
const LabStatusPage = lazy(() =>
  import("@/pages/LabStatusPage").then((m) => ({ default: m.LabStatusPage })),
);
const DashboardPage = lazy(() =>
  import("@/pages/DashboardPage").then((m) => ({ default: m.DashboardPage })),
);
const SuperLabsPage = lazy(() =>
  import("@/pages/SuperLabsPage").then((m) => ({ default: m.SuperLabsPage })),
);
const SystemAdminPage = lazy(() =>
  import("@/pages/SystemAdminPage").then((m) => ({ default: m.SystemAdminPage })),
);
const AuditLogsPage = lazy(() =>
  import("@/pages/AuditLogsPage").then((m) => ({ default: m.AuditLogsPage })),
);
const ModulePlaceholderPage = lazy(() =>
  import("@/pages/ModulePlaceholderPage").then((m) => ({
    default: m.ModulePlaceholderPage,
  })),
);

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 15_000,
      refetchOnWindowFocus: false,
      retry: 0,
    },
  },
});

function RouteLoadingFallback() {
  return (
    <div
      className="flex min-h-[240px] items-center justify-center gap-2.5 text-sm text-muted-foreground"
      role="status"
      aria-live="polite"
    >
      <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
      <span>Đang tải phân hệ…</span>
    </div>
  );
}

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AuthProvider>
        <BrowserRouter>
          <Suspense fallback={<RouteLoadingFallback />}>
            <Routes>
              {/* Trang 00 — Cổng công khai */}
              <Route path="/login" element={<LoginPage />} />
              <Route path="/register-lab" element={<RegisterLabPage />} />
              <Route path="/lab-status" element={<LabStatusPage />} />

              {/* Khung AppShell được bảo vệ xác thực */}
              <Route element={<AppShell />}>
                <Route index element={<Navigate to="/dashboard" replace />} />
                <Route path="/dashboard" element={<DashboardPage />} />

                {/* Giai đoạn 1 — Quản trị Đa Lab, Hệ thống & Kiểm toán */}
                <Route path="/super/labs" element={<SuperLabsPage />} />
                <Route path="/system-admin" element={<SystemAdminPage />} />
                <Route path="/audit-logs" element={<AuditLogsPage />} />

                {/* Giai đoạn 2 — Thiết bị/Kho FEFO, Danh mục, IQC & Cầu nối LIS */}
                <Route
                  path="/equipment-inventory"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-014"
                      phase="Giai đoạn 2 · Bước 2.1"
                      title="Thiết bị LIS & Kho Vật tư Hóa chất FEFO"
                      description="Quản lý 4 nhóm thiết bị, nhật ký bảo trì/hiệu chuẩn tính Downtime và kho FEFO 2429-BYT (ẩn đơn giá khi thiếu cờ VIEW_INVENTORY_FINANCIAL)."
                      plannedEndpoint="/api/v1/equipment, /api/v1/inventory/lots"
                    />
                  }
                />
                <Route
                  path="/catalogs"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-003-CAT"
                      phase="Giai đoạn 2 · Bước 2.2"
                      title="Danh mục Xét nghiệm, Lô QC & Giới hạn TEa"
                      description="Bố cục Master–Detail 32%/68% cho Định lượng, Bán định lượng, Định tính, Clone Lô, lịch sử mốc CLSI C24 và Mapping LIS."
                      plannedEndpoint="/api/v1/catalogs/tests, /api/v1/catalogs/qc-lots"
                    />
                  }
                />
                <Route
                  path="/iqc"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-003"
                      phase="Giai đoạn 2 · Bước 2.3"
                      title="Nội kiểm IQC Nâng cao"
                      description="Nhập liệu 1–3 mức, biểu đồ Levey-Jennings / Step Chart, 12 quy tắc Westgard + 7T + Across-Level, Six Sigma, CUSUM, Youden, OPSpecs và cơ chế Hard-Lock."
                      plannedEndpoint="/api/v1/iqc/runs, /api/v1/iqc/hard-lock/unlock, /api/v1/iqc/months/lock"
                    />
                  }
                />
                <Route
                  path="/lis-bridge"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-013"
                      phase="Giai đoạn 2 · Bước 2.5"
                      title="Cầu nối Thiết bị LIS & Đồng bộ Ngoại tuyến"
                      description="Giám sát cổng COM/TCP/FILE, Driver Profiles (ASTM/HL7/ASCII), Sandbox Dry-Run, Ed25519 Device Token và hộp đen SQLite WAL Zero-PII."
                      plannedEndpoint="/api/v1/lis/ingest, /api/v1/lis/driver-profiles"
                    />
                  }
                />

                {/* Giai đoạn 3 — EQA, CAPA & 22 chuẩn XNGTSD Plugin */}
                <Route
                  path="/eqa"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-011"
                      phase="Giai đoạn 3 · Bước 3.1"
                      title="Ngoại kiểm EQA (ISO 13528 & XN.QTQL.016-BM.01)"
                      description="Quản lý đa trung tâm ngoại kiểm, đánh giá 2 giai đoạn A/B, Z-score/SDI/En, 4 biểu đồ phân tích và xuất PDF/ZIP khóa SHA-256."
                      plannedEndpoint="/api/v1/eqa/programs, /api/v1/eqa/rounds/{id}/submit"
                    />
                  }
                />
                <Route
                  path="/capa"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-012"
                      phase="Giai đoạn 3 · Bước 3.2"
                      title="Quản lý Sự cố & SKPH / CAPA (XN.QTQL.025-BM.01)"
                      description="Bảng tổng hợp & Kanban 5 cột, 7 nguồn tiếp nhận, phân tích 5-Why/5M, bằng chứng 5 vị trí tùy chọn và khóa bất biến SHA-256."
                      plannedEndpoint="/api/v1/capa, /api/v1/capa/{id}/export-zip"
                    />
                  }
                />
                <Route
                  path="/validation"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-002"
                      phase="Giai đoạn 3 · Bước 3.3–3.4"
                      title="Xác nhận Giá trị Sử dụng Phương pháp, Sinh phẩm & Hóa chất"
                      description="Kiến trúc Plugin ProtocolRegistry hỗ trợ trọn bộ 22 chuẩn CLSI/ISO/2429-BYT, Khung 9 Khối chuẩn và liên thông nghiệm thu Lô Kho FEFO."
                      plannedEndpoint="/api/v1/validation/protocols, /api/v1/validation/dossiers/{id}/lock"
                    />
                  }
                />

                {/* Giai đoạn 4 — Lịch/Cảnh báo, BI & 6 phân hệ Tri thức */}
                <Route
                  path="/calendar"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-015"
                      phase="Giai đoạn 4 · Bước 4.1"
                      title="Lịch Công việc, Cảnh báo 6 Nguồn & Bàn giao Ca"
                      description="Trung tâm cảnh báo 6 nguồn thời gian thực (SSE), leo thang 3 tầng, Quiet Hours, Sổ bàn giao ca và Kế hoạch Chất lượng 12 tháng."
                      plannedEndpoint="/api/v1/alerts, /api/v1/events/stream, /api/v1/shift-handovers"
                    />
                  }
                />
                <Route
                  path="/reports"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-016"
                      phase="Giai đoạn 4 · Bước 4.2"
                      title="Báo cáo BI & Phân tích Tổng hợp (18 Phân hệ)"
                      description="6 trụ cột chỉ số chất lượng Executive QIs, Gói Xem xét của Lãnh đạo (Management Review Pack) và đối sánh Đa Lab cho Super Admin."
                      plannedEndpoint="/api/v1/reports/qis, /api/v1/reports/management-review/export"
                    />
                  }
                />
                <Route
                  path="/slides"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-005"
                      phase="Giai đoạn 4 · Bước 4.3"
                      title="Thư viện Tiêu bản Vi thể & Tự luyện CME"
                      description="Không gian xem & tự luyện chấm điểm tiêu bản toàn Lab kết hợp Xưởng biên tập Content Studio phân quyền theo phạm vi."
                      plannedEndpoint="/api/v1/knowledge/MOD-005, /api/v1/studio/knowledge/MOD-005"
                    />
                  }
                />
                <Route
                  path="/test-library"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-006"
                      phase="Giai đoạn 4 · Bước 4.3"
                      title="Thư viện Xét nghiệm Lâm sàng"
                      description="Tra cứu 7 mục thông tin lâm sàng liên kết trực tiếp Danh mục Xét nghiệm (/catalogs)."
                      plannedEndpoint="/api/v1/knowledge/MOD-006"
                    />
                  }
                />
                <Route
                  path="/3d-simulation"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-007"
                      phase="Giai đoạn 4 · Bước 4.3"
                      title="Mô phỏng Thiết bị 3D WebGL"
                      description="Trình xem mô hình 3D Three.js (.glb/.gltf) xoay 360 độ kèm điểm chú thích Hotspots."
                      plannedEndpoint="/api/v1/knowledge/MOD-007"
                    />
                  }
                />
                <Route
                  path="/regulations"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-008"
                      phase="Giai đoạn 4 · Bước 4.3"
                      title="Văn bản Pháp quy & Tiêu chuẩn"
                      description="Kho văn bản pháp quy 2 tầng (Global & Nội bộ Lab) kèm tính năng xác nhận đã đọc."
                      plannedEndpoint="/api/v1/knowledge/MOD-008"
                    />
                  }
                />
                <Route
                  path="/news"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-009"
                      phase="Giai đoạn 4 · Bước 4.3"
                      title="Tin tức Chuyên ngành"
                      description="Bản tin chất lượng xét nghiệm và thông báo nội bộ phòng xét nghiệm."
                      plannedEndpoint="/api/v1/knowledge/MOD-009"
                    />
                  }
                />
                <Route
                  path="/articles"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-010"
                      phase="Giai đoạn 4 · Bước 4.3"
                      title="Bài viết Chuyên môn"
                      description="Bài viết đào tạo chuyên môn liên tục (CME) kèm thống kê xác nhận đọc."
                      plannedEndpoint="/api/v1/knowledge/MOD-010"
                    />
                  }
                />

                {/* Giai đoạn 5 — Tủ Hồ sơ 2429-BYT & Quản lý SOP */}
                <Route
                  path="/iso-2429"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-004"
                      phase="Giai đoạn 5 · Bước 5.1–5.2"
                      title="Tủ Hồ sơ 2429-BYT theo Năm (12 Ngăn Chuyên biệt)"
                      description="169 tiêu chí / 226 tiểu mục / 268 điểm / 6 mức chất lượng, chế độ Đoàn Kiểm tra (Inspector View) và xuất/nhập Excel 16 sheet."
                      plannedEndpoint="/api/v1/iso2429/cabinets/{year}, /api/v1/iso2429/evaluations/{id}"
                    />
                  }
                />
                <Route
                  path="/documents"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="DOC"
                      phase="Giai đoạn 5 · Bước 5.2"
                      title="Quản lý Tài liệu, SOP & Biểu mẫu"
                      description="Phân quyền 2 cấp bậc, đồng bộ 2 chiều với 12 ngăn 2429-BYT, Obsolete Lock và xác nhận đã đọc."
                      plannedEndpoint="/api/v1/documents, /api/v1/documents/{id}/publish, /api/v1/documents/{id}/ack"
                    />
                  }
                />
              </Route>

              <Route path="*" element={<Navigate to="/dashboard" replace />} />
            </Routes>
          </Suspense>
        </BrowserRouter>
      </AuthProvider>
    </QueryClientProvider>
  );
}

export default App;
