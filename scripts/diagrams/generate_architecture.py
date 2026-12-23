#!/usr/bin/env python3
"""VIETQORA v3.0-RS — Excalidraw 3-Tier & C4 Architecture Diagram Generator.

Single-source-of-truth DATA block at the top of this file reflects the real
repository state (9 Rust crates, M00–M34 89 FORCE-RLS tables, React 19 SPA,
1-VPS Nginx/backend-internal/Monitoring/Backup stack).

Built-in geometry verifier fails closed if any text overflows its container
or any two sibling boxes overlap.

Usage:
    python3 scripts/diagrams/generate_architecture.py
"""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path
from typing import Any

# =============================================================================
# SINGLE SOURCE OF TRUTH — DATA BLOCK (reflects real VIETQORA v3.0-RS codebase)
# stroke="solid"  => implemented and verified in repo
# stroke="dashed" => external / optional / pending refactor (e.g. 5.4C)
# =============================================================================
DATA: dict[str, Any] = {
    "meta": {
        "project": "VIETQORA v3.0-RS",
        "subtitle": "Hệ thống Quản lý Chất lượng Phòng Xét nghiệm (ISO 15189 · 2429-BYT · Zero-PII · 89 bảng FORCE RLS)",
        "repo_root": "E:\\HUNG\\Newapp\\vietqora",
        "legend": [
            ("Viền liền (Solid)", "Đã triển khai trong code thật", "solid", "#1e3a8a", "#eff6ff"),
            ("Viền nét đứt (Dashed)", "Dịch vụ ngoài / Tuỳ chọn / Chờ 5.4C", "dashed", "#b45309", "#fffbeb"),
            ("Mạng cô lập (internal: true)", "Không publish port DB/S3 ra internet", "solid", "#047857", "#ecfdf5"),
        ],
    },
    # --- DIAGRAM 1: MODULE 3 TANG ---
    "tier1_frontend": {
        "title": "TẦNG 1 — FRONTEND (React 19 · Vite 7 · Tailwind · TypeScript · Clinical Compact)",
        "bg": "#eff6ff",
        "border": "#2563eb",
        "groups": [
            {
                "name": "web/src/features/* (10 phân hệ chuẩn)",
                "stroke": "solid",
                "items": [
                    "dashboard (MOD-001 Role-Adaptive)",
                    "eqa (MOD-011 4 Tab + DOCX/ZIP)",
                    "validation (MOD-002 22 chuẩn CLSI/ISO)",
                    "iso2429 (MOD-004 12 chương · 226 tiểu mục)",
                    "documents (SOP · Controlled Copy · Reindex)",
                    "lis-bridge (MOD-013 Edge Sync & Sandbox)",
                    "calendar (MOD-015 Cảnh báo 6 nguồn + SSE)",
                    "reports (MOD-016 BI 5 cụm + MR Pack)",
                    "knowledge (MOD-005..010 + Three.js 3D)",
                    "assistant (MOD-AI Drawer + SOP_RAG)",
                ],
            },
            {
                "name": "web/src/pages/* (Cổng & 6 trang cũ)",
                "stroke": "dashed",
                "items": [
                    "Login / RegisterLab / LabStatus / SuperLabs",
                    "IqcPage (MOD-003 — chờ 5.4C gom features/)",
                    "CapaPage (MOD-012 — chờ 5.4C gom features/)",
                    "CatalogsPage (MOD-003-CAT — chờ 5.4C)",
                    "EquipmentInventoryPage (MOD-014 — chờ 5.4C)",
                    "SystemAdminPage (MOD-017 — chờ 5.4C)",
                    "AuditLogsPage (MOD-018 — chờ 5.4C)",
                ],
            },
            {
                "name": "Nền tảng UI & An toàn trình duyệt",
                "stroke": "solid",
                "items": [
                    "AppShell + AlertBellMenu (SSE live)",
                    "AutoLockOverlay (30 phút không thao tác)",
                    "RightDrawer native <dialog> + ConfirmDialog",
                    "0 localStorage · 0 dangerouslySetInnerHTML",
                    "React.lazy + ErrorBoundary mọi phân hệ",
                    "RBAC 3 lớp UI (Admin / KTV / VIEWER)",
                ],
            },
        ],
    },
    "tier2_backend": {
        "title": "TẦNG 2 — BACKEND NATIVE RUST (9/9 Crates · Axum 0.8 · SQLx 0.9 · #![forbid(unsafe_code)])",
        "bg": "#f5f3ff",
        "border": "#7c3aed",
        "crates": [
            ("vietqora-api", "REST API · SSE · MCP · Auth JWKS/TOTP · RateLimit", "solid"),
            ("vietqora-domain", "TenantContext · RBAC 2 lớp · Zero-PII · ApiError", "solid"),
            ("vietqora-db", "TenantTx (SET LOCAL ROLE vietqora_api) · Audit Chain", "solid"),
            ("vietqora-calc-engine", "IQC · EQA · 22 chuẩn MOD-002 · BI · 2429 Scorer", "solid"),
            ("vietqora-storage", "S3 SigV4 2 bước (presign -> verify SHA-256 -> commit)", "solid"),
            ("vietqora-reports", "Pure-Rust ZIP/DOCX/XLSX 16 sheet · SOP PDF/DOCX RAG", "solid"),
            ("vietqora-worker", "Dedup 6 nguồn · Escalation 3 tầng · Quiet Hours · ICS", "solid"),
            ("vietqora-edge-bridge", "Static Binary Lab PC · HL7/ASTM Zero-PII Scrubber", "solid"),
            ("vietqora-lis-sim", "Giả lập máy XN ASTM/HL7 (TCP/Serial/File)", "solid"),
        ],
        "sidecar": [
            ("deploy/langbot (Sidecar IM)", "Telegram/Zalo -> MCP Read-Only (10 tools, VIEWER)", "solid"),
            ("External LLM API (Tuỳ chọn)", "Gemini / OpenAI-Compatible (tắt mặc định nếu trống)", "dashed"),
        ],
    },
    "tier3_infra": {
        "title": "TẦNG 3 — INFRA PRODUCTION 1 VPS & MONITORING (Cô lập mạng backend internal: true)",
        "bg": "#ecfdf5",
        "border": "#059669",
        "zones": [
            {
                "name": "Mạng vietqora_edge (Public Ingress)",
                "stroke": "solid",
                "items": [
                    "nginx (Điểm vào duy nhất :80/:443)",
                    "Chặn /metrics · SSE proxy · Body 2/12 MiB",
                    "vietqora-web (:8080 unprivileged SPA)",
                    "vietqora-api (:3000 non-root uid 10001)",
                ],
            },
            {
                "name": "vietqora_backend (internal: true)",
                "stroke": "solid",
                "items": [
                    "PostgreSQL 17 (M00–M34 · 89 bảng FORCE RLS)",
                    "Extensions: vector (HNSW) · pg_trgm · citext",
                    "MinIO S3 nội bộ (0 port ra host/internet)",
                    "vietqora-worker + backup.sh (02:00 AES-256)",
                ],
            },
            {
                "name": "vietqora_monitoring (127.0.0.1)",
                "stroke": "solid",
                "items": [
                    "Prometheus + Blackbox (/health 15s probe)",
                    "Alertmanager -> Telegram Bot cảnh báo sự cố",
                    "Loki + Promtail (Zero-PII log scrubbing)",
                    "Grafana (:3001 nội bộ, datasource sẵn)",
                ],
            },
            {
                "name": "Tuỳ chọn ngoài VPS (Production Cloud)",
                "stroke": "dashed",
                "items": [
                    "TLS Certbot / Cloudflare Proxy HTTPS",
                    "Off-site Cold S3 Backup Vault (30d/12m/5y)",
                    "Restore Drill 5 chiều định kỳ hàng tháng",
                ],
            },
        ],
    },
    # --- DIAGRAM 2: C4 CONTEXT + CONTAINERS + REPO TREE ---
    "c4_actors": [
        ("Quản trị & QA\n(SUPER / LAB_ADMIN / TK / QA)", "Phê duyệt, ban hành SOP,\nchốt 2429-BYT, mở Hard-Lock", "solid"),
        ("Kỹ thuật viên\n(LAB_STAFF)", "Chạy IQC/EQA, báo SKPH,\nxem SOP hiệu lực & ACK", "solid"),
        ("Đoàn Kiểm tra\n(VIEWER chỉ đọc)", "Xem minh chứng 2429-BYT,\nBản sao SOP & Trợ lý AI", "solid"),
        ("Máy XN & LIS\n(Edge Bridge)", "Đẩy kết quả QC ASTM/HL7\nđã lọc Zero-PII về API", "solid"),
        ("Kênh IM / Bot\n(Telegram / Zalo)", "LangBot Sidecar gọi MCP\nRead-Only 10 công cụ", "solid"),
        ("Nhà cung cấp LLM\n(Tuỳ chọn ngoài)", "Gemini / OpenAI-Compat\n(chỉ nhận dữ liệu Zero-PII)", "dashed"),
    ],
    "c4_containers": [
        ("Nginx Edge Gateway", "TLS/HTTP :80/:443\nSecurity Headers · SSE", "solid", "#dbeafe", "#1d4ed8"),
        ("Web SPA (React 19)", "19 MOD · 0 Placeholder\nECharts · Three.js 3D", "solid", "#eff6ff", "#2563eb"),
        ("vietqora-api (Rust)", "REST/SSE/MCP · 10 AI Tools\nRBAC 2 lớp · Zero-PII", "solid", "#ede9fe", "#7c3aed"),
        ("vietqora-worker", "Cảnh báo 6 nguồn · ICS\nBackup 02:00 AES-256", "solid", "#f3e8ff", "#6d28d9"),
        ("PostgreSQL 17 + pgvector", "89 bảng FORCE RLS\n23/23 pgTAP (518 test)", "solid", "#d1fae5", "#047857"),
        ("MinIO / Supabase S3", "Presign 2 bước SHA-256\nCô lập prefix tenant_id/", "solid", "#ecfdf5", "#059669"),
        ("Monitoring Stack", "Prometheus · Loki · Grafana\nAlertmanager -> Telegram", "solid", "#fef3c7", "#b45309"),
    ],
    "repo_tree": [
        "vietqora/",
        "├── crates/ (9 Rust crates — 0 unsafe)",
        "│   ├── vietqora-api/        (REST, SSE, MCP, Auth, 19 MOD)",
        "│   ├── vietqora-calc-engine/(IQC, EQA, 22 MOD-002, BI, 2429)",
        "│   ├── vietqora-db/         (TenantTx FORCE RLS, Audit Chain)",
        "│   ├── vietqora-domain/     (RBAC 2 lớp, Zero-PII, ApiError)",
        "│   ├── vietqora-reports/    (ZIP/DOCX/XLSX 16 sheet, SOP RAG)",
        "│   ├── vietqora-storage/    (S3 SigV4 2 bước, Magic Bytes)",
        "│   ├── vietqora-worker/     (6-source Alerts, ICS, Backup)",
        "│   ├── vietqora-edge-bridge/(PC Lab Static Binary + Scrubber)",
        "│   └── vietqora-lis-sim/    (ASTM/HL7 Simulator)",
        "├── web/src/                 (React 19 + 10 features + 6 pages cũ)",
        "├── supabase/                (M00–M34 migrations + 23 pgTAP tests)",
        "├── deploy/                  (prod/monitoring compose, nginx, scripts)",
        "├── scripts/diagrams/        (generate_architecture.py)",
        "└── docs/06-design/          (module-3-tang & c4-ngu-canh .excalidraw)",
    ],
}

