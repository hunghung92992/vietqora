import * as React from "react";
import { useNavigate } from "react-router-dom";
import { CornerDownLeft, Search } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { ModalDialog } from "@/components/ui/modal-dialog";
import {
  type NavGroupDef,
  type NavItemDef,
  normalizeVietnamese,
} from "@/lib/navigation";
import { cn } from "@/lib/utils";

interface QuickSearchDialogProps {
  open: boolean;
  onClose: () => void;
  groups: NavGroupDef[];
  simplified?: boolean;
}

export function QuickSearchDialog({
  open,
  onClose,
  groups,
  simplified = false,
}: QuickSearchDialogProps) {
  const navigate = useNavigate();
  const inputRef = React.useRef<HTMLInputElement | null>(null);
  const listRef = React.useRef<HTMLUListElement | null>(null);
  const listboxId = React.useId();

  const [query, setQuery] = React.useState("");
  const [activeIndex, setActiveIndex] = React.useState(0);

  const allItems = React.useMemo(
    () =>
      groups.flatMap((g) =>
        g.items.map((item) => ({
          ...item,
          groupLabel: g.label,
        })),
      ),
    [groups],
  );

  const filtered = React.useMemo(() => {
    const q = normalizeVietnamese(query);
    if (!q) return allItems;
    return allItems.filter((item) => {
      const haystack = normalizeVietnamese(
        `${item.label} ${item.moduleCode} ${item.groupLabel} ${item.to}`,
      );
      return haystack.includes(q);
    });
  }, [allItems, query]);

  React.useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIndex(0);
      window.requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [open]);

  React.useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  React.useEffect(() => {
    const activeEl = listRef.current?.querySelector<HTMLElement>(
      `[data-option-index="${activeIndex}"]`,
    );
    activeEl?.scrollIntoView({ block: "nearest" });
  }, [activeIndex]);

  const handleSelect = (item: NavItemDef) => {
    onClose();
    navigate(item.to);
  };

  const handleKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (filtered.length === 0) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setActiveIndex((prev) => (prev + 1) % filtered.length);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActiveIndex((prev) => (prev - 1 + filtered.length) % filtered.length);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const chosen = filtered[activeIndex];
      if (chosen) handleSelect(chosen);
    }
  };

  const activeOptionId =
    filtered.length > 0 ? `${listboxId}-opt-${activeIndex}` : undefined;

  return (
    <ModalDialog
      open={open}
      onClose={onClose}
      title="Điều hướng nhanh (Ctrl+K)"
      description={
        simplified
          ? "Tìm nhanh chức năng theo tên tiếng Việt có dấu hoặc không dấu."
          : "Tìm phân hệ theo tên tiếng Việt có dấu, không dấu hoặc mã MOD."
      }
      className="w-[min(92vw,34rem)]"
    >
      <div className="space-y-3">
        <div className="relative">
          <Search
            className="pointer-events-none absolute left-3 top-2.5 size-4 text-muted-foreground"
            aria-hidden="true"
          />
          <input
            ref={inputRef}
            type="search"
            role="combobox"
            aria-expanded="true"
            aria-controls={listboxId}
            aria-activedescendant={activeOptionId}
            aria-autocomplete="list"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder={
              simplified
                ? "Nhập tên chức năng (vd: thiết bị, kho, xét nghiệm)…"
                : "Nhập tên phân hệ (vd: audit, quan tri, iqc, 2429)…"
            }
            aria-label="Tìm kiếm phân hệ"
            className="h-9 w-full rounded-md border border-input bg-card pl-9 pr-3 text-sm text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
        </div>

        <ul
          ref={listRef}
          id={listboxId}
          role="listbox"
          aria-label="Kết quả phân hệ"
          className="max-h-72 divide-y divide-border overflow-y-auto overscroll-contain rounded-md border border-border"
        >
          {filtered.length === 0 ? (
            <li className="px-3.5 py-6 text-center text-xs text-muted-foreground">
              Không tìm thấy phân hệ phù hợp với quyền tài khoản hiện tại.
            </li>
          ) : (
            filtered.map((item, idx) => {
              const Icon = item.icon;
              const isSelected = idx === activeIndex;
              return (
                <li
                  key={item.to}
                  id={`${listboxId}-opt-${idx}`}
                  role="option"
                  aria-selected={isSelected}
                  data-option-index={idx}
                  onClick={() => handleSelect(item)}
                  onMouseEnter={() => setActiveIndex(idx)}
                  className={cn(
                    "flex cursor-pointer items-center justify-between gap-3 px-3.5 py-2.5 text-left text-sm transition-colors",
                    isSelected
                      ? "bg-accent text-accent-foreground"
                      : "bg-card text-foreground hover:bg-background",
                  )}
                >
                  <span className="flex min-w-0 items-center gap-2.5">
                    <Icon
                      className="size-4 shrink-0 text-primary"
                      aria-hidden="true"
                    />
                    <span className="min-w-0">
                      <span className="block truncate font-medium">
                        {item.label}
                      </span>
                      <span className="block truncate text-[11px] text-muted-foreground">
                        {simplified ? item.groupLabel : `${item.groupLabel} · ${item.to}`}
                      </span>
                    </span>
                  </span>
                  <span className="flex shrink-0 items-center gap-1.5">
                    {!simplified ? (
                      <Badge variant="outline" className="font-mono text-[10px]">
                        {item.moduleCode}
                      </Badge>
                    ) : null}
                    {isSelected ? (
                      <CornerDownLeft
                        className="size-3.5 text-primary"
                        aria-hidden="true"
                      />
                    ) : null}
                  </span>
                </li>
              );
            })
          )}
        </ul>
      </div>
    </ModalDialog>
  );
}
