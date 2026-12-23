import { Suspense, lazy } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Loader2 } from "lucide-react";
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
                <Route path="/dashboard" element={<DashboardPage />} />

                {/* Giai đoạn 1 — Quản trị Đa Lab, Hệ thống & Kiểm toán */}
                <Route path="/super/labs" element={<SuperLabsPage />} />
                <Route path="/system-admin" element={<ErrorBoundary><SystemAdminPage /></ErrorBoundary>} />
                <Route path="/audit-logs" element={<ErrorBoundary><AuditLogsPage /></ErrorBoundary>} />

                {/* Giai đoạn 2 — Thiết bị/Kho FEFO, Danh mục, IQC & Cầu nối LIS */}
                <Route path="/equipment-inventory" element={<ErrorBoundary><EquipmentInventoryPage /></ErrorBoundary>} />
                <Route path="/catalogs" element={<ErrorBoundary><CatalogsPage /></ErrorBoundary>} />
                <Route path="/iqc" element={<ErrorBoundary><IqcPage /></ErrorBoundary>} />
                <Route
                  path="/lis-bridge"
                  element={
                    <ErrorBoundary>
                      <LisBridgePage />
                    </ErrorBoundary>
                  }
                />

                {/* Giai đoạn 3 — EQA, CAPA & 22 chuẩn XNGTSD Plugin */}
                <Route
                  path="/eqa"
                  element={
                    <ErrorBoundary>
                      <EqaPage />
                    </ErrorBoundary>
                  }
                />
                <Route path="/capa" element={<ErrorBoundary><CapaPage /></ErrorBoundary>} />
                <Route
                  path="/validation"
                  element={
                    <ErrorBoundary>
                      <ValidationPage />
                    </ErrorBoundary>
                  }
                />

                {/* Giai đoạn 4 — Lịch/Cảnh báo, BI & 6 phân hệ Tri thức */}
                <Route
                  path="/calendar"
                  element={
                    <ErrorBoundary>
                      <CalendarPage />
                    </ErrorBoundary>
                  }
                />
                <Route path="/reports" element={<ErrorBoundary><ReportsPage /></ErrorBoundary>} />
                <Route
                  path="/slides"
                  element={<ErrorBoundary><SlidesPage /></ErrorBoundary>}
                />
                <Route
                  path="/test-library"
                  element={<ErrorBoundary><TestLibraryPage /></ErrorBoundary>}
                />
                <Route
                  path="/3d-simulation"
                  element={<ErrorBoundary><Simulation3dPage /></ErrorBoundary>}
                />
                <Route
                  path="/regulations"
                  element={<ErrorBoundary><RegulationsPage /></ErrorBoundary>}
                />
                <Route
                  path="/news"
                  element={<ErrorBoundary><NewsPage /></ErrorBoundary>}
                />
                <Route
                  path="/articles"
                  element={<ErrorBoundary><ArticlesPage /></ErrorBoundary>}
                />

                {/* Giai đoạn 5 — Tủ Hồ sơ 2429-BYT & Quản lý SOP */}
                <Route
                  path="/iso-2429"
                  element={
                    <ErrorBoundary>
                      <Iso2429Page />
                    </ErrorBoundary>
                  }
                />
                <Route
                  path="/hiv-dossier"
                  element={
                    <ErrorBoundary>
                      <HivDossierPage />
                    </ErrorBoundary>
                  }
                />
                <Route
                  path="/documents"
                  element={
                    <ErrorBoundary>
                      <DocumentsPage />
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