# =============================================================================
# EXCALIDRAW PRIMITIVES + GEOMETRY GUARD (NO OVERLAP, NO TEXT OVERFLOW)
# =============================================================================


def stable_id(seed_text: str) -> str:
    return hashlib.sha256(seed_text.encode("utf-8")).hexdigest()[:16]


def stable_seed(seed_text: str) -> int:
    return int(hashlib.sha256(seed_text.encode("utf-8")).hexdigest()[:8], 16) % 2_000_000_000


def estimate_text_box(text: str, font_size: int) -> tuple[float, float]:
    lines = text.split("\n")
    max_chars = max((len(line) for line in lines), default=1)
    # Conservative width factor for Excalidraw Helvetica/Inter + Vietnamese diacritics
    width = max_chars * font_size * 0.56
    height = len(lines) * font_size * 1.32
    return width, height


class SceneBuilder:
    def __init__(self, name: str) -> None:
        self.name = name
        self.elements: list[dict[str, Any]] = []
        self.sibling_boxes: dict[str, list[tuple[str, float, float, float, float]]] = {}

    def _base(self, eid: str, etype: str, x: float, y: float, w: float, h: float) -> dict[str, Any]:
        return {
            "id": eid,
            "type": etype,
            "x": round(x, 1),
            "y": round(y, 1),
            "width": round(w, 1),
            "height": round(h, 1),
            "angle": 0,
            "strokeColor": "#1e293b",
            "backgroundColor": "transparent",
            "fillStyle": "solid",
            "strokeWidth": 2,
            "strokeStyle": "solid",
            "roughness": 0,
            "opacity": 100,
            "groupIds": [],
            "frameId": None,
            "roundness": {"type": 3},
            "seed": stable_seed(f"{self.name}:{eid}"),
            "version": 1,
            "versionNonce": stable_seed(f"{self.name}:{eid}:v1"),
            "isDeleted": False,
            "boundElements": [],
            "updated": 1798000000000,
            "link": None,
            "locked": False,
        }

    def add_text(
        self,
        key: str,
        x: float,
        y: float,
        w: float,
        h: float,
        text: str,
        font_size: int = 14,
        color: str = "#0f172a",
        align: str = "left",
        valign: str = "top",
        font_family: int = 2,
        container_id: str | None = None,
    ) -> str:
        est_w, est_h = estimate_text_box(text, font_size)
        if est_w > w + 6:
            raise ValueError(
                f"[{self.name}] Text width overflow in '{key}': est={est_w:.1f}px > box={w:.1f}px ({text!r})"
            )
        if est_h > h + 6:
            raise ValueError(
                f"[{self.name}] Text height overflow in '{key}': est={est_h:.1f}px > box={h:.1f}px ({text!r})"
            )
        eid = stable_id(f"{self.name}:txt:{key}")
        el = self._base(eid, "text", x, y, w, h)
        el.update(
            {
                "strokeColor": color,
                "roundness": None,
                "text": text,
                "fontSize": font_size,
                "fontFamily": font_family,
                "textAlign": align,
                "verticalAlign": valign,
                "containerId": container_id,
                "originalText": text,
                "lineHeight": 1.25,
            }
        )
        self.elements.append(el)
        return eid

    def add_rect(
        self,
        key: str,
        x: float,
        y: float,
        w: float,
        h: float,
        bg: str = "#ffffff",
        stroke: str = "#334155",
        stroke_style: str = "solid",
        stroke_width: int = 2,
        group_layer: str | None = None,
    ) -> str:
        eid = stable_id(f"{self.name}:rect:{key}")
        el = self._base(eid, "rectangle", x, y, w, h)
        el.update(
            {
                "backgroundColor": bg,
                "strokeColor": stroke,
                "strokeStyle": stroke_style,
                "strokeWidth": stroke_width,
            }
        )
        self.elements.append(el)
        if group_layer is not None:
            self.sibling_boxes.setdefault(group_layer, []).append((key, x, y, x + w, y + h))
        return eid

    def add_card(
        self,
        key: str,
        x: float,
        y: float,
        w: float,
        h: float,
        title: str,
        body: str = "",
        bg: str = "#ffffff",
        stroke: str = "#334155",
        stroke_style: str = "solid",
        title_size: int = 14,
        body_size: int = 12,
        title_color: str = "#0f172a",
        body_color: str = "#334155",
        group_layer: str | None = None,
    ) -> str:
        rid = self.add_rect(
            key, x, y, w, h, bg=bg, stroke=stroke, stroke_style=stroke_style, group_layer=group_layer
        )
        pad_x = 12
        pad_y = 10
        inner_w = w - 2 * pad_x
        if body:
            _, title_h = estimate_text_box(title, title_size)
            title_h = max(title_h, title_size * 1.35)
            self.add_text(
                f"{key}:t",
                x + pad_x,
                y + pad_y,
                inner_w,
                title_h + 4,
                title,
                font_size=title_size,
                color=title_color,
            )
            body_y = y + pad_y + title_h + 6
            body_h = h - (body_y - y) - pad_y
            self.add_text(
                f"{key}:b",
                x + pad_x,
                body_y,
                inner_w,
                body_h,
                body,
                font_size=body_size,
                color=body_color,
            )
        else:
            self.add_text(
                f"{key}:t",
                x + pad_x,
                y + pad_y,
                inner_w,
                h - 2 * pad_y,
                title,
                font_size=title_size,
                color=title_color,
                align="center",
                valign="middle",
            )
        return rid

    def add_arrow(
        self,
        key: str,
        x1: float,
        y1: float,
        x2: float,
        y2: float,
        stroke: str = "#475569",
        stroke_style: str = "solid",
        label: str = "",
    ) -> str:
        eid = stable_id(f"{self.name}:arr:{key}")
        dx, dy = x2 - x1, y2 - y1
        el = self._base(eid, "arrow", x1, y1, abs(dx), abs(dy))
        el.update(
            {
                "strokeColor": stroke,
                "strokeStyle": stroke_style,
                "strokeWidth": 2,
                "roundness": {"type": 2},
                "points": [[0, 0], [round(dx, 1), round(dy, 1)]],
                "startBinding": None,
                "endBinding": None,
                "startArrowhead": None,
                "endArrowhead": "arrow",
            }
        )
        self.elements.append(el)
        if label:
            est_w, est_h = estimate_text_box(label, 12)
            if abs(dx) < 5:
                lx = x1 + 14
                ly = (y1 + y2) / 2 - est_h / 2
                align = "left"
            else:
                lx = (x1 + x2) / 2 - est_w / 2 - 4
                ly = (y1 + y2) / 2 - est_h / 2 - 14
                align = "center"
            self.add_text(
                f"{key}:lbl",
                lx,
                ly,
                est_w + 10,
                est_h + 4,
                label,
                font_size=12,
                color=stroke,
                align=align,
            )
        return eid

    def verify_no_overlaps(self) -> None:
        for layer, boxes in self.sibling_boxes.items():
            for i in range(len(boxes)):
                k1, x1a, y1a, x2a, y2a = boxes[i]
                for j in range(i + 1, len(boxes)):
                    k2, x1b, y1b, x2b, y2b = boxes[j]
                    if x1a < x2b and x2a > x1b and y1a < y2b and y2a > y1b:
                        raise ValueError(
                            f"[{self.name}] Overlap detected in layer '{layer}': '{k1}' and '{k2}'"
                        )

    def to_excalidraw(self) -> dict[str, Any]:
        self.verify_no_overlaps()
        return {
            "type": "excalidraw",
            "version": 2,
            "source": "https://vietqora.local/scripts/diagrams/generate_architecture.py",
            "elements": self.elements,
            "appState": {
                "gridSize": 20,
                "viewBackgroundColor": "#f8fafc",
            },
            "files": {},
        }


