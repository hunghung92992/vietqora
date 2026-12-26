import { Award, ExternalLink, ShieldCheck } from "lucide-react";

import {
  SITE_COMPLIANCE_CERTIFICATES,
  SITE_OPERATOR_META,
  isSafeCertificateUrl,
  type ComplianceCertificateSlot,
} from "@/lib/site-compliance";
import { useSiteSettings } from "@/lib/use-site-settings";
import { cn } from "@/lib/utils";

interface SiteComplianceFooterProps {
  compact?: boolean;
  className?: string;
}

function CertificateBadgeSlot({
  cert,
  compact,
}: {
  cert: ComplianceCertificateSlot;
  compact: boolean;
}) {
  const hasOfficialImage = Boolean(cert.imageUrl?.trim());
  const safeUrl = isSafeCertificateUrl(cert.verifyUrl) ? cert.verifyUrl : undefined;

  const inner = hasOfficialImage ? (
    <div className="flex items-center gap-2">
      <img
        src={cert.imageUrl}
        alt={cert.title}
        className={cn("w-auto object-contain", compact ? "h-7" : "h-9")}
        loading="lazy"
      />
      {cert.registrationCode ? (
        <span className="font-mono text-[10px] text-muted-foreground">
          {cert.registrationCode}
        </span>
      ) : null}
    </div>
  ) : (
    <div className="flex items-center gap-2">
      <span
        className="flex h-7 w-7 shrink-0 items-center justify-center rounded border border-dashed border-border bg-background text-muted-foreground"
        aria-hidden="true"
      >
        {cert.id === "moit" ? (
          <ShieldCheck className="size-3.5 text-primary/70" />
        ) : (
          <Award className="size-3.5 text-muted-foreground" />
        )}
      </span>
      <span className="min-w-0 text-left leading-tight">
        <span className="block truncate text-[11px] font-semibold text-foreground/85">
          {cert.title}
        </span>
        {!compact ? (
          <span className="block truncate text-[10px] text-muted-foreground">
            {cert.subtitle}
          </span>
        ) : null}
      </span>
    </div>
  );

  const boxClass = cn(
    "inline-flex items-center rounded-md border px-2.5 py-1.5 transition-colors",
    hasOfficialImage
      ? "border-border bg-card hover:border-primary/40"
      : "border-dashed border-border/90 bg-muted/30",
    compact ? "max-w-[200px]" : "max-w-[260px]",
  );

  if (safeUrl) {
    return (
      <a
        href={safeUrl}
        target="_blank"
        rel="noopener noreferrer"
        className={cn(boxClass, "gap-1.5 hover:bg-secondary/60")}
        data-testid={`compliance-slot-${cert.id}`}
      >
        {inner}
        <ExternalLink className="size-3 shrink-0 text-muted-foreground" aria-hidden="true" />
      </a>
    );
  }

  return (
    <div
      className={boxClass}
      title={cert.subtitle}
      data-testid={`compliance-slot-${cert.id}`}
    >
      {inner}
    </div>
  );
}

export function SiteComplianceFooter({
  compact = false,
  className,
}: SiteComplianceFooterProps) {
  const { complianceFooterVisible } = useSiteSettings();
  if (!complianceFooterVisible) {
    return null;
  }

  return (
    <footer
      aria-label="Thông tin pháp lý và chứng chỉ"
      data-testid="site-compliance-footer"
      className={cn(
        "border-t border-border bg-card/70 text-muted-foreground",
        compact ? "px-4 py-3 lg:px-5" : "px-5 py-4",
        className,
      )}
    >
      <div
        className={cn(
          "mx-auto flex w-full flex-col gap-3 sm:flex-row sm:items-center sm:justify-between",
          compact ? "max-w-[1400px]" : "max-w-5xl",
        )}
      >
        <div className="min-w-0 space-y-0.5 text-xs">
          <div className="font-semibold text-foreground/90">
            © {new Date().getFullYear()} {SITE_OPERATOR_META.brand}
            <span className="mx-1.5 font-normal text-border">|</span>
            <span className="font-normal text-muted-foreground">
              {SITE_OPERATOR_META.tagline}
            </span>
          </div>
          <p className="text-[11px] text-muted-foreground">
            Khu vực hiển thị chứng nhận khai báo Bộ Công Thương và các chứng chỉ pháp lý, bảo mật của hệ thống.
          </p>
        </div>

        <div
          className="flex flex-wrap items-center gap-2"
          aria-label="Danh sách chứng chỉ và khai báo"
        >
          {SITE_COMPLIANCE_CERTIFICATES.map((cert) => (
            <CertificateBadgeSlot key={cert.id} cert={cert} compact={compact} />
          ))}
        </div>
      </div>
    </footer>
  );
}
