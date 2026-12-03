import type {
  Activate2faResponse,
  AdminUserDto,
  AuditLogsFilter,
  AuditLogsListResponse,
  AuthenticatedLoginData,
  CommitUploadRequest,
  CommitUploadResponse,
  CreateEquipmentRequest,
  CreateInventoryItemRequest,
  CreateInventoryLotRequest,
  CreateLabUserRequest,
  CreateMaintenanceLogRequest,
  CreateStockTransactionRequest,
  CreateStockTransactionResponse,
  CreateSuperLabRequest,
  CreateSuperLabResponse,
  DownloadUrlResponse,
  EquipmentDto,
  EquipmentListResponse,
  ErrorCode,
  EvidenceFilesListResponse,
  ExitLabResponse,
  HealthResponse,
  InventoryItemDto,
  InventoryLotDto,
  InventorySummaryDto,
  LabSettingsResponse,
  LabStatusSummary,
  LockStateResponse,
  LoginResponseData,
  MaintenanceLogDto,
  MaintenanceLogsListResponse,
  MeResponse,
  PresignUploadRequest,
  PresignUploadResponse,
  PushToQcLotRequest,
  PushToQcLotResponse,
  RegisterLabRequest,
  RegisterLabResponse,
  Setup2faResponse,
  StockTransactionsListResponse,
  SuperLabItem,
  SuperLabsListResponse,
  SwitchLabResponse,
  UpdateEquipmentRequest,
  UpdateInventoryItemRequest,
  UpdateInventoryLotRequest,
  UpdateLabSettingsRequest,
  UpdateLabStatusRequest,
  UpdateLabUserRequest,
  UsersListResponse,
  VerifyAuditChainResponse,
} from "@/lib/types";

export interface ProblemDetails {
  type?: string;
  title?: string;
  status: number;
  detail: string;
  code: ErrorCode | string;
  trace_id?: string;
  errors?: Record<string, unknown> | unknown;
}

export class ApiError extends Error {
  public readonly status: number;
  public readonly code: ErrorCode | string;
  public readonly title: string;
  public readonly detail: string;
  public readonly typeUri?: string;
  public readonly traceId?: string;
  public readonly errors?: unknown;

  constructor(problem: ProblemDetails) {
    super(problem.detail || problem.title || `HTTP ${problem.status}`);
    this.name = "ApiError";
    this.status = problem.status;
    this.code = problem.code;
    this.title = problem.title ?? String(problem.code);
    this.detail = problem.detail;
    this.typeUri = problem.type;
    this.traceId = problem.trace_id;
    this.errors = problem.errors;
  }

  get retryAfterSeconds(): number | null {
    if (
      this.errors &&
      typeof this.errors === "object" &&
      "retry_after_seconds" in this.errors
    ) {
      const val = (this.errors as { retry_after_seconds?: unknown })
        .retry_after_seconds;
      if (typeof val === "number" && Number.isFinite(val) && val > 0) {
        return Math.ceil(val);
      }
    }
    return null;
  }

  get labStatusPayload(): {
    lab_status?: string;
    lab_code?: string;
    tenant_code?: string;
    tenant_name?: string;
    rejection_reason?: string | null;
  } | null {
    if (this.errors && typeof this.errors === "object" && "lab_status" in this.errors) {
      return this.errors as {
        lab_status?: string;
        lab_code?: string;
        tenant_code?: string;
        tenant_name?: string;
        rejection_reason?: string | null;
      };
    }
    return null;
  }
}

export interface ApiResponse<T> {
  success: boolean;
  data: T;
  meta?: Record<string, unknown>;
}

const API_BASE_URL = (
  import.meta.env.VITE_API_BASE_URL?.trim() || "/api/v1"
).replace(/\/+$/, "");

const SUPER_SESSION_STORAGE_KEY = "vietqora_super_session_id";
const LAB_STATUS_CACHE_KEY = "vietqora_lab_status_hint";

