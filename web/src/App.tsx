import { Suspense, lazy } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Loader2 } from "lucide-react";
import { PagePermissionGuard } from "@/components/auth/PagePermissionGuard";
import { ErrorBoundary } from "@/components/ui/error-boundary";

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
  import("@/features/system-admin/SystemAdminPage").then((m) => ({ default: m.SystemAdminPage })),
);
const AuditLogsPage = lazy(() =>
  import("@/features/audit-logs/AuditLogsPage").then((m) => ({ default: m.AuditLogsPage })),
);
const EquipmentInventoryPage = lazy(() =>
  import("@/features/equipment-inventory/EquipmentInventoryPage").then((m) => ({
    default: m.EquipmentInventoryPage,
  })),
);
const CatalogsPage = lazy(() =>
  import("@/features/catalogs/CatalogsPage").then((m) => ({
    default: m.CatalogsPage,
  })),
);
const IqcPage = lazy(() =>
  import("@/features/iqc/IqcPage").then((m) => ({
    default: m.IqcPage,
  })),
);
const CapaPage = lazy(() =>
  import("@/features/capa/CapaPage").then((m) => ({
    default: m.CapaPage,
  })),
);
const ReportsPage = lazy(() =>
  import("@/features/reports/ReportsPage").then((m) => ({ default: m.ReportsPage })),
);
const CalendarPage = lazy(() =>
  import("@/features/calendar/CalendarPage").then((m) => ({ default: m.CalendarPage })),
);
const EqaPage = lazy(() =>
  import("@/features/eqa/EqaPage").then((m) => ({
    default: m.EqaPage,
  })),
);
const LisBridgePage = lazy(() =>
  import("@/features/lis-bridge/LisBridgePage").then((m) => ({
    default: m.LisBridgePage,
  })),
);
const ValidationPage = lazy(() =>
  import("@/features/validation/ValidationPage").then((m) => ({
    default: m.ValidationPage,
  })),
);
const SlidesPage = lazy(() =>
  import("@/features/knowledge/KnowledgePages").then((m) => ({ default: m.SlidesPage })),
);
const TestLibraryPage = lazy(() =>
  import("@/features/knowledge/KnowledgePages").then((m) => ({ default: m.TestLibraryPage })),
);
const Simulation3dPage = lazy(() =>
  import("@/features/knowledge/KnowledgePages").then((m) => ({ default: m.Simulation3dPage })),
);
const RegulationsPage = lazy(() =>
  import("@/features/knowledge/KnowledgePages").then((m) => ({ default: m.RegulationsPage })),
);
const NewsPage = lazy(() =>
  import("@/features/knowledge/KnowledgePages").then((m) => ({ default: m.NewsPage })),
);
const ArticlesPage = lazy(() =>
  import("@/features/knowledge/KnowledgePages").then((m) => ({ default: m.ArticlesPage })),
);
const Iso2429Page = lazy(() =>
  import("@/features/iso2429/Iso2429Page").then((m) => ({ default: m.Iso2429Page })),
);
const HivDossierPage = lazy(() =>
  import("@/features/hiv-dossier/HivDossierPage").then((m) => ({ default: m.HivDossierPage })),
);
const DocumentsPage = lazy(() =>
  import("@/features/documents/DocumentsPage").then((m) => ({ default: m.DocumentsPage })),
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
                <Route path="/dashboard" element={<PagePermissionGuard pageKey="dashboard"><DashboardPage /></PagePermissionGuard>} />

                {/* Giai đoạn 1 — Quản trị Đa Lab, Hệ thống & Kiểm toán */}
                <Route path="/super/labs" element={<SuperLabsPage />} />
                <Route path="/system-admin" element={<ErrorBoundary><SystemAdminPage /></ErrorBoundary>} />
                <Route path="/audit-logs" element={<ErrorBoundary><PagePermissionGuard pageKey="audit-logs"><AuditLogsPage /></PagePermissionGuard></ErrorBoundary>} />

                {/* Giai đoạn 2 — Thiết bị/Kho FEFO, Danh mục, IQC & Cầu nối LIS */}
                <Route path="/equipment-inventory" element={<ErrorBoundary><PagePermissionGuard pageKey="equipment-inventory"><EquipmentInventoryPage /></PagePermissionGuard></ErrorBoundary>} />
                <Route path="/catalogs" element={<ErrorBoundary><PagePermissionGuard pageKey="catalogs"><CatalogsPage /></PagePermissionGuard></ErrorBoundary>} />
                <Route path="/iqc" element={<ErrorBoundary><PagePermissionGuard pageKey="iqc"><IqcPage /></PagePermissionGuard></ErrorBoundary>} />
                <Route
                  path="/lis-bridge"
                  element={
                    <ErrorBoundary>
                      <PagePermissionGuard pageKey="lis-bridge">
                        <LisBridgePage />
                      </PagePermissionGuard>
                    </ErrorBoundary>
                  }
                />

                {/* Giai đoạn 3 — EQA, CAPA & 22 chuẩn XNGTSD Plugin */}
                <Route
                  path="/eqa"
                  element={
                    <ErrorBoundary>
                      <PagePermissionGuard pageKey="eqa">
                        <EqaPage />
                      </PagePermissionGuard>
                    </ErrorBoundary>
                  }
                />
                <Route path="/capa" element={<ErrorBoundary><PagePermissionGuard pageKey="capa"><CapaPage /></PagePermissionGuard></ErrorBoundary>} />
                <Route
                  path="/validation"
                  element={
                    <ErrorBoundary>
                      <PagePermissionGuard pageKey="validation">
                        <ValidationPage />
                      </PagePermissionGuard>
                    </ErrorBoundary>
                  }
                />

                {/* Giai đoạn 4 — Lịch/Cảnh báo, BI & 6 phân hệ Tri thức */}
                <Route
                  path="/calendar"
                  element={
                    <ErrorBoundary>
                      <PagePermissionGuard pageKey="calendar">
                        <CalendarPage />
                      </PagePermissionGuard>
                    </ErrorBoundary>
                  }
                />
                <Route path="/reports" element={<ErrorBoundary><PagePermissionGuard pageKey="reports"><ReportsPage /></PagePermissionGuard></ErrorBoundary>} />
                <Route
                  path="/slides"
                  element={<ErrorBoundary><PagePermissionGuard pageKey="slides"><SlidesPage /></PagePermissionGuard></ErrorBoundary>}
                />
                <Route
                  path="/test-library"
                  element={<ErrorBoundary><PagePermissionGuard pageKey="test-library"><TestLibraryPage /></PagePermissionGuard></ErrorBoundary>}
                />
                <Route
                  path="/3d-simulation"
                  element={<ErrorBoundary><PagePermissionGuard pageKey="3d-simulation"><Simulation3dPage /></PagePermissionGuard></ErrorBoundary>}
                />
                <Route
                  path="/regulations"
                  element={<ErrorBoundary><PagePermissionGuard pageKey="regulations"><RegulationsPage /></PagePermissionGuard></ErrorBoundary>}
                />
                <Route
                  path="/news"
                  element={<ErrorBoundary><PagePermissionGuard pageKey="news"><NewsPage /></PagePermissionGuard></ErrorBoundary>}
                />
                <Route
                  path="/articles"
                  element={<ErrorBoundary><PagePermissionGuard pageKey="articles"><ArticlesPage /></PagePermissionGuard></ErrorBoundary>}
                />

                {/* Giai đoạn 5 — Tủ Hồ sơ 2429-BYT & Quản lý SOP */}
                <Route
                  path="/iso-2429"
                  element={
                    <ErrorBoundary>
                      <PagePermissionGuard pageKey="iso-2429">
                        <Iso2429Page />
                      </PagePermissionGuard>
                    </ErrorBoundary>
                  }
                />
                <Route
                  path="/hiv-dossier"
                  element={
                    <ErrorBoundary>
                      <PagePermissionGuard pageKey="hiv-dossier">
                        <HivDossierPage />
                      </PagePermissionGuard>
                    </ErrorBoundary>
                  }
                />
                <Route
                  path="/documents"
                  element={
                    <ErrorBoundary>
                      <PagePermissionGuard pageKey="documents">
                        <DocumentsPage />
                      </PagePermissionGuard>
                    </ErrorBoundary>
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
