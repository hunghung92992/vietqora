import * as React from "react";
import { X } from "lucide-react";

import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

export type RightDrawerSize = "sm" | "lg";

export interface RightDrawerProps {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  /** `sm` = 480px (form gọn), `lg` = 720px (form phức tạp / chi tiết / JSON Diff). */
  size?: RightDrawerSize;
  /** Khi `true`, chặn đóng bằng Esc, click nền mờ và nút `X` (tránh lệch trạng thái khi đang submit). */
  preventClose?: boolean;
  badge?: React.ReactNode;
  footer?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}

const SIZE_CLASSES: Record<RightDrawerSize, string> = {
  sm: "w-[min(100vw,480px)]",
  lg: "w-[min(100vw,720px)]",
};

/**
 * RightDrawer chuẩn Clinical Compact (`WEB_SPEC.md §2.1`) dùng native `<dialog>`:
 * - Mở bằng `showModal()` (top layer, focus trapping, Esc đóng sẵn, trả focus tự động).
 * - Hỗ trợ `closedby="any"` + fallback `pointerdown`/`pointerup` light-dismiss.
 * - Giữ nguyên cây DOM/state khi `AutoLockOverlay` mở `<dialog>` chồng lên phía trên.
 */
export function RightDrawer({
  open,
  onClose,
  title,
  description,
  size = "sm",
  preventClose = false,
  badge,
  footer,
  children,
  className,
}: RightDrawerProps) {
  const dialogRef = React.useRef<HTMLDialogElement | null>(null);
  const titleId = React.useId();
  const descriptionId = React.useId();
  const onCloseRef = React.useRef(onClose);
  const openRef = React.useRef(open);
  const preventCloseRef = React.useRef(preventClose);
  onCloseRef.current = onClose;
  openRef.current = open;
  preventCloseRef.current = preventClose;

  React.useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (open && !dialog.open && dialog.isConnected) {
      dialog.showModal();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  }, [open]);

  React.useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    const handleCancel = (e: Event) => {
      if (preventCloseRef.current) {
        e.preventDefault();
      }
    };

    const handleClose = () => {
      dialog.returnValue = "";
      if (!dialog.open && openRef.current) {
        onCloseRef.current();
      }
    };

    dialog.addEventListener("cancel", handleCancel);
    dialog.addEventListener("close", handleClose);

    const supportsClosedBy = "closedBy" in HTMLDialogElement.prototype;
    let pressedOutside = false;

    const isOutside = (e: PointerEvent) => {
      const rect = dialog.getBoundingClientRect();
      return (
        e.clientX < rect.left ||
        e.clientX > rect.right ||
        e.clientY < rect.top ||
        e.clientY > rect.bottom
      );
    };

    const handlePointerDown = (e: PointerEvent) => {
      if (preventCloseRef.current) {
        pressedOutside = false;
        return;
      }
      pressedOutside = e.target === dialog && isOutside(e);
    };

    const handlePointerUp = (e: PointerEvent) => {
      if (
        !preventCloseRef.current &&
        pressedOutside &&
        e.target === dialog &&
        isOutside(e) &&
        dialog.open
      ) {
        dialog.close();
      }
      pressedOutside = false;
    };

    if (!supportsClosedBy) {
      dialog.addEventListener("pointerdown", handlePointerDown);
      dialog.addEventListener("pointerup", handlePointerUp);
    }

    return () => {
      dialog.removeEventListener("cancel", handleCancel);
      dialog.removeEventListener("close", handleClose);
      if (!supportsClosedBy) {
        dialog.removeEventListener("pointerdown", handlePointerDown);
        dialog.removeEventListener("pointerup", handlePointerUp);
      }
    };
  }, []);

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      aria-describedby={description ? descriptionId : undefined}
      {...({ closedby: preventClose ? "none" : "any" } as Record<string, string>)}
      className={cn(
        "right-drawer fixed inset-y-0 right-0 left-auto m-0 ml-auto h-dvh max-h-dvh max-w-full border-l border-border bg-card p-0 text-card-foreground shadow-[-12px_0_32px_rgb(15_23_42/0.08)] open:flex open:flex-col",
        SIZE_CLASSES[size],
        className,
      )}
    >
      <div className="flex shrink-0 items-start justify-between gap-3 border-b border-border bg-background px-5 py-3.5">
        <div className="min-w-0 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h2
              id={titleId}
              className="text-base font-semibold leading-snug tracking-tight text-foreground"
            >
              {title}
            </h2>
            {badge}
          </div>
          {description ? (
            <p id={descriptionId} className="text-xs text-muted-foreground">
              {description}
            </p>
          ) : null}
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          disabled={preventClose}
          className="shrink-0 min-w-9"
          onClick={() => {
            if (!preventClose) dialogRef.current?.close();
          }}
          aria-label="Đóng ngăn trượt"
        >
          <X className="size-4" aria-hidden="true" />
        </Button>
      </div>

      <div className="flex-1 overflow-y-auto overscroll-contain px-5 py-4">
        {children}
      </div>

      {footer ? (
        <div className="flex shrink-0 items-center justify-end gap-2 border-t border-border bg-background px-5 py-3">
          {footer}
        </div>
      ) : null}
    </dialog>
  );
}