// Token chỉ giữ trong bộ nhớ tiến trình (không lưu localStorage để chống XSS đánh cắp JWT).
// Phiên đăng nhập bền vững giữa các lần tải lại dựa vào HttpOnly SameSite=Strict cookie của vietqora-api.
let inMemoryAccessToken: string | null = null;

export function setInMemoryAccessToken(token: string | null): void {
  inMemoryAccessToken = token;
}

export function getSuperSessionId(): string | null {
  try {
    return window.sessionStorage.getItem(SUPER_SESSION_STORAGE_KEY);
  } catch {
    return null;
  }
}

export function setSuperSessionId(sessionId: string | null): void {
  try {
    if (sessionId) {
      window.sessionStorage.setItem(SUPER_SESSION_STORAGE_KEY, sessionId);
    } else {
      window.sessionStorage.removeItem(SUPER_SESSION_STORAGE_KEY);
    }
  } catch {
    // Bỏ qua nếu sessionStorage bị hạn chế
  }
}

export function saveLabStatusHint(info: {
  code?: string;
  name?: string;
  status?: string;
  lab_code?: string;
  rejection_reason?: string | null;
} | null): void {
  try {
    if (info) {
      window.sessionStorage.setItem(LAB_STATUS_CACHE_KEY, JSON.stringify(info));
    } else {
      window.sessionStorage.removeItem(LAB_STATUS_CACHE_KEY);
    }
  } catch {
    // Ignore storage restriction
  }
}

export function readLabStatusHint(): {
  code?: string;
  name?: string;
  status?: string;
  lab_code?: string;
  rejection_reason?: string | null;
} | null {
  try {
    const raw = window.sessionStorage.getItem(LAB_STATUS_CACHE_KEY);
    if (!raw) return null;
    return JSON.parse(raw) as {
      code?: string;
      name?: string;
      status?: string;
      lab_code?: string;
      rejection_reason?: string | null;
    };
  } catch {
    return null;
  }
}

export type GlobalAuthEvent =
  | { type: "UNAUTHORIZED"; detail: string }
  | { type: "SESSION_LOCKED" }
  | {
      type: "LAB_NOT_ACTIVE";
      payload: {
        lab_status?: string;
        lab_code?: string;
        tenant_code?: string;
        tenant_name?: string;
        rejection_reason?: string | null;
      } | null;
    };

type GlobalAuthEventListener = (event: GlobalAuthEvent) => void;
const authEventListeners = new Set<GlobalAuthEventListener>();

export function subscribeAuthEvents(listener: GlobalAuthEventListener): () => void {
  authEventListeners.add(listener);
  return () => {
    authEventListeners.delete(listener);
  };
}

function emitAuthEvent(event: GlobalAuthEvent): void {
  for (const listener of authEventListeners) {
    listener(event);
  }
}

function buildUrl(path: string, useRootPath = false): string {
  const normalizedPath = path.startsWith("/") ? path : `/${path}`;
  if (useRootPath) {
    if (/^https?:\/\//i.test(API_BASE_URL)) {
      return new URL(normalizedPath, API_BASE_URL).toString();
    }
    return normalizedPath;
  }
  return `${API_BASE_URL}${normalizedPath}`;
}

export interface RequestOptions extends Omit<RequestInit, "body"> {
  body?: unknown;
  useRootPath?: boolean;
  skipAuth?: boolean;
  /** Bỏ qua đính kèm header X-Super-Session-Id (dùng cho logout/lock/unlock/exit-lab/2fa). */
  skipSuperSession?: boolean;
  /** Không phát sự kiện điều hướng toàn cục (ví dụ khi kiểm tra phiên ban đầu tại /login). */
  suppressGlobalAuthEvents?: boolean;
}