# =============================================================================
# DIAGRAM 1: MODULE 3 TANG (docs/06-design/module-3-tang.excalidraw)
# =============================================================================


def build_module_3_tang() -> dict[str, Any]:
    s = SceneBuilder("module-3-tang")
    canvas_w = 1560

    # Header
    s.add_text(
        "hdr_title",
        40,
        24,
        canvas_w - 80,
        36,
        f"{DATA['meta']['project']} — KIẾN TRÚC MODULE 3 TẦNG (TỰ SINH TỪ CODE THẬT)",
        font_size=24,
        color="#0f172a",
    )
    s.add_text(
        "hdr_sub",
        40,
        64,
        canvas_w - 80,
        24,
        DATA["meta"]["subtitle"],
        font_size=14,
        color="#475569",
    )

    # Legend strip
    lx = 40
    for idx, (label, desc, st, border, bg) in enumerate(DATA["meta"]["legend"]):
        lw = 480
        s.add_card(
            f"legend_{idx}",
            lx,
            96,
            lw,
            50,
            f"{label}: {desc}",
            bg=bg,
            stroke=border,
            stroke_style=st,
            title_size=12,
            title_color=border,
            group_layer="legend",
        )
        lx += lw + 20

    # --- TIER 1: FRONTEND ---
    t1 = DATA["tier1_frontend"]
    t1_y, t1_h = 168, 328
    s.add_rect("tier1_bg", 40, t1_y, canvas_w - 80, t1_h, bg=t1["bg"], stroke=t1["border"], stroke_width=2)
    s.add_text("tier1_title", 58, t1_y + 12, canvas_w - 116, 26, t1["title"], font_size=16, color="#1e3a8a")
    col_w = 468
    for idx, grp in enumerate(t1["groups"]):
        gx = 58 + idx * (col_w + 20)
        body = "\n".join(f"• {item}" for item in grp["items"])
        border = "#b45309" if grp["stroke"] == "dashed" else "#1d4ed8"
        bg = "#fffbeb" if grp["stroke"] == "dashed" else "#ffffff"
        s.add_card(
            f"t1_grp_{idx}",
            gx,
            t1_y + 46,
            col_w,
            t1_h - 62,
            grp["name"],
            body=body,
            bg=bg,
            stroke=border,
            stroke_style=grp["stroke"],
            title_size=13,
            body_size=12,
            title_color=border,
            group_layer="tier1_cards",
        )

    # Arrow T1 -> T2
    s.add_arrow(
        "arr_t1_t2",
        canvas_w / 2,
        t1_y + t1_h + 4,
        canvas_w / 2,
        t1_y + t1_h + 46,
        stroke="#1d4ed8",
        label="HTTPS JSON / SSE (Bearer + Cookie HttpOnly · Zero-PII)",
    )

    # --- TIER 2: BACKEND (9 CRATES + SIDECARS) ---
    t2 = DATA["tier2_backend"]
    t2_y, t2_h = 548, 376
    s.add_rect("tier2_bg", 40, t2_y, canvas_w - 80, t2_h, bg=t2["bg"], stroke=t2["border"], stroke_width=2)
    s.add_text("tier2_title", 58, t2_y + 12, canvas_w - 116, 26, t2["title"], font_size=16, color="#5b21b6")

    crate_w, crate_h = 468, 72
    for idx, (cname, cdesc, st) in enumerate(t2["crates"]):
        row, col = divmod(idx, 3)
        cx = 58 + col * (crate_w + 20)
        cy = t2_y + 48 + row * (crate_h + 12)
        s.add_card(
            f"crate_{idx}",
            cx,
            cy,
            crate_w,
            crate_h,
            cname,
            body=cdesc,
            bg="#ffffff",
            stroke="#6d28d9",
            stroke_style=st,
            title_size=13,
            body_size=11,
            title_color="#5b21b6",
            group_layer="tier2_crates",
        )

    side_y = t2_y + 300
    side_w = 712
    for idx, (sname, sdesc, st) in enumerate(t2["sidecar"]):
        sx = 58 + idx * (side_w + 20)
        border = "#b45309" if st == "dashed" else "#0f766e"
        bg = "#fffbeb" if st == "dashed" else "#f0fdfa"
        s.add_card(
            f"sidecar_{idx}",
            sx,
            side_y,
            side_w,
            60,
            sname,
            body=sdesc,
            bg=bg,
            stroke=border,
            stroke_style=st,
            title_size=13,
            body_size=11,
            title_color=border,
            group_layer="tier2_sidecar",
        )

    # Arrow T2 -> T3
    s.add_arrow(
        "arr_t2_t3",
        canvas_w / 2,
        t2_y + t2_h + 4,
        canvas_w / 2,
        t2_y + t2_h + 46,
        stroke="#047857",
        label="Mạng vietqora_backend (internal: true) · SQLx TenantTx FORCE RLS · S3 SigV4",
    )

    # --- TIER 3: INFRA 1 VPS + MONITORING ---
    t3 = DATA["tier3_infra"]
    t3_y, t3_h = 976, 250
    s.add_rect("tier3_bg", 40, t3_y, canvas_w - 80, t3_h, bg=t3["bg"], stroke=t3["border"], stroke_width=2)
    s.add_text("tier3_title", 58, t3_y + 12, canvas_w - 116, 26, t3["title"], font_size=16, color="#065f46")

    z_w = 346
    for idx, zone in enumerate(t3["zones"]):
        zx = 58 + idx * (z_w + 20)
        body = "\n".join(f"• {item}" for item in zone["items"])
        border = "#b45309" if zone["stroke"] == "dashed" else "#047857"
        bg = "#fffbeb" if zone["stroke"] == "dashed" else "#ffffff"
        s.add_card(
            f"t3_zone_{idx}",
            zx,
            t3_y + 46,
            z_w,
            t3_h - 62,
            zone["name"],
            body=body,
            bg=bg,
            stroke=border,
            stroke_style=zone["stroke"],
            title_size=12,
            body_size=11,
            title_color=border,
            group_layer="tier3_zones",
        )

    return s.to_excalidraw()


