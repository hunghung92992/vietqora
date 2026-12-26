import type { SiteSettings } from "@/lib/site-compliance";
import type {
  Activate2faResponse,
  AdminUserDto,
  AliquotBatchDetailResponse,
  AliquotTubeDto,
  ApproveQualitativeRequest,
  AuditLogsFilter,
  AuditLogsListResponse,
  AuthenticatedLoginData,
  CapaActionDto,
  CapaAssigneeOptionDto,
  CapaIncidentDetailDto,
  CapaIncidentsListResponse,
  CapaSummaryDto,
  CloneQcLotRequest,
  CloneQcLotResponse,
  CommitUploadRequest,
  CommitUploadResponse,
  ControlLimitDto,
  ControlLimitsListResponse,
  CreateAliquotBatchRequest,
  CreateCapaActionRequest,
  CreateCapaIncidentRequest,
  CreateControlLimitRequest,
  CreateEquipmentRequest,
  CreateInventoryItemRequest,
  CreateInventoryLotRequest,
  CreateIqcChainRequest,
  CreateIqcScheduleRequest,
  CreateLabUserRequest,
  CreateLisMapRequest,
  CreateMaintenanceLogRequest,
  CreateQcLotRequest,
  CreateQualitativeRequest,
  CreateStepTargetRequest,
  CreateStockTransactionRequest,
  CreateStockTransactionResponse,
  CreateSuperLabRequest,
  CreateSuperLabResponse,
  CreateTestCatalogRequest,
  CusumQuery,
  CusumResponse,
  DownloadUrlResponse,
  DryRunLisMapRequest,
  DryRunLisMapResponse,
  EquipmentDto,
  EquipmentListResponse,
  EquipmentLogsListResponse,
  EquipmentUsageLogResponse,
  ErrorCode,
  EvaluateOverdueRequest,
  EvaluateOverdueResponse,
  EvidenceFilesListResponse,
  ExitLabResponse,
  GenerateTubesRequest,
  GenerateTubesResponse,
  HardLockActionResponse,
  HardLockPolicyDto,
  HardLocksResponse,
  HealthResponse,
  InventoryItemDto,
  InventoryLotDto,
  InventorySummaryDto,
  IqcActiveChainsResponse,
  IqcAutoSource,
  IqcCapaLinkDto,
  IqcChainDto,
  IqcChartResponse,
  IqcComplianceQuery,
  IqcComplianceResponse,
  IqcHistoryQuery,
  IqcHistoryResponse,
  IqcInboxResponse,
  IqcRunResultDto,
  IqcScheduleItemDto,
  IqcSharedFilters,
  IqcTargetDto,
  IqcWorklistPreviewDto,
  LabSettingsResponse,
  LabStatusSummary,
  LisDeviceTestMapDto,
  LisUnmappedMessageDto,
  ListAliquotBatchesQuery,
  ListAliquotBatchesResponse,
  ListAliquotTubesQuery,
  ListAliquotTubesResponse,
  ListHardLocksQuery,
  ListIqcSchedulesQuery,
  ListIqcSchedulesResponse,
  ListQualitativeQuery,
  ListQualitativeResponse,
  LockMonthRequest,
  LockStateResponse,
  LoginResponseData,
  MaintenanceLogDto,
  MaintenanceLogsListResponse,
  ManualHardLockRequest,
  MeResponse,
  MonthActionResponse,
  MonthLocksQuery,
  MonthLocksResponse,
  MonthPreviewResponse,
  OpSpecsQuery,
  OpSpecsResponse,
  PresignUploadRequest,
  PresignUploadResponse,
  PushToQcLotRequest,
  PushToQcLotResponse,
  QaCheckMonthRequest,
  QcLotDto,
  QualRecordDetailResponse,
  QualitativeCapaLinkResponse,
  QualitativeCapaRequest,
  RecordIqcRunRequest,
  RegisterLabRequest,
  RegisterLabResponse,
  ReopenMonthRequest,
  Setup2faResponse,
  SixSigmaQuery,
  SixSigmaResponse,
  StockTransactionsListResponse,
  SuperLabItem,
  SuperLabsListResponse,
  SwitchLabResponse,
  TestCatalogDto,
  TransitionCapaRequest,
  UnlockHardLockRequest,
  UpdateAliquotBatchRequest,
  UpdateAliquotTubeStatusRequest,
  UpdateCapaActionRequest,
  UpdateCapaIncidentRequest,
  UpdateControlLimitRequest,
  UpdateEquipmentRequest,
  UpdateHardLockPolicyRequest,
  UpdateInventoryItemRequest,
  UpdateInventoryLotRequest,
  UpdateIqcChainRequest,
  UpdateIqcNoteRequest,
  UpdateIqcNoteResponse,
  UpdateIqcScheduleRequest,
  UpdateLabSettingsRequest,
  UpdateLabStatusRequest,
  UpdateLabUserRequest,
  UpdateLisMapRequest,
  UpdateQcLotRequest,
  UpdateQualitativeRequest,
  UpdateTestCatalogRequest,
  UpsertUsageLogRequest,
  UpsertWestgardConfigRequest,
  UsersListResponse,
  VerifyAuditChainResponse,
  WestgardConfigDto,
  YoudenQuery,
  YoudenResponse,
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

export function getInMemoryAccessToken(): string | null {
  return inMemoryAccessToken;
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

export function dispatchAuthError(apiError: ApiError): void {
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
  } else if (apiError.status === 401 && apiError.code === "UNAUTHORIZED") {
    setInMemoryAccessToken(null);
    emitAuthEvent({ type: "UNAUTHORIZED", detail: apiError.detail });
  } else if (apiError.status === 403 && apiError.code === "ACCOUNT_DISABLED") {
    setInMemoryAccessToken(null);
    emitAuthEvent({ type: "UNAUTHORIZED", detail: apiError.detail });
  }
}

export function buildApiUrl(path: string, useRootPath = false): string {
  const normalizedPath = path.startsWith("/") ? path : `/${path}`;
  if (useRootPath) {
    if (/^https?:\/\//i.test(API_BASE_URL)) {
      return new URL(normalizedPath, API_BASE_URL).toString();
    }
    return normalizedPath;
  }
  return `${API_BASE_URL}${normalizedPath}`;
}

function buildUrl(path: string, useRootPath = false): string {
  return buildApiUrl(path, useRootPath);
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

export interface BinaryDownloadResult {
  filename: string;
  size: number;
  contentType: string;
}

function sanitizeDownloadFilename(raw: string, fallback: string): string {
  const clean = raw
    // eslint-disable-next-line no-control-regex
    .replace(/[\x00-\x1f\x7f/\\:*?"<>|]/g, "_")
    .replace(/^\.+|\.+$/g, "")
    .trim();
  if (!clean || clean === "." || clean === "..") {
    return fallback;
  }
  return clean;
}

export function parseContentDispositionFilename(
  disposition: string | null,
  fallback: string,
): string {
  const safeFallback = sanitizeDownloadFilename(fallback, "export.bin");
  if (!disposition) return safeFallback;
  const utf8Match =
    /(?:^|;\s*)filename\*\s*=\s*UTF-8'[^']*'([^;\r\n]+)/i.exec(disposition);
  if (utf8Match?.[1]) {
    try {
      const decoded = decodeURIComponent(utf8Match[1].trim());
      return sanitizeDownloadFilename(decoded, safeFallback);
    } catch {
      // Fallback sang filename ASCII nếu chuỗi percent-encoding không hợp lệ
    }
  }
  const asciiMatch =
    /(?:^|;\s*)filename\s*=\s*"([^"\r\n]+)"|(?:^|;\s*)filename\s*=\s*([^;\r\n]+)/i.exec(
      disposition,
    );
  const rawAscii = (asciiMatch?.[1] ?? asciiMatch?.[2] ?? "").trim();
  return rawAscii.length > 0
    ? sanitizeDownloadFilename(rawAscii, safeFallback)
    : safeFallback;
}

