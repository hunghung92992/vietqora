export type ResolvedVideoUrl =
  | { kind: "iframe"; embedUrl: string }
  | { kind: "video"; src: string }
  | { kind: "external"; href: string }
  | { kind: "invalid" };

const invalid: ResolvedVideoUrl = { kind: "invalid" };
const VIDEO_ID = /^[A-Za-z0-9_-]{6,64}$/;

export function isAllowedVideoPlaybackUrl(value: string): boolean {
  try {
    const url = new URL(value);
    const isLocalDevelopmentHost =
      url.hostname === "localhost" || url.hostname === "127.0.0.1";
    return (
      !url.username &&
      !url.password &&
      (url.protocol === "https:" ||
        (url.protocol === "http:" && isLocalDevelopmentHost))
    );
  } catch {
    return false;
  }
}

function isPrivateIpv4(hostname: string): boolean {
  const parts = hostname.split(".");
  if (parts.length !== 4 || parts.some((part) => !/^\d{1,3}$/.test(part))) return false;
  const octets = parts.map(Number);
  if (octets.some((part) => part > 255)) return false;
  const [first, second] = octets;
  return (
    first === 0 || first === 10 || first === 127 ||
    (first === 169 && second === 254) ||
    (first === 172 && second >= 16 && second <= 31) ||
    (first === 192 && second === 168)
  );
}

function isUnsafeHost(hostname: string): boolean {
  const host = hostname.toLowerCase().replace(/\.$/, "");
  return (
    host === "localhost" || host.endsWith(".localhost") ||
    host.endsWith(".local") || host === "[::1]" ||
    /^\[(?:fc|fd|fe80:|::ffff:(?:0:)?(?:7f00:|a00:|ac1[0-9a-f]:|c0a8:|a9fe:))/i.test(host) ||
    isPrivateIpv4(host)
  );
}

function youtubeId(url: URL): string | null {
  const host = url.hostname.toLowerCase();
  if (host === "youtu.be" || host === "www.youtu.be") {
    const id = url.pathname.split("/").filter(Boolean)[0] ?? "";
    return VIDEO_ID.test(id) ? id : null;
  }
  if (host !== "youtube.com" && host !== "www.youtube.com") return null;
  const path = url.pathname;
  const id = path === "/watch"
    ? url.searchParams.get("v") ?? ""
    : path.startsWith("/embed/")
      ? path.slice(7).split("/")[0]
      : "";
  return VIDEO_ID.test(id) ? id : null;
}

export function resolveVideoUrl(value: string): ResolvedVideoUrl {
  const raw = value.trim();
  if (!raw) return invalid;

  let url: URL;
  try {
    url = new URL(raw);
  } catch {
    return invalid;
  }
  if (url.protocol !== "https:" || url.username || url.password || isUnsafeHost(url.hostname)) {
    return invalid;
  }

  const youtube = youtubeId(url);
  if (youtube) {
    return { kind: "iframe", embedUrl: `https://www.youtube-nocookie.com/embed/${youtube}` };
  }
  if (["vimeo.com", "www.vimeo.com"].includes(url.hostname.toLowerCase())) {
    const id = url.pathname.split("/").filter(Boolean)[0] ?? "";
    if (/^\d{1,20}$/.test(id)) {
      return { kind: "iframe", embedUrl: `https://player.vimeo.com/video/${id}` };
    }
  }
  if (url.hostname.toLowerCase() === "drive.google.com") {
    const match = url.pathname.match(/^\/file\/d\/([A-Za-z0-9_-]{8,128})(?:\/|$)/);
    if (match) {
      return { kind: "iframe", embedUrl: `https://drive.google.com/file/d/${match[1]}/preview` };
    }
  }
  if (/\.(?:mp4|webm)$/i.test(url.pathname)) {
    return { kind: "video", src: url.toString() };
  }
  return { kind: "external", href: url.toString() };
}