# =============================================================================
# DIAGRAM 2: C4 CONTEXT (L1) + CONTAINERS (L2) + REAL REPO TREE
# =============================================================================


def build_c4_ngu_canh() -> dict[str, Any]:
    s = SceneBuilder("c4-ngu-canh")
    canvas_w = 1560

    s.add_text(
        "c4_hdr",
        40,
        24,
        canvas_w - 80,
        36,
        f"{DATA['meta']['project']} — SƠ ĐỒ C4 (MỨC 1 NGỮ CẢNH · MỨC 2 CONTAINER) & CÂY THƯ MỤC",
        font_size=22,
        color="#0f172a",
    )
    s.add_text(
        "c4_sub",
        40,
        62,
        canvas_w - 80,
        24,
        "Viền liền = triển khai thật trong repo · Viền nét đứt = dịch vụ ngoài / tuỳ chọn cấu hình",
        font_size=13,
        color="#475569",
    )

    # Row 1: C4 Level 1 Actors (6 cards across)
    s.add_text("c4_l1_lbl", 40, 100, 600, 24, "C4 MỨC 1 — TÁC NHÂN & HỆ THỐNG BÊN NGOÀI", font_size=15, color="#1e3a8a")
    actor_w = 234
    actor_y = 132
    for idx, (aname, adesc, st) in enumerate(DATA["c4_actors"]):
        ax = 40 + idx * (actor_w + 15)
        border = "#b45309" if st == "dashed" else "#1d4ed8"
        bg = "#fffbeb" if st == "dashed" else "#eff6ff"
        s.add_card(
            f"actor_{idx}",
            ax,
            actor_y,
            actor_w,
            108,
            aname,
            body=adesc,
            bg=bg,
            stroke=border,
            stroke_style=st,
            title_size=12,
            body_size=11,
            title_color=border,
            group_layer="c4_actors",
        )
        s.add_arrow(
            f"arr_actor_{idx}",
            ax + actor_w / 2,
            actor_y + 110,
            ax + actor_w / 2,
            actor_y + 156,
            stroke=border,
            stroke_style=st,
        )

    # Row 2: C4 Level 2 Containers inside VIETQORA 1-VPS boundary
    c2_y, c2_h = 296, 260
    s.add_rect("c4_boundary", 40, c2_y, canvas_w - 80, c2_h, bg="#f8fafc", stroke="#334155", stroke_width=2)
    s.add_text(
        "c4_l2_lbl",
        58,
        c2_y + 12,
        1000,
        24,
        "C4 MỨC 2 — RANH GIỚI HỆ THỐNG VIETQORA (1 VPS · Nginx Edge + Backend Cô Lập + Monitoring)",
        font_size=15,
        color="#0f172a",
    )

    # Top row inside boundary: Nginx -> Web SPA -> API -> Worker (4 cards)
    top_containers = DATA["c4_containers"][:4]
    cw = 346
    for idx, (name, desc, st, bg, border) in enumerate(top_containers):
        cx = 58 + idx * (cw + 20)
        cy = c2_y + 46
        s.add_card(
            f"cont_top_{idx}",
            cx,
            cy,
            cw,
            84,
            name,
            body=desc,
            bg=bg,
            stroke=border,
            stroke_style=st,
            title_size=13,
            body_size=11,
            title_color=border,
            group_layer="c4_cont_top",
        )
        if idx < 3:
            s.add_arrow(f"arr_top_{idx}", cx + cw + 2, cy + 42, cx + cw + 18, cy + 42, stroke="#475569")

    # Bottom row inside boundary: Postgres -> MinIO -> Monitoring (3 cards)
    bot_containers = DATA["c4_containers"][4:]
    bw = 468
    for idx, (name, desc, st, bg, border) in enumerate(bot_containers):
        bx = 58 + idx * (bw + 20)
        by = c2_y + 154
        s.add_card(
            f"cont_bot_{idx}",
            bx,
            by,
            bw,
            84,
            name,
            body=desc,
            bg=bg,
            stroke=border,
            stroke_style=st,
            title_size=13,
            body_size=11,
            title_color=border,
            group_layer="c4_cont_bot",
        )

    # Row 3: Actual Repository Directory Tree
    tree_y, tree_h = 584, 344
    tree_text = "\n".join(DATA["repo_tree"])
    s.add_rect("tree_box", 40, tree_y, canvas_w - 80, tree_h, bg="#0f172a", stroke="#334155", stroke_width=2)
    s.add_text(
        "tree_hdr",
        60,
        tree_y + 12,
        canvas_w - 120,
        24,
        "CÂY THƯ MỤC THỰC TẾ TRONG REPOSITORY (E:\\HUNG\\Newapp\\vietqora)",
        font_size=15,
        color="#38bdf8",
    )
    s.add_text(
        "tree_body",
        60,
        tree_y + 44,
        canvas_w - 120,
        tree_h - 56,
        tree_text,
        font_size=13,
        color="#e2e8f0",
        font_family=3,  # Monospace
    )

    return s.to_excalidraw()