export async function downloadBinaryFile(
  path: string,
  fallbackFilename: string,
): Promise<BinaryDownloadResult> {
  const finalHeaders = new Headers();
  finalHeaders.set(
    "Accept",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document, application/vnd.openxmlformats-officedocument.spreadsheetml.sheet, application/problem+json, application/json",
  );
  if (inMemoryAccessToken) {
    finalHeaders.set("Authorization", `Bearer ${inMemoryAccessToken}`);
  }
  const superSid = getSuperSessionId();
  if (superSid) {
    finalHeaders.set("X-Super-Session-Id", superSid);
  }

  const url = buildUrl(path, false);

  let response: Response;
  try {
    response = await fetch(url, {
      method: "GET",
      credentials: "include",
      headers: finalHeaders,
    });
  } catch (err) {
    throw new ApiError({
      status: 0,
      code: "NETWORK_ERROR",
      title: "NETWORK_ERROR",
      detail:
        err instanceof Error
          ? `Không thể kết nối tới máy chủ để tải biểu mẫu (${err.message}).`
          : "Không thể kết nối tới máy chủ để tải biểu mẫu.",
    });
  }

  const contentType = response.headers.get("content-type") ?? "";
  if (!response.ok) {
    const isJson =
      contentType.includes("application/json") ||
      contentType.includes("application/problem+json");
    let parsedBody: unknown = null;
    try {
      parsedBody = isJson ? await response.json() : await response.text();
    } catch {
      parsedBody = null;
    }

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
          : `Xuất biểu mẫu thất bại với mã HTTP ${response.status}.`;
      apiError = new ApiError({
        status: response.status,
        code: mapStatusToCode(response.status),
        title: response.statusText || "API_ERROR",
        detail: fallbackDetail,
      });
    }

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
    } else if (apiError.status === 401) {
      setInMemoryAccessToken(null);
      emitAuthEvent({ type: "UNAUTHORIZED", detail: apiError.detail });
    } else if (apiError.status === 403 && apiError.code === "ACCOUNT_DISABLED") {
      setInMemoryAccessToken(null);
      emitAuthEvent({ type: "UNAUTHORIZED", detail: apiError.detail });
    }

    throw apiError;
  }

  const normalizedCt = contentType.toLowerCase();
  const isValidBinary =
    normalizedCt.includes(
      "application/vnd.openxmlformats-officedocument.",
    ) || normalizedCt.includes("application/octet-stream") || normalizedCt.includes("text/calendar");
  if (!isValidBinary) {
    throw new ApiError({
      status: 500,
      code: "INTERNAL",
      title: "INVALID_EXPORT_CONTENT_TYPE",
      detail:
        "Máy chủ trả về định dạng không phải tệp biểu mẫu (.docx/.xlsx). Vui lòng kiểm tra lại kết nối API.",
    });
  }

  const blob = await response.blob();
  if (blob.size === 0) {
    throw new ApiError({
      status: 500,
      code: "INTERNAL",
      title: "EMPTY_EXPORT",
      detail: "Tệp biểu mẫu trả về bị rỗng (0 byte). Vui lòng thử lại.",
    });
  }

  const filename = parseContentDispositionFilename(
    response.headers.get("content-disposition"),
    fallbackFilename,
  );
  const objectUrl = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  try {
    anchor.href = objectUrl;
    anchor.download = filename;
    anchor.rel = "noopener";
    document.body.appendChild(anchor);
    anchor.click();
  } finally {
    anchor.remove();
    window.setTimeout(() => {
      URL.revokeObjectURL(objectUrl);
    }, 30_000);
  }

  return {
    filename,
    size: blob.size,
    contentType,
  };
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

  // Public & Super Admin global site settings
  getPublicSiteSettings: () =>
    apiRequest<SiteSettings>("/public/site-settings", {
      method: "GET",
      skipAuth: true,
      suppressGlobalAuthEvents: true,
    }),

  getSuperSiteSettings: () =>
    apiRequest<SiteSettings>("/super/site-settings"),

  updateSuperSiteSettings: (body: SiteSettings) =>
    apiRequest<SiteSettings>("/super/site-settings", {
      method: "PATCH",
      body,
    }),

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

  listMaintenanceLogs: (equipmentId: string, params: { log_type?: string } = {}) =>
    apiRequest<MaintenanceLogsListResponse>(
      `/equipment/${encodeURIComponent(equipmentId)}/maintenance-logs${toQuery({
        log_type: params.log_type,
      })}`,
    ),

  createMaintenanceLog: (equipmentId: string, body: CreateMaintenanceLogRequest) =>
    apiRequest<MaintenanceLogDto>(
      `/equipment/${encodeURIComponent(equipmentId)}/maintenance-logs`,
      {
        method: "POST",
        body,
      },
    ),

  listLabEquipmentLogs: (
    params: { log_type?: string; equipment_id?: string; limit?: number; offset?: number } = {},
  ) =>
    apiRequest<EquipmentLogsListResponse>(
      `/equipment/logs${toQuery({
        log_type: params.log_type,
        equipment_id: params.equipment_id,
        limit: params.limit,
        offset: params.offset,
      })}`,
    ),

  getEquipmentUsageLog: (equipmentId: string, month: string) =>
    apiRequest<EquipmentUsageLogResponse>(
      `/equipment/${encodeURIComponent(equipmentId)}/usage-logs/${encodeURIComponent(month)}`,
    ),

  upsertEquipmentUsageLog: (
    equipmentId: string,
    month: string,
    body: UpsertUsageLogRequest,
  ) =>
    apiRequest<EquipmentUsageLogResponse>(
      `/equipment/${encodeURIComponent(equipmentId)}/usage-logs/${encodeURIComponent(month)}`,
      {
        method: "PUT",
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

  // MOD-003-CAT — Danh mục Xét nghiệm, Lô QC, Chuỗi IQC, CLSI C24, Westgard & Mapping LIS
  listTestCatalogs: (
    params: {
      department?: string;
      data_type?: string;
      is_active?: boolean;
      q?: string;
    } = {},
  ) =>
    apiRequest<TestCatalogDto[]>(
      `/catalogs/tests${toQuery({
        department: params.department,
        data_type: params.data_type,
        is_active: params.is_active,
        q: params.q,
      })}`,
    ),

  createTestCatalog: (body: CreateTestCatalogRequest) =>
    apiRequest<TestCatalogDto>("/catalogs/tests", {
      method: "POST",
      body,
    }),

  updateTestCatalog: (testId: string, body: UpdateTestCatalogRequest) =>
    apiRequest<TestCatalogDto>(`/catalogs/tests/${encodeURIComponent(testId)}`, {
      method: "PATCH",
      body,
    }),

  listQcLots: (
    params: {
      department?: string;
      level?: string;
      is_active?: boolean;
      from_inventory?: boolean;
      expiry_state?: string;
      q?: string;
    } = {},
  ) =>
    apiRequest<QcLotDto[]>(
      `/catalogs/qc-lots${toQuery({
        department: params.department,
        level: params.level,
        is_active: params.is_active,
        from_inventory: params.from_inventory,
        expiry_state: params.expiry_state,
        q: params.q,
      })}`,
    ),

  createQcLot: (body: CreateQcLotRequest) =>
    apiRequest<QcLotDto>("/catalogs/qc-lots", {
      method: "POST",
      body,
    }),

  updateQcLot: (lotId: string, body: UpdateQcLotRequest) =>
    apiRequest<QcLotDto>(`/catalogs/qc-lots/${encodeURIComponent(lotId)}`, {
      method: "PATCH",
      body,
    }),

  cloneQcLot: (lotId: string, body: CloneQcLotRequest) =>
    apiRequest<CloneQcLotResponse>(
      `/catalogs/qc-lots/${encodeURIComponent(lotId)}/clone`,
      {
        method: "POST",
        body,
      },
    ),

  listIqcChains: (
    params: {
      qc_lot_id?: string;
      equipment_id?: string;
      test_id?: string;
      is_active?: boolean;
      q?: string;
    } = {},
  ) =>
    apiRequest<IqcChainDto[]>(
      `/catalogs/chains${toQuery({
        qc_lot_id: params.qc_lot_id,
        equipment_id: params.equipment_id,
        test_id: params.test_id,
        is_active: params.is_active,
        q: params.q,
      })}`,
    ),

  createIqcChain: (body: CreateIqcChainRequest) =>
    apiRequest<IqcChainDto>("/catalogs/chains", {
      method: "POST",
      body,
    }),

  updateIqcChain: (chainId: string, body: UpdateIqcChainRequest) =>
    apiRequest<IqcChainDto>(`/catalogs/chains/${encodeURIComponent(chainId)}`, {
      method: "PATCH",
      body,
    }),

  listControlLimits: (chainId: string) =>
    apiRequest<ControlLimitsListResponse>(
      `/catalogs/chains/${encodeURIComponent(chainId)}/control-limits`,
    ),

  createControlLimit: (chainId: string, body: CreateControlLimitRequest) =>
    apiRequest<ControlLimitDto>(
      `/catalogs/chains/${encodeURIComponent(chainId)}/control-limits`,
      {
        method: "POST",
        body,
      },
    ),

  updateControlLimit: (
    chainId: string,
    limitId: string,
    body: UpdateControlLimitRequest,
  ) =>
    apiRequest<ControlLimitDto>(
      `/catalogs/chains/${encodeURIComponent(chainId)}/control-limits/${encodeURIComponent(limitId)}`,
      {
        method: "PATCH",
        body,
      },
    ),

  getWestgardConfig: (chainId: string) =>
    apiRequest<WestgardConfigDto>(
      `/catalogs/chains/${encodeURIComponent(chainId)}/westgard-config`,
    ),

  upsertWestgardConfig: (chainId: string, body: UpsertWestgardConfigRequest) =>
    apiRequest<WestgardConfigDto>(
      `/catalogs/chains/${encodeURIComponent(chainId)}/westgard-config`,
      {
        method: "PUT",
        body,
      },
    ),

  listLisMaps: (
    params: {
      equipment_id?: string;
      test_id?: string;
      is_active?: boolean;
      q?: string;
    } = {},
  ) =>
    apiRequest<LisDeviceTestMapDto[]>(
      `/catalogs/lis-maps${toQuery({
        equipment_id: params.equipment_id,
        test_id: params.test_id,
        is_active: params.is_active,
        q: params.q,
      })}`,
    ),

  createLisMap: (body: CreateLisMapRequest) =>
    apiRequest<LisDeviceTestMapDto>("/catalogs/lis-maps", {
      method: "POST",
      body,
    }),

  updateLisMap: (mapId: string, body: UpdateLisMapRequest) =>
    apiRequest<LisDeviceTestMapDto>(
      `/catalogs/lis-maps/${encodeURIComponent(mapId)}`,
      {
        method: "PATCH",
        body,
      },
    ),

  deleteLisMap: (mapId: string) =>
    apiRequest<{ deleted: boolean; id: string }>(
      `/catalogs/lis-maps/${encodeURIComponent(mapId)}`,
      {
        method: "DELETE",
      },
    ),

  listLisUnmapped: (
    params: { equipment_id?: string; only_unresolved?: boolean } = {},
  ) =>
    apiRequest<LisUnmappedMessageDto[]>(
      `/catalogs/lis-unmapped${toQuery({
        equipment_id: params.equipment_id,
        only_unresolved: params.only_unresolved,
      })}`,
    ),

  dryRunLisMap: (body: DryRunLisMapRequest) =>
    apiRequest<DryRunLisMapResponse>("/catalogs/lis-maps/dry-run", {
      method: "POST",
      body,
    }),

  // MOD-003 — Vận hành Nội kiểm IQC (Gói 1A / 1B)
  listActiveIqcChains: (
    params: {
      equipment_id?: string;
      test_id?: string;
      qc_lot_id?: string;
      on?: string;
      from?: string;
      historical_id?: string;
    } = {},
  ) =>
    apiRequest<IqcActiveChainsResponse>(
      `/iqc/chains${toQuery({
        equipment_id: params.equipment_id,
        test_id: params.test_id,
        qc_lot_id: params.qc_lot_id,
        on: params.on,
        from: params.from,
        historical_id: params.historical_id,
      })}`,
    ),

  createIqcStepTarget: (chainId: string, body: CreateStepTargetRequest) =>
    apiRequest<IqcTargetDto>(
      `/iqc/chains/${encodeURIComponent(chainId)}/step-targets`,
      {
        method: "POST",
        body,
      },
    ),

  /** @deprecated Tab Nhập liệu dùng recordIqcWorklist và review_key từ API preview. */
  recordIqcRun: (body: RecordIqcRunRequest) =>
    apiRequest<IqcRunResultDto>("/iqc/runs", {
      method: "POST",
      body,
    }),

  previewIqcWorklist: (runs: RecordIqcRunRequest[], signal?: AbortSignal) =>
    apiRequest<IqcWorklistPreviewDto[]>("/iqc/runs/batch/preview", {
      method: "POST",
      body: { runs },
      signal,
    }),

  recordIqcWorklist: (runs: RecordIqcRunRequest[]) =>
    apiRequest<IqcRunResultDto[]>("/iqc/runs/batch", {
      method: "POST",
      body: { runs },
    }),

  getIqcHistory: (params: IqcHistoryQuery) =>
    apiRequest<IqcHistoryResponse>(`/iqc/runs${toQuery({ ...params })}`),

  getIqcInbox: (source: IqcAutoSource, filters: IqcSharedFilters, cursor: IqcInboxResponse["next_cursor"]) =>
    apiRequest<IqcInboxResponse>(`/iqc/staging${toQuery({ source, ...filters, ...cursor })}`),

  previewIqcStagedRun: (id: string) =>
    apiRequest<IqcRunResultDto>(`/iqc/staging/${encodeURIComponent(id)}/preview`, {
      method: "POST",
    }),

  approveIqcStagedRun: (id: string, reviewKey: string) =>
    apiRequest<IqcRunResultDto>(`/iqc/staging/${encodeURIComponent(id)}/approve`, {
      method: "POST",
      body: { review_key: reviewKey },
    }),

  updateIqcRunNote: (runId: string, body: UpdateIqcNoteRequest) =>
    apiRequest<UpdateIqcNoteResponse>(
      `/iqc/runs/${encodeURIComponent(runId)}`,
      {
        method: "PATCH",
        body,
      },
    ),

  getIqcChart: (params: {
    chain_id: string;
    level_no?: number;
    from: string;
    to: string;
    after_at?: string;
    after_id?: string;
    limit?: number;
  }) =>
    apiRequest<IqcChartResponse>(
      `/iqc/chart${toQuery({
        chain_id: params.chain_id,
        level_no: params.level_no,
        from: params.from,
        to: params.to,
        after_at: params.after_at,
        after_id: params.after_id,
        limit: params.limit,
      })}`,
    ),

  getIqcChartSeries: (params: {
    chain_ids?: string[];
    equipment_id?: string;
    test_id?: string;
    levels?: number[];
    qc_lot_ids?: string[];
    from: string;
    to: string;
    limit?: number;
  }) =>
    apiRequest<IqcChartResponse>(
      `/iqc/chart${toQuery({
        chain_ids: params.chain_ids?.length
          ? params.chain_ids.join(",")
          : undefined,
        equipment_id: params.equipment_id,
        test_id: params.test_id,
        levels: params.levels?.length ? params.levels.join(",") : undefined,
        qc_lot_ids: params.qc_lot_ids?.length
          ? params.qc_lot_ids.join(",")
          : undefined,
        from: params.from,
        to: params.to,
        limit: params.limit,
      })}`,
    ),

  createIqcCapaFromRun: (runId: string) =>
    apiRequest<IqcCapaLinkDto>(
      `/iqc/runs/${encodeURIComponent(runId)}/capa`,
      {
        method: "POST",
      },
    ),

  createIqcCapaFromViolation: (violationId: string) =>
    apiRequest<IqcCapaLinkDto>(
      `/iqc/violations/${encodeURIComponent(violationId)}/capa`,
      {
        method: "POST",
      },
    ),

  // MOD-003 — Gói 2A / 2B: Tab 3 (Thống kê & Chốt sổ tháng)
  getIqcSixSigma: (params: SixSigmaQuery = {}) =>
    apiRequest<SixSigmaResponse>(
      `/iqc/analytics/six-sigma${toQuery({
        period_ym: params.period_ym,
        from: params.from,
        to: params.to,
        department: params.department,
        equipment_id: params.equipment_id,
        test_id: params.test_id,
        qc_lot_id: params.qc_lot_id,
        chain_id: params.chain_id,
      })}`,
    ),

  getIqcCusum: (params: CusumQuery) =>
    apiRequest<CusumResponse>(
      `/iqc/analytics/cusum${toQuery({
        chain_id: params.chain_id,
        period_ym: params.period_ym,
        from: params.from,
        to: params.to,
        k: params.k,
        h: params.h,
        limit: params.limit,
      })}`,
    ),

  getIqcYouden: (params: YoudenQuery) =>
    apiRequest<YoudenResponse>(
      `/iqc/analytics/youden${toQuery({
        chain_x_id: params.chain_x_id,
        chain_y_id: params.chain_y_id,
        period_ym: params.period_ym,
        from: params.from,
        to: params.to,
        pairing: params.pairing,
        limit: params.limit,
      })}`,
    ),

  getIqcOpSpecs: (params: OpSpecsQuery) =>
    apiRequest<OpSpecsResponse>(
      `/iqc/analytics/opspecs${toQuery({
        chain_id: params.chain_id,
        period_ym: params.period_ym,
        from: params.from,
        to: params.to,
      })}`,
    ),

  getIqcMonthPreview: (params: { department: string; period_ym: string }) =>
    apiRequest<MonthPreviewResponse>(
      `/iqc/months/preview${toQuery({
        department: params.department,
        period_ym: params.period_ym,
      })}`,
    ),

  listIqcMonthLocks: (params: MonthLocksQuery = {}) =>
    apiRequest<MonthLocksResponse>(
      `/iqc/months/locks${toQuery({
        department: params.department,
        year: params.year,
        status: params.status,
        limit: params.limit,
      })}`,
    ),

  qaCheckIqcMonth: (body: QaCheckMonthRequest) =>
    apiRequest<MonthActionResponse>("/iqc/months/qa-check", {
      method: "POST",
      body,
    }),

  lockIqcMonth: (body: LockMonthRequest) =>
    apiRequest<MonthActionResponse>("/iqc/months/lock", {
      method: "POST",
      body,
    }),

  reopenIqcMonth: (body: ReopenMonthRequest) =>
    apiRequest<MonthActionResponse>("/iqc/months/reopen", {
      method: "POST",
      body,
    }),

  // MOD-003 — Gói 2A / 2B: Tab 4 (Lịch chạy IQC & Hard-Lock)
  listIqcSchedules: (params: ListIqcSchedulesQuery = {}) =>
    apiRequest<ListIqcSchedulesResponse>(
      `/iqc/schedules${toQuery({
        equipment_id: params.equipment_id,
        test_id: params.test_id,
        chain_id: params.chain_id,
        department: params.department,
        is_active: params.is_active,
        hard_lock_active: params.hard_lock_active,
      })}`,
    ),

  createIqcSchedule: (body: CreateIqcScheduleRequest) =>
    apiRequest<IqcScheduleItemDto>("/iqc/schedules", {
      method: "POST",
      body,
    }),

  updateIqcSchedule: (id: string, body: UpdateIqcScheduleRequest) =>
    apiRequest<IqcScheduleItemDto>(`/iqc/schedules/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body,
    }),

  deleteIqcSchedule: (id: string) =>
    apiRequest<{ deleted_id: string }>(`/iqc/schedules/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),

  getIqcScheduleCompliance: (params: IqcComplianceQuery = {}) =>
    apiRequest<IqcComplianceResponse>(
      `/iqc/schedules/compliance${toQuery({
        on: params.on,
        department: params.department,
        equipment_id: params.equipment_id,
      })}`,
    ),

  listIqcHardLocks: (params: ListHardLocksQuery = {}) =>
    apiRequest<HardLocksResponse>(
      `/iqc/hard-locks${toQuery({
        equipment_id: params.equipment_id,
        chain_id: params.chain_id,
        only_active: params.only_active,
        include_events: params.include_events,
        events_limit: params.events_limit,
      })}`,
    ),

  getIqcHardLockPolicy: () =>
    apiRequest<HardLockPolicyDto>("/iqc/hard-locks/policy"),

  updateIqcHardLockPolicy: (body: UpdateHardLockPolicyRequest) =>
    apiRequest<HardLockPolicyDto>("/iqc/hard-locks/policy", {
      method: "PATCH",
      body,
    }),

  manualLockIqcHardLock: (body: ManualHardLockRequest) =>
    apiRequest<HardLockActionResponse>("/iqc/hard-locks/lock", {
      method: "POST",
      body,
    }),

  evaluateOverdueIqcHardLocks: (body: EvaluateOverdueRequest = {}) =>
    apiRequest<EvaluateOverdueResponse>("/iqc/hard-locks/evaluate-overdue", {
      method: "POST",
      body,
    }),

  unlockIqcHardLock: (body: UnlockHardLockRequest) =>
    apiRequest<HardLockActionResponse>("/iqc/hard-lock/unlock", {
      method: "POST",
      body,
    }),

  // MOD-003 — Gói 2A / 2B: Tab 5 (Tách chiết mẫu nội kiểm & IQC Định tính)
  listIqcAliquotBatches: (params: ListAliquotBatchesQuery = {}) =>
    apiRequest<ListAliquotBatchesResponse>(
      `/iqc/aliquot-batches${toQuery({
        department: params.department,
        source_type: params.source_type,
        status: params.status,
        equipment_id: params.equipment_id,
        test_id: params.test_id,
        search: params.search,
        limit: params.limit,
      })}`,
    ),

  createIqcAliquotBatch: (body: CreateAliquotBatchRequest) =>
    apiRequest<AliquotBatchDetailResponse>("/iqc/aliquot-batches", {
      method: "POST",
      body,
    }),

  getIqcAliquotBatch: (id: string) =>
    apiRequest<AliquotBatchDetailResponse>(
      `/iqc/aliquot-batches/${encodeURIComponent(id)}`,
    ),

  updateIqcAliquotBatch: (id: string, body: UpdateAliquotBatchRequest) =>
    apiRequest<AliquotBatchDetailResponse>(
      `/iqc/aliquot-batches/${encodeURIComponent(id)}`,
      {
        method: "PATCH",
        body,
      },
    ),

  generateIqcAliquotTubes: (id: string, body: GenerateTubesRequest = {}) =>
    apiRequest<GenerateTubesResponse>(
      `/iqc/aliquot-batches/${encodeURIComponent(id)}/generate-tubes`,
      {
        method: "POST",
        body,
      },
    ),

  listIqcAliquotTubes: (params: ListAliquotTubesQuery = {}) =>
    apiRequest<ListAliquotTubesResponse>(
      `/iqc/aliquot-tubes${toQuery({
        batch_id: params.batch_id,
        status: params.status,
        control_type: params.control_type,
        eqa_sample_code: params.eqa_sample_code,
        search: params.search,
        only_usable: params.only_usable,
        limit: params.limit,
      })}`,
    ),

  updateIqcAliquotTubeStatus: (
    id: string,
    body: UpdateAliquotTubeStatusRequest,
  ) =>
    apiRequest<AliquotTubeDto>(
      `/iqc/aliquot-tubes/${encodeURIComponent(id)}/status`,
      {
        method: "PATCH",
        body,
      },
    ),

  listIqcQualitative: (params: ListQualitativeQuery = {}) =>
    apiRequest<ListQualitativeResponse>(
      `/iqc/qualitative${toQuery({
        department: params.department,
        equipment_id: params.equipment_id,
        test_id: params.test_id,
        qc_lot_id: params.qc_lot_id,
        conclusion: params.conclusion,
        approval_status: params.approval_status,
        from: params.from,
        to: params.to,
        limit: params.limit,
      })}`,
    ),

  createIqcQualitative: (body: CreateQualitativeRequest) =>
    apiRequest<QualRecordDetailResponse>("/iqc/qualitative", {
      method: "POST",
      body,
    }),

  getIqcQualitative: (id: string) =>
    apiRequest<QualRecordDetailResponse>(
      `/iqc/qualitative/${encodeURIComponent(id)}`,
    ),

  updateIqcQualitative: (id: string, body: UpdateQualitativeRequest) =>
    apiRequest<QualRecordDetailResponse>(
      `/iqc/qualitative/${encodeURIComponent(id)}`,
      {
        method: "PATCH",
        body,
      },
    ),

  approveIqcQualitative: (id: string, body: ApproveQualitativeRequest = {}) =>
    apiRequest<QualRecordDetailResponse>(
      `/iqc/qualitative/${encodeURIComponent(id)}/approve`,
      {
        method: "POST",
        body,
      },
    ),

  linkCapaFromIqcQualitative: (id: string, body: QualitativeCapaRequest = {}) =>
    apiRequest<QualitativeCapaLinkResponse>(
      `/iqc/qualitative/${encodeURIComponent(id)}/capa`,
      {
        method: "POST",
        body,
      },
    ),

  // Gói 1C-B — Xuất 4 nhóm phôi biểu mẫu IQC (.docx & .xlsx)
  exportIqcDailyLedgerDocx: (params: {
    period: string;
    equipment_id?: string;
    department?: string;
    level_no?: number;
  }) =>
    downloadBinaryFile(
      `/iqc/exports/daily-ledger.docx${toQuery({
        period: params.period,
        equipment_id: params.equipment_id,
        department: params.department,
        level_no: params.level_no,
      })}`,
      `so-theo-doi-noi-kiem-${params.period}.docx`,
    ),

  exportIqcNonconformingXlsx: (params: {
    from?: string;
    to?: string;
    equipment_id?: string;
  }) =>
    downloadBinaryFile(
      `/iqc/exports/nonconforming.xlsx${toQuery({
        from: params.from,
        to: params.to,
        equipment_id: params.equipment_id,
      })}`,
      `bang-ghi-nhan-noi-kiem-khong-dat-${params.from ?? "tu"}-den-${params.to ?? "nay"}.xlsx`,
    ),

  exportIqcAnnualPlanDocx: (params: { year: number; department?: string }) =>
    downloadBinaryFile(
      `/iqc/exports/annual-plan.docx${toQuery({
        year: params.year,
        department: params.department,
      })}`,
      `ke-hoach-noi-kiem-nam-${params.year}.docx`,
    ),

  exportIqcQualitativeLogDocx: (params: {
    from?: string;
    to?: string;
    record_id?: string;
  }) =>
    downloadBinaryFile(
      `/iqc/exports/qualitative-log.docx${toQuery({
        from: params.from,
        to: params.to,
        record_id: params.record_id,
      })}`,
      params.record_id
        ? `phieu-noi-kiem-dinh-tinh-${params.record_id.slice(0, 8)}.docx`
        : `so-noi-kiem-dinh-tinh-${params.from ?? "tu"}-den-${params.to ?? "nay"}.docx`,
    ),

  exportIqcAliquotBatchDocx: (id: string, batchCode?: string) =>
    downloadBinaryFile(
      `/iqc/exports/aliquot-batch/${encodeURIComponent(id)}.docx`,
      `phieu-tach-chiet-${batchCode ?? id.slice(0, 8)}.docx`,
    ),

  // MOD-011 — Sự cố, SKPH & CAPA
  getCapaSummary: () => apiRequest<CapaSummaryDto>("/capa/summary"),

  listCapaAssignees: () => apiRequest<CapaAssigneeOptionDto[]>("/capa/assignees"),

  listCapaIncidents: (
    params: {
      status?: string;
      risk_level?: string;
      source_type?: string;
      assignee_id?: string;
      overdue_only?: boolean;
      q?: string;
    } = {},
  ) =>
    apiRequest<CapaIncidentsListResponse>(
      `/capa/incidents${toQuery({
        status: params.status,
        risk_level: params.risk_level,
        source_type: params.source_type,
        assignee_id: params.assignee_id,
        overdue_only: params.overdue_only,
        q: params.q,
      })}`,
    ),

  getCapaIncident: (id: string) =>
    apiRequest<CapaIncidentDetailDto>(`/capa/incidents/${encodeURIComponent(id)}`),

  createCapaIncident: (body: CreateCapaIncidentRequest) =>
    apiRequest<CapaIncidentDetailDto>("/capa/incidents", {
      method: "POST",
      body,
    }),

  updateCapaIncident: (id: string, body: UpdateCapaIncidentRequest) =>
    apiRequest<CapaIncidentDetailDto>(`/capa/incidents/${encodeURIComponent(id)}`, {
      method: "PATCH",
      body,
    }),

  transitionCapaIncident: (id: string, body: TransitionCapaRequest) =>
    apiRequest<CapaIncidentDetailDto>(
      `/capa/incidents/${encodeURIComponent(id)}/transition`,
      {
        method: "POST",
        body,
      },
    ),

  createCapaAction: (ticketId: string, body: CreateCapaActionRequest) =>
    apiRequest<CapaActionDto>(
      `/capa/incidents/${encodeURIComponent(ticketId)}/actions`,
      {
        method: "POST",
        body,
      },
    ),

  updateCapaAction: (
    ticketId: string,
    actionId: string,
    body: UpdateCapaActionRequest,
  ) =>
    apiRequest<CapaActionDto>(
      `/capa/incidents/${encodeURIComponent(ticketId)}/actions/${encodeURIComponent(actionId)}`,
      {
        method: "PATCH",
        body,
      },
    ),

  deleteCapaAction: (ticketId: string, actionId: string) =>
    apiRequest<{ deleted: boolean; id: string }>(
      `/capa/incidents/${encodeURIComponent(ticketId)}/actions/${encodeURIComponent(actionId)}`,
      {
        method: "DELETE",
      },
    ),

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
