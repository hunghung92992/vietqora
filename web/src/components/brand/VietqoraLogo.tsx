import logoSvgUrl from "@/assets/logo.svg";
import { cn } from "@/lib/utils";

export interface VietqoraLogoProps {
  /** Kích thước hiển thị theo chiều cao, luôn bảo toàn tỉ lệ gốc 380:96 của logo.svg */
  size?: "sm" | "md" | "lg";
  /** Đặt logo trên khung nền trắng bo góc thanh lịch khi hiển thị trên nền tối (như panel trái Login). */
  framed?: boolean;
  className?: string;
}

const SIZE_CLASSES: Record<NonNullable<VietqoraLogoProps["size"]>, string> = {
  sm: "h-7 w-auto",
  md: "h-8 w-auto",
  lg: "h-10 w-auto",
};

export function VietqoraLogo({
  size = "md",
  framed = false,
  className,
}: VietqoraLogoProps) {
  const img = (
    <img
      src={logoSvgUrl}
      alt="VIETQORA — Laboratory Quality Systems"
      width={380}
      height={96}
      decoding="async"
      draggable={false}
      className={cn(
        "block select-none object-contain",
        SIZE_CLASSES[size],
        !framed && className,
      )}
    />
  );

  if (!framed) {
    return img;
  }

  return (
    <span
      className={cn(
        "inline-flex items-center rounded-lg bg-white px-3.5 py-2 ring-1 ring-black/5",
        className,
      )}
    >
      {img}
    </span>
  );
}
