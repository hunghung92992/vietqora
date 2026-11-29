import { Suspense, lazy } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Loader2 } from "lucide-react";

import { AuthProvider } from "@/contexts/auth-context";
import { AppShell } from "@/layouts/AppShell";

const DashboardPage = lazy(() =>
  import("@/pages/DashboardPage").then((m) => ({ default: m.DashboardPage })),
);
const IqcPage = lazy(() =>
  import("@/pages/IqcPage").then((m) => ({ default: m.IqcPage })),
);
const LoginPage = lazy(() =>
  import("@/pages/LoginPage").then((m) => ({ default: m.LoginPage })),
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
              <Route path="/login" element={<LoginPage />} />
              <Route element={<AppShell />}>
                <Route index element={<DashboardPage />} />
                <Route path="/iqc" element={<IqcPage />} />
                <Route
                  path="/mv"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-002"
                      title="Thẩm định & Xác nhận Phương pháp"
                      description="Triển khai 8 chuẩn CLSI/ISO (EP15-A3, ISO/TS 20914, EP06, EP28, EP17, EP12, EP09, EP26) chạy trên vietqora-calc-engine."
                      plannedEndpoint="/api/v1/mv/dossiers, /api/v1/mv/studies/{id}/calculate"
                    />
                  }
                />
                <Route
                  path="/eqa"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-011"
                      title="Ngoại kiểm EQA (ISO 13528)"
                      description="Quản lý chương trình ngoại kiểm, tính Z-score/SDI, En score và tự động liên kết hồ sơ CAPA."
                      plannedEndpoint="/api/v1/eqa/programs, /api/v1/eqa/rounds"
                    />
                  }
                />
                <Route
                  path="/inventory"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-014"
                      title="Thiết bị & Vật tư Hóa chất"
                      description="Quản lý lý lịch thiết bị, nhật ký hiệu chuẩn/bảo trì và tồn kho lô hóa chất theo hạn sử dụng."
                      plannedEndpoint="/api/v1/inventory/equipment, /api/v1/inventory/lots"
                    />
                  }
                />
                <Route
                  path="/iam"
                  element={
                    <ModulePlaceholderPage
                      moduleCode="MOD-017"
                      title="Quản trị Hệ thống & Phân quyền IAM"
                      description="Quản trị Multi-Tenant đa Lab (LAB-01..05), thành viên Lab và ma trận quyền CRUD từng phân hệ."
                      plannedEndpoint="/api/v1/tenants, /api/v1/tenants/{id}/permissions"
                    />
                  }
                />
              </Route>
              <Route path="*" element={<Navigate to="/" replace />} />
            </Routes>
          </Suspense>
        </BrowserRouter>
      </AuthProvider>
    </QueryClientProvider>
  );
}

export default App;
