import * as React from "react";
import { Loader2, QrCode } from "lucide-react";

import { generateTotpQrDataUrl } from "@/lib/totp-qr";

interface TotpQrCodeProps {
  otpauthUri: string;
}

export function TotpQrCode({ otpauthUri }: TotpQrCodeProps) {
  const [dataUrl, setDataUrl] = React.useState<string | null>(null);
  const [error, setError] = React.useState<string | null>(null);

  React.useEffect(() => {
    let active = true;
    setError(null);
    void generateTotpQrDataUrl(otpauthUri)
      .then((url) => {
        if (active) setDataUrl(url);
      })
      .catch(() => {
        if (active) {
          setDataUrl(null);
          setError("Không thể tạo mã QR. Vui lòng dùng khóa Base32 bên dưới.");
        }
      });
    return () => {
      active = false;
    };
  }, [otpauthUri]);

  return (
    <div
      className="flex flex-col items-center gap-2 rounded-lg border border-border bg-background/80 p-3 text-center"
      data-testid="totp-qr-container"
    >
      <div className="flex items-center gap-1.5 text-xs font-medium text-foreground">
        <QrCode className="size-3.5 text-primary" aria-hidden="true" />
        <span>Quét mã QR bằng Google Authenticator / Authy</span>
      </div>

      {dataUrl ? (
        <div className="rounded-md border border-border bg-white p-2 shadow-xs">
          <img
            src={dataUrl}
            alt="Mã QR thiết lập xác thực 2 lớp TOTP 2FA"
            width={192}
            height={192}
            className="block h-44 w-44"
            data-testid="totp-qr-image"
          />
        </div>
      ) : error ? (
        <p className="text-[11px] text-destructive">{error}</p>
      ) : (
        <div className="flex h-44 w-44 items-center justify-center rounded-md border border-dashed border-border bg-white">
          <Loader2 className="size-5 animate-spin text-muted-foreground" aria-hidden="true" />
        </div>
      )}

      <p className="text-[11px] text-muted-foreground">
        Mở ứng dụng OTP → bấm <strong>+</strong> → chọn <strong>Quét mã QR</strong>.
      </p>
    </div>
  );
}
