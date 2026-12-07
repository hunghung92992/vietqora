import * as React from "react";
import { AlertTriangle, Loader2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { ModalDialog } from "@/components/ui/modal-dialog";

export interface ConfirmDialogProps {
  open: boolean;
  onClose: () => void;
  onConfirm: () => void | Promise<void>;
  title: string;
  description: string;
  confirmLabel?: string;
  cancelLabel?: string;
  destructive?: boolean;
  focusCancel?: boolean;
  busy?: boolean;
  children?: React.ReactNode;
}

export function ConfirmDialog({
  open,
  onClose,
  onConfirm,
  title,
  description,
  confirmLabel = "Xác nhận",
  cancelLabel = "Hủy bỏ",
  destructive = false,
  focusCancel = false,
  busy = false,
  children,
}: ConfirmDialogProps) {
  const focusSafeAction = destructive || focusCancel;
  return (
    <ModalDialog
      open={open}
      onClose={onClose}
      title={title}
      description={description}
      preventClose={busy}
      className="w-[min(92vw,28rem)]"
    >
      <div className="space-y-4">
        {destructive ? (
          <div className="flex items-start gap-2.5 rounded-md border border-destructive/25 bg-destructive/5 p-3 text-xs text-destructive">
            <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <span>Thao tác này sẽ được ghi nhận vào Nhật ký Kiểm toán bất biến (MOD-018).</span>
          </div>
        ) : null}

        {children}

        <div className="flex items-center justify-end gap-2 pt-1">
          <Button
            type="button"
            variant="outline"
            size="sm"
            data-dialog-autofocus={focusSafeAction ? "" : undefined}
            onClick={onClose}
            disabled={busy}
          >
            {cancelLabel}
          </Button>
          <Button
            type="button"
            variant={destructive ? "destructive" : "default"}
            size="sm"
            onClick={() => void onConfirm()}
            disabled={busy}
          >
            {busy ? (
              <>
                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                <span>Đang xử lý…</span>
              </>
            ) : (
              confirmLabel
            )}
          </Button>
        </div>
      </div>
    </ModalDialog>
  );
}