function mapStatusToCode(status: number): ErrorCode {
  switch (status) {
    case 400:
      return "BAD_REQUEST";
    case 401:
      return "UNAUTHORIZED";
    case 403:
      return "FORBIDDEN";
    case 404:
      return "NOT_FOUND";
    case 409:
      return "CONFLICT";
    case 422:
      return "VALIDATION_FAILED";
    case 423:
      return "SESSION_LOCKED";
    case 429:
      return "ACCOUNT_LOCKED";
    case 503:
      return "DATABASE_UNAVAILABLE";
    default:
      return "INTERNAL";
  }
}

export async function rawApiRequest<T>(
  path: string,
  options: RequestOptions = {},
): Promise<T> {
  const {
    body,
    useRootPath = false,
    skipAuth = false,
    skipSuperSession = false,
    suppressGlobalAuthEvents = false,
    headers,
    ...rest
  } = options;

  const finalHeaders = new Headers(headers);
  if (!finalHeaders.has("Accept")) {
    finalHeaders.set("Accept", "application/json, application/problem+json");
  }
  if (body !== undefined && !finalHeaders.has("Content-Type")) {
    finalHeaders.set("Content-Type", "application/json");
  }

  if (!skipAuth) {
    if (inMemoryAccessToken && !finalHeaders.has("Authorization")) {
      finalHeaders.set("Authorization", `Bearer ${inMemoryAccessToken}`);
    }
    if (!skipSuperSession) {
      const superSid = getSuperSessionId();
      if (superSid && !finalHeaders.has("X-Super-Session-Id")) {
        finalHeaders.set("X-Super-Session-Id", superSid);
      }
    }
  }

  const url = buildUrl(path, useRootPath);

  let response: Response;
  try {
    response = await fetch(url, {
      ...rest,
      credentials: "include",
      headers: finalHeaders,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
  } catch (err) {
    throw new ApiError({
      status: 0,
      code: "NETWORK_ERROR",
      title: "NETWORK_ERROR",
      detail:
        err instanceof Error
          ? `Không thể kết nối tới máy chủ API (${err.message}).`
          : "Không thể kết nối tới máy chủ API.",
    });
  }

  const contentType = response.headers.get("content-type") ?? "";
  const isJson =
    contentType.includes("application/json") ||
    contentType.includes("application/problem+json");

  let parsedBody: unknown = null;
  if (response.status !== 204) {
    try {
      parsedBody = isJson ? await response.json() : await response.text();
    } catch {
      parsedBody = null;
    }
  }

  if (!response.ok) {
    let apiError: ApiError;
    if (parsedBody && typeof parsedBody === "object" && "detail" in parsedBody) {
      const problem = parsedBody as Partial<ProblemDetails>;
      apiError = new ApiError({
        status: problem.status ?? response.status,
        code: problem.code ?? mapStatusToCode(response.status),
        title: problem.title ?? response.statusText,
        detail: problem.detail ?? response.statusText,
        type: problem.type,
        trace_id: problem.trace_id,
        errors: problem.errors,
      });
    } else {
      const fallbackDetail =
        typeof parsedBody === "string" && parsedBody.trim().length > 0
          ? parsedBody.trim()
          : `Yêu cầu thất bại với mã HTTP ${response.status}.`;
      apiError = new ApiError({
        status: response.status,
        code: mapStatusToCode(response.status),
        title: response.statusText || "API_ERROR",
        detail: fallbackDetail,
      });
    }

    if (!suppressGlobalAuthEvents) {
      if (apiError.status === 423 && apiError.code === "SESSION_LOCKED") {
        emitAuthEvent({ type: "SESSION_LOCKED" });
      } else if (apiError.status === 403 && apiError.code === "LAB_NOT_ACTIVE") {
        const labPayload = apiError.labStatusPayload;
        if (labPayload) {
          saveLabStatusHint({
            code: labPayload.tenant_code,
            name: labPayload.tenant_name,
            status: labPayload.lab_status,
            lab_code: labPayload.lab_code,
            rejection_reason: labPayload.rejection_reason,
          });
        }
        emitAuthEvent({ type: "LAB_NOT_ACTIVE", payload: labPayload });
      } else if (
        apiError.status === 401 &&
        apiError.code === "UNAUTHORIZED"
      ) {
        setInMemoryAccessToken(null);
        emitAuthEvent({ type: "UNAUTHORIZED", detail: apiError.detail });
      } else if (
        apiError.status === 403 &&
        apiError.code === "ACCOUNT_DISABLED"
      ) {
        setInMemoryAccessToken(null);
        emitAuthEvent({ type: "UNAUTHORIZED", detail: apiError.detail });
      }
    }

    throw apiError;
  }

  return parsedBody as T;
}

export async function apiRequest<T>(
  path: string,
  options: RequestOptions = {},
): Promise<T> {
  const payload = await rawApiRequest<ApiResponse<T> | T>(path, options);
  if (
    payload !== null &&
    typeof payload === "object" &&
    "success" in payload &&
    "data" in payload
  ) {
    return (payload as ApiResponse<T>).data;
  }
  return payload as T;
}

function toQuery(
  params: Record<string, string | number | boolean | undefined | null>,
): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== null && value !== "") {
      search.set(key, String(value));
    }
  }
  const qs = search.toString();
  return qs ? `?${qs}` : "";
}

