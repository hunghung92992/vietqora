import type { ReactNode } from "react";

const SAFE_LINK = /^https:\/\//i;

function safeHref(value: string): string | null {
  try {
    const url = new URL(value);
    return url.protocol === "https:" ? url.href : null;
  } catch {
    return SAFE_LINK.test(value) ? value : null;
  }
}

function inline(text: string): ReactNode[] {
  const parts = text.split(/(https:\/\/[^\s)]+|\*\*[^*]+\*\*|`[^`]+`)/g);
  return parts.map((part, index) => {
    const href = safeHref(part);
    if (href) {
      return (
        <a key={index} href={href} target="_blank" rel="noopener noreferrer"
          className="text-primary underline underline-offset-2">
          {part}
        </a>
      );
    }
    if (part.startsWith("**") && part.endsWith("**")) {
      return <strong key={index}>{part.slice(2, -2)}</strong>;
    }
    if (part.startsWith("`") && part.endsWith("`")) {
      return <code key={index} className="rounded bg-secondary px-1">{part.slice(1, -1)}</code>;
    }
    return part;
  });
}

export function KnowledgeContent({ content }: { content: Record<string, unknown> }) {
  const heading = typeof content.heading === "string" ? content.heading : null;
  const body = typeof content.body === "string"
    ? content.body
    : typeof content.summary === "string" ? content.summary : null;
  const fields = Object.entries(content).filter(([key, value]) =>
    !["quiz", "body", "summary", "heading", "media_url", "attachment_url"].includes(key)
      && typeof value === "string"
      && value.trim(),
  );

  return (
    <div className="space-y-4 text-sm leading-6 text-foreground">
      {heading && <h3 className="text-base font-semibold">{heading}</h3>}
      {body && <div className="whitespace-pre-wrap break-words">{inline(body)}</div>}
      {fields.map(([key, value]) => (
        <div key={key}>
          <h4 className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
            {key.replaceAll("_", " ")}
          </h4>
          <p className="break-words">{inline(String(value))}</p>
        </div>
      ))}
    </div>
  );
}
