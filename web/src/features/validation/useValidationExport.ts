import * as React from "react";

import { downloadDossierExport } from "./api";
import { formatValidationError } from "./utils";

export type ValidationExportFormat = "docx" | "xlsx" | "zip";

export function useValidationExport(dossierId: string, setNotice: (notice: string | null) => void) {
  const [exportBusy, setExportBusy] = React.useState(false);
  const exportBusyRef = React.useRef(false);

  const exportDossier = React.useCallback(async (format: ValidationExportFormat) => {
    if (!dossierId || exportBusyRef.current) return;
    exportBusyRef.current = true;
    setExportBusy(true);
    try {
      const result = await downloadDossierExport(dossierId, format);
      const url = URL.createObjectURL(result.blob);
      const anchor = document.createElement("a");
      anchor.href = url;
      anchor.download = result.filename;
      document.body.append(anchor);
      anchor.click();
      anchor.remove();
      URL.revokeObjectURL(url);
      setNotice(format === "docx" ? "Đã tải báo cáo DOCX." : format === "xlsx" ? "Đã tải báo cáo Excel." : "Đã tải gói ZIP kèm manifest SHA-256.");
    } catch (error) {
      setNotice("Không thể xuất báo cáo: " + formatValidationError(error));
    } finally {
      exportBusyRef.current = false;
      setExportBusy(false);
    }
  }, [dossierId, setNotice]);

  return { exportBusy, exportDossier };
}