export const apiClient = {
  // System health
  getHealth: () =>
    rawApiRequest<HealthResponse>("/health", {
      method: "GET",
      useRootPath: true,
      skipAuth: true,
      suppressGlobalAuthEvents: true,
    }),

  // Trang 00 — Supabase Auth Hybrid
  login: (body: { identifier: string; password: string; tenant_code?: string }) =>
    apiRequest<LoginResponseData>("/auth/login", {
      method: "POST",
      body,
      skipAuth: true,
      suppressGlobalAuthEvents: true,
    }),

  verify2faLogin: (body: { mfa_challenge_token: string; totp_code: string }) =>
    apiRequest<AuthenticatedLoginData>("/auth/2fa/verify", {
      method: "POST",
      body,
      skipAuth: true,
      suppressGlobalAuthEvents: true,
    }),

  setup2fa: () =>
    apiRequest<Setup2faResponse>("/auth/2fa/setup", {
      method: "POST",
      skipSuperSession: true,
    }),

  activate2fa: (totpCode: string) =>
    apiRequest<Activate2faResponse>("/auth/2fa/verify", {
      method: "POST",
      body: { totp_code: totpCode },
      skipSuperSession: true,
    }),

  lockSession: () =>
    apiRequest<LockStateResponse>("/auth/lock", {
      method: "POST",
      skipSuperSession: true,
      suppressGlobalAuthEvents: true,
    }),

  unlockSession: (password: string) =>
    apiRequest<LockStateResponse>("/auth/unlock", {
      method: "POST",
      body: { password },
      skipSuperSession: true,
      suppressGlobalAuthEvents: true,
    }),

  logout: () =>
    apiRequest<{ logged_out: boolean }>("/auth/logout", {
      method: "POST",
      skipSuperSession: true,
      suppressGlobalAuthEvents: true,
    }),

  getMe: (suppressGlobalAuthEvents = false, skipSuperSession = false) =>
    apiRequest<MeResponse>("/me", {
      method: "GET",
      skipSuperSession,
      suppressGlobalAuthEvents,
    }),

  registerLab: (body: RegisterLabRequest) =>
    apiRequest<RegisterLabResponse>("/auth/register-lab", {
      method: "POST",
      body,
      skipAuth: true,
      suppressGlobalAuthEvents: true,
    }),

  getLabStatus: (code?: string) =>
    apiRequest<LabStatusSummary>(
      `/auth/lab-status${toQuery({ code: code?.trim() || undefined })}`,
      {
        method: "GET",
        skipAuth: Boolean(code?.trim()),
        suppressGlobalAuthEvents: true,
      },
    ),

  // Super Admin (/super/labs & Super Lab Switcher)
  listSuperLabs: (params: { status?: string; q?: string } = {}) =>
    apiRequest<SuperLabsListResponse>(
      `/super/labs${toQuery({ status: params.status, q: params.q })}`,
    ),

  createSuperLab: (body: CreateSuperLabRequest) =>
    apiRequest<CreateSuperLabResponse>("/super/labs", {
      method: "POST",
      body,
    }),

  updateSuperLabStatus: (labId: string, body: UpdateLabStatusRequest) =>
    apiRequest<SuperLabItem>(`/super/labs/${encodeURIComponent(labId)}/status`, {
      method: "PATCH",
      body,
    }),

  switchLab: (body: { target_tenant_id: string; reason: string }) =>
    apiRequest<SwitchLabResponse>("/super/switch-lab", {
      method: "POST",
      body,
    }),

  exitLab: (sessionId?: string) =>
    apiRequest<ExitLabResponse>("/super/exit-lab", {
      method: "POST",
      body: sessionId ? { session_id: sessionId } : {},
      skipSuperSession: true,
    }),

  // MOD-017 — System Admin (Users & Lab Settings)
  listLabUsers: () => apiRequest<UsersListResponse>("/system-admin/users"),

  createLabUser: (body: CreateLabUserRequest) =>
    apiRequest<AdminUserDto>("/system-admin/users", {
      method: "POST",
      body,
    }),

  updateLabUser: (userId: string, body: UpdateLabUserRequest) =>
    apiRequest<AdminUserDto>(`/system-admin/users/${encodeURIComponent(userId)}`, {
      method: "PATCH",
      body,
    }),

  getLabSettings: () => apiRequest<LabSettingsResponse>("/system-admin/lab-settings"),

  updateLabSettings: (body: UpdateLabSettingsRequest) =>
    apiRequest<LabSettingsResponse>("/system-admin/lab-settings", {
      method: "PATCH",
      body,
    }),

  // Storage 2-step upload (Presign -> Direct S3 PUT -> Commit SHA-256)
  listCommittedFiles: (ownerModule: string, ownerId: string) =>
    apiRequest<EvidenceFilesListResponse>(
      `/files${toQuery({ owner_module: ownerModule, owner_id: ownerId })}`,
    ),

  presignFileUpload: (body: PresignUploadRequest) =>
    apiRequest<PresignUploadResponse>("/files/presign", {
      method: "POST",
      body,
    }),

  commitFileUpload: (body: CommitUploadRequest) =>
    apiRequest<CommitUploadResponse>("/files/commit", {
      method: "POST",
      body,
    }),

  getFileDownloadUrl: (fileId: string) =>
    apiRequest<DownloadUrlResponse>(`/files/${encodeURIComponent(fileId)}/download-url`),

  // MOD-014 — Thiết bị LIS & Nhật ký Bảo trì / Hiệu chuẩn / Downtime
  listEquipment: (
    params: { group_type?: string; status?: string; department?: string; q?: string } = {},
  ) =>
    apiRequest<EquipmentListResponse>(
      `/equipment${toQuery({
        group_type: params.group_type,
        status: params.status,
        department: params.department,
        q: params.q,
      })}`,
    ),

  createEquipment: (body: CreateEquipmentRequest) =>
    apiRequest<EquipmentDto>("/equipment", {
      method: "POST",
      body,
    }),

  updateEquipment: (equipmentId: string, body: UpdateEquipmentRequest) =>
    apiRequest<EquipmentDto>(`/equipment/${encodeURIComponent(equipmentId)}`, {
      method: "PATCH",
      body,
    }),

  listMaintenanceLogs: (equipmentId: string) =>
    apiRequest<MaintenanceLogsListResponse>(
      `/equipment/${encodeURIComponent(equipmentId)}/maintenance-logs`,
    ),

  createMaintenanceLog: (equipmentId: string, body: CreateMaintenanceLogRequest) =>
    apiRequest<MaintenanceLogDto>(
      `/equipment/${encodeURIComponent(equipmentId)}/maintenance-logs`,
      {
        method: "POST",
        body,
      },
    ),

  // MOD-014 — Kho Vật tư & Hóa chất FEFO 2429-BYT
  getInventorySummary: () => apiRequest<InventorySummaryDto>("/inventory/summary"),

  listInventoryItems: (
    params: {
      category?: string;
      is_iqc_material?: boolean;
      is_active?: boolean;
      low_stock_only?: boolean;
      q?: string;
    } = {},
  ) =>
    apiRequest<InventoryItemDto[]>(
      `/inventory/items${toQuery({
        category: params.category,
        is_iqc_material: params.is_iqc_material,
        is_active: params.is_active,
        low_stock_only: params.low_stock_only,
        q: params.q,
      })}`,
    ),

  createInventoryItem: (body: CreateInventoryItemRequest) =>
    apiRequest<InventoryItemDto>("/inventory/items", {
      method: "POST",
      body,
    }),

  updateInventoryItem: (itemId: string, body: UpdateInventoryItemRequest) =>
    apiRequest<InventoryItemDto>(`/inventory/items/${encodeURIComponent(itemId)}`, {
      method: "PATCH",
      body,
    }),

  listInventoryLots: (
    params: {
      item_id?: string;
      qc_status?: string;
      fefo_only?: boolean;
      expiry_state?: string;
      include_empty?: boolean;
      q?: string;
    } = {},
  ) =>
    apiRequest<InventoryLotDto[]>(
      `/inventory/lots${toQuery({
        item_id: params.item_id,
        qc_status: params.qc_status,
        fefo_only: params.fefo_only,
        expiry_state: params.expiry_state,
        include_empty: params.include_empty,
        q: params.q,
      })}`,
    ),

  createInventoryLot: (body: CreateInventoryLotRequest) =>
    apiRequest<InventoryLotDto>("/inventory/lots", {
      method: "POST",
      body,
    }),

  updateInventoryLot: (lotId: string, body: UpdateInventoryLotRequest) =>
    apiRequest<InventoryLotDto>(`/inventory/lots/${encodeURIComponent(lotId)}`, {
      method: "PATCH",
      body,
    }),

  pushLotToQcLot: (lotId: string, body: PushToQcLotRequest) =>
    apiRequest<PushToQcLotResponse>(
      `/inventory/lots/${encodeURIComponent(lotId)}/push-to-qc-lot`,
      {
        method: "POST",
        body,
      },
    ),

  listStockTransactions: (
    params: {
      lot_id?: string;
      item_id?: string;
      tx_type?: string;
      from?: string;
      to?: string;
      sort?: "asc" | "desc";
      page?: number;
      per_page?: number;
    } = {},
  ) =>
    apiRequest<StockTransactionsListResponse>(
      `/inventory/transactions${toQuery({
        lot_id: params.lot_id,
        item_id: params.item_id,
        tx_type: params.tx_type,
        from: params.from,
        to: params.to,
        sort: params.sort,
        page: params.page,
        per_page: params.per_page,
      })}`,
    ),

  createStockTransaction: (body: CreateStockTransactionRequest) =>
    apiRequest<CreateStockTransactionResponse>("/inventory/transactions", {
      method: "POST",
      body,
    }),

  // MOD-018 — Immutable Audit Logs & SHA-256 Hash Chain
  listAuditLogs: (filter: AuditLogsFilter = {}) =>
    apiRequest<AuditLogsListResponse>(
      `/audit-logs${toQuery({
        module_code: filter.module_code,
        action: filter.action,
        is_high_risk: filter.is_high_risk,
        actor_id: filter.actor_id,
        from: filter.from,
        to: filter.to,
        page: filter.page,
        per_page: filter.per_page,
      })}`,
    ),

  verifyAuditChain: () =>
    apiRequest<VerifyAuditChainResponse>("/audit-logs/verify-chain", {
      method: "POST",
    }),
};