def build_readme() -> str:
    return """# VIETQORA `v3.0-RS` — Sơ đồ Kiến trúc 3 Tầng & C4 (`docs/06-design/`)

Bộ sơ đồ Excalidraw trong thư mục này được **sinh tự động từ code thật** qua script [generate_architecture.py](../../scripts/diagrams/generate_architecture.py) (khối `DATA` duy nhất ở đầu tệp, kèm bộ kiểm tra hình học tự động chặn tràn chữ và đè hộp).

## 1. Danh sách sơ đồ
- **`module-3-tang.excalidraw`** — Kiến trúc 3 tầng:
  - **Tầng 1 (Frontend):** React 19 SPA (`10` phân hệ chuẩn `web/src/features/*` + `6` màn hình cũ chờ gói `5.4C` gom đồng nhất + nền tảng `AppShell`/`AutoLock`/`RBAC 3 lớp`).
  - **Tầng 2 (Backend):** Đủ `9/9` Rust crates (`#![forbid(unsafe_code)]`, `vietqora-api`, `calc-engine`, `db`, `domain`, `storage`, `reports`, `worker`, `edge-bridge`, `lis-sim`) + Sidecar `LangBot` MCP Read-Only.
  - **Tầng 3 (Infra 1 VPS):** Nginx Edge Gateway → mạng `vietqora_backend` (`internal: true`, không publish port PostgreSQL 17 / MinIO S3) + Monitoring (`Prometheus`, `Blackbox`, `Alertmanager -> Telegram`, `Loki/Promtail Zero-PII`, `Grafana`) + Backup 02:00 AES-256.
- **`c4-ngu-canh.excalidraw`** — Sơ đồ C4 Mức 1 (6 tác nhân/hệ thống ngoài), C4 Mức 2 (7 container trong ranh giới 1 VPS) và cây thư mục thực tế của repo.

## 2. Quy ước hiển thị
- **Viền liền (`solid`)**: Thành phần đã triển khai và kiểm chứng trong codebase.
- **Viền nét đứt (`dashed`)**: Thành phần bên ngoài/tuỳ chọn (LLM API, TLS Cloudflare/Certbot, Cold S3 ngoài VPS) hoặc hạng mục dự kiến dọn trong `5.4C`.

## 3. Cách mở & tái sinh
- Mở trực tiếp bằng [excalidraw.com](https://excalidraw.com) (`Open`) hoặc extension **Excalidraw** trong VS Code.
- Khi thay đổi cấu trúc module/infra, chỉ cần cập nhật khối `DATA` ở đầu script và chạy:
  ```bash
  python3 scripts/diagrams/generate_architecture.py
  ```
"""


def main() -> int:
    repo_root = Path(__file__).resolve().parents[2]
    out_dir = repo_root / "docs" / "06-design"
    out_dir.mkdir(parents=True, exist_ok=True)

    m3 = build_module_3_tang()
    c4 = build_c4_ngu_canh()

    (out_dir / "module-3-tang.excalidraw").write_text(
        json.dumps(m3, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    (out_dir / "c4-ngu-canh.excalidraw").write_text(
        json.dumps(c4, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    (out_dir / "README.md").write_text(build_readme(), encoding="utf-8")

    print(
        f"GENERATED_OK: module-3-tang.excalidraw ({len(m3['elements'])} elements), "
        f"c4-ngu-canh.excalidraw ({len(c4['elements'])} elements), README.md"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
