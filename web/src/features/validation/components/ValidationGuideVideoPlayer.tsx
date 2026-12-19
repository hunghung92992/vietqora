import * as React from "react";
import { useQuery } from "@tanstack/react-query";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { validationApi } from "../api";
import { isAllowedVideoPlaybackUrl, resolveVideoUrl } from "../videoUrl";
import type { ValidationProtocolGuideDto } from "../guideTypes";
import { formatValidationError } from "../utils";

export interface ValidationGuideVideoPlayerProps {
  guide: ValidationProtocolGuideDto | null;
  videoTitle: string;
  onConfigure?: () => void;
}

export function ValidationGuideVideoPlayer({ guide, videoTitle, onConfigure }: ValidationGuideVideoPlayerProps) {
  const [playbackError, setPlaybackError] = React.useState(false);
  const sourceType = guide?.video_source_type ?? "NONE";
  const fileId = guide?.video_file_id ?? null;
  const downloadQuery = useQuery({
    queryKey: ["validation", "guide-video", fileId],
    queryFn: () => validationApi.getEvidenceDownloadUrl(fileId ?? ""),
    enabled: sourceType === "UPLOAD" && Boolean(fileId),
    retry: false,
  });

  if (!guide || sourceType === "NONE") {
    return (
      <div className="space-y-2">
        <p className="font-medium text-foreground">Chưa gắn video hướng dẫn cho chuẩn này.</p>
        {onConfigure ? <Button type="button" size="sm" variant="outline" onClick={onConfigure}>Cấu hình video</Button> : null}
      </div>
    );
  }

  if (sourceType === "UPLOAD") {
    if (!fileId) return <Alert variant="destructive" role="alert"><AlertDescription>Video tải lên chưa có mã tệp hợp lệ.</AlertDescription></Alert>;
    if (downloadQuery.isPending) return <p role="status">Đang lấy liên kết phát video…</p>;
    if (downloadQuery.isError) return <Alert variant="destructive" role="alert"><AlertDescription>{formatValidationError(downloadQuery.error)}</AlertDescription></Alert>;
    const downloadUrl = downloadQuery.data?.download_url ?? "";
    let safeUrl: string | null = null;
    try {
      const parsed = new URL(downloadUrl);
      if (isAllowedVideoPlaybackUrl(downloadUrl)) {
        safeUrl = parsed.toString();
      }
    } catch {
      safeUrl = null;
    }
    if (!safeUrl) return <Alert variant="destructive" role="alert"><AlertDescription>Liên kết phát video không hợp lệ.</AlertDescription></Alert>;
    return (
      <div className="space-y-2">
        {downloadQuery.isFetching ? <p role="status">Đang làm mới liên kết phát video…</p> : null}
        {playbackError ? <Alert variant="destructive" role="alert"><AlertDescription>Không thể phát video trong trình duyệt này.</AlertDescription></Alert> : null}
        <video
          src={safeUrl}
          controls
          playsInline
          preload="metadata"
          className="w-full max-h-[420px] rounded-md bg-black"
          aria-label={videoTitle}
          onError={() => setPlaybackError(true)}
        />
      </div>
    );
  }

  const resolved = resolveVideoUrl(guide.video_url ?? "");
  if (resolved.kind === "iframe") {
    return <iframe src={resolved.embedUrl} title={videoTitle} sandbox="allow-scripts allow-same-origin allow-presentation" allowFullScreen referrerPolicy="strict-origin-when-cross-origin" className="aspect-video w-full rounded-md border-0 bg-black" />;
  }
  if (resolved.kind === "video") {
    return (
      <div className="space-y-2">
        {playbackError ? <Alert variant="destructive" role="alert"><AlertDescription>Không thể phát video trong trình duyệt này.</AlertDescription></Alert> : null}
        <video src={resolved.src} controls playsInline preload="metadata" className="w-full max-h-[420px] rounded-md bg-black" aria-label={videoTitle} onError={() => setPlaybackError(true)} />
      </div>
    );
  }
  if (resolved.kind === "external") {
    return <Button asChild variant="outline" size="sm"><a href={resolved.href} target="_blank" rel="noopener noreferrer">Mở liên kết hướng dẫn ở tab mới</a></Button>;
  }
  return <Alert variant="destructive" role="alert"><AlertDescription>Liên kết video không hợp lệ hoặc không an toàn.</AlertDescription></Alert>;
}
