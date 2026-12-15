import * as React from "react";
import { X } from "lucide-react";

import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

export interface ModalDialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  preventClose?: boolean;
  children: React.ReactNode;
  className?: string;
}

/**
 * Native `<dialog>` modal following modern web standards:
 * - Opened via `showModal()` (top layer, inert page, focus return, Esc built in).
 * - Declarative `closedby="any"` (hoặc `"none"` khi `preventClose`) với fallback an toàn.
 * - Scroll containment via `dialog:modal` + `dialog::backdrop` CSS in `index.css`.
 */
export function ModalDialog({
  open,
  onClose,
  title,
  description,
  preventClose = false,
  children,
  className,
}: ModalDialogProps) {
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
      const autoFocusTarget = dialog.querySelector<HTMLElement>(
        "[data-dialog-autofocus]:not(:disabled)",
      );
      if (autoFocusTarget) {
        autoFocusTarget.focus();
      }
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
      pressedOutside =
        !preventCloseRef.current && e.target === dialog && isOutside(e);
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
        "m-auto max-h-[90dvh] w-[min(92vw,34rem)] rounded-lg border border-border bg-card p-0 text-card-foreground shadow-[0_18px_48px_rgb(15_23_42/0.16)] open:flex open:flex-col",
        className,
      )}
    >
      <div className="flex items-start justify-between gap-3 border-b border-border bg-background px-5 py-3.5">
        <div className="space-y-0.5">
          <h2
            id={titleId}
            className="text-base font-semibold leading-snug tracking-tight text-foreground"
          >
            {title}
          </h2>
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
          className="shrink-0"
          disabled={preventClose}
          onClick={() => dialogRef.current?.close()}
          aria-label="Đóng hộp thoại"
        >
          <X className="size-4" aria-hidden="true" />
        </Button>
      </div>

      <div className="overflow-y-auto overscroll-contain px-5 py-4">{children}</div>
    </dialog>
  );
}
