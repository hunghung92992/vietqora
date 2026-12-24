import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { Sparkles } from "lucide-react";

import { ErrorBoundary } from "@/components/ui/error-boundary";
import { useAuth } from "@/contexts/auth-context";
import { cn } from "@/lib/utils";
import { assistantApi } from "./api";

const AssistantDrawer = React.lazy(() => import("./AssistantDrawer"));

export interface AssistantLauncherProps {
  currentRoute: string;
  isLocked: boolean;
  hasLockWarning?: boolean;
}

export function AssistantLauncher({
  currentRoute,
  isLocked,
  hasLockWarning = false,
}: AssistantLauncherProps) {
  const { me, isAuthenticated } = useAuth();
  const [open, setOpen] = React.useState(false);
  const [hasOpened, setHasOpened] = React.useState(false);

  const hasLabContext =
    Boolean(me) &&
    (me?.role !== "SUPER_ADMIN" || Boolean(me?.super_context));

  const statusQuery = useQuery({
    queryKey: ["assistant-status", me?.tenant.id, me?.user.id],
    queryFn: () => assistantApi.getStatus(),
    enabled: isAuthenticated && hasLabContext && !isLocked,
    staleTime: 60_000,
    retry: 0,
  });

  // Đóng ngay Drawer khi Auto-Lock kích hoạt, đổi Lab hoặc khi AI bị tắt
  React.useEffect(() => {
    if (isLocked || !hasLabContext || statusQuery.data?.enabled === false) {
      setOpen(false);
    }
  }, [isLocked, hasLabContext, statusQuery.data?.enabled, me?.tenant.id]);

  if (!hasLabContext || !statusQuery.data?.enabled) {
    return null;
  }

  return (
    <>
      {!isLocked ? (
        <button
          type="button"
          onClick={() => {
            setHasOpened(true);
            setOpen(true);
          }}
          aria-label="Mở Trợ lý AI VIETQORA"
          title="Trợ lý AI VIETQORA"
          data-testid="assistant-launcher-button"
          className={cn(
            "fixed right-4 z-30 inline-flex h-10 items-center gap-2 rounded-full border border-primary/20 bg-primary px-4 text-xs font-semibold text-primary-foreground shadow-[0_6px_18px_rgb(15_76_129/0.26)] transition-[background-color,transform,bottom,opacity] duration-150 hover:bg-primary/90 active:scale-[0.98] motion-reduce:transform-none motion-reduce:transition-none",
            hasLockWarning ? "bottom-20" : "bottom-4",
            open && "pointer-events-none invisible opacity-0",
          )}
        >
          <Sparkles className="size-4 shrink-0" aria-hidden="true" />
          <span>Trợ lý AI</span>
        </button>
      ) : null}

      {hasOpened ? (
        <ErrorBoundary
          fallback={<></>}
          onError={() => {
            setOpen(false);
            setHasOpened(false);
          }}
        >
          <React.Suspense fallback={null}>
            <AssistantDrawer
              key={`${me?.tenant.id ?? ""}-${me?.user.id ?? ""}`}
              open={open && !isLocked}
              onClose={() => setOpen(false)}
              currentRoute={currentRoute}
              status={statusQuery.data}
              hasLockWarning={hasLockWarning}
            />
          </React.Suspense>
        </ErrorBoundary>
      ) : null}
    </>
  );
}
