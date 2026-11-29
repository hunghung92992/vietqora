import { supabase } from "@/lib/supabase";

export type ErrorCode =
  | "BAD_REQUEST"
  | "VALIDATION_FAILED"
  | "UNAUTHORIZED"
  | "FORBIDDEN"
  | "LAB_NOT_ACTIVE"
  | "NOT_FOUND"
  | "CONFLICT"
  | "RECORD_LOCKED"
  | "PII_REJECTED"
  | "CALCULATION_ERROR"
  | "DATABASE_UNAVAILABLE"
  | "INTERNAL"
  | "NETWORK_ERROR";

export interface ProblemDetails {
  type?: string;
  title?: string;
  status: number;
  detail: string;
  code: ErrorCode | string;
  trace_id?: string;
  errors?: unknown;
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

  get isUnauthorized(): boolean {
    return this.status === 401 || this.code === "UNAUTHORIZED";
  }

  get isForbidden(): boolean {
    return this.status === 403 || this.code === "FORBIDDEN" || this.code === "LAB_NOT_ACTIVE";
  }
}

export interface ApiResponse<T> {
  success: boolean;
  data: T;
  meta?: Record<string, unknown>;
}

export interface HealthResponse {
  status: string;
  service: string;
  version: string;
  database: {
    status: string;
    latency_ms: number;
  };
}

export type RoleCode =
  | "SUPERADMIN"
  | "ADMIN"
  | "TRUONG_KHOA"
  | "QA"
  | "LAB_STAFF"
  | "VIEWER";

export type LabStatus = "LAB-01" | "LAB-02" | "LAB-03" | "LAB-04" | "LAB-05";

export interface MeResponse {
  user_id: string;
  email?: string;
  full_name?: string;
  role: RoleCode;
  tenant_id: string;
  lab_code?: string;
  lab_name?: string;
  lab_status: LabStatus;
}

export interface IqcChainDto {
  id: string;
  lab_id: string;
  analyte_id: string;
  instrument_id: string;
  method_id: string;
  qc_material_id: string;
  display_color: string | null;
  is_active: boolean;
}

export interface EvaluateChainRequest {
  run_date: string;
  run_index: number;
}

export interface MeasurementEvaluationDto {
  measurement_id: string;
  level_no: number;
  sdi: number;
  eval_status: "PASS" | "WARNING" | "REJECTION" | string;
  warnings: string[];
  rejections: string[];
  across_level: string[];
  stop_release_required: boolean;
}

export interface EvaluateChainResponse {
  run_id: string;
  engine_version: string;
  evaluated: number;
  evaluations: MeasurementEvaluationDto[];
}

const API_BASE_URL = (
  import.meta.env.VITE_API_BASE_URL?.trim() || "/api/v1"
).replace(/\/+$/, "");

function buildUrl(path: string, useRootPath = false): string {
  const normalizedPath = path.startsWith("/") ? path : `/${path}`;
  if (useRootPath) {
    return normalizedPath;
  }
  return `${API_BASE_URL}${normalizedPath}`;
}

async function getAccessToken(): Promise<string | null> {
  try {
    const { data } = await supabase.auth.getSession();
    return data.session?.access_token ?? null;
  } catch {
    return null;
  }
}

export interface RequestOptions extends Omit<RequestInit, "body"> {
  body?: unknown;
  useRootPath?: boolean;
  skipAuth?: boolean;
}

/**
 * Gửi HTTP request tới Rust API (`crates/api`), tự động gắn `Authorization: Bearer <JWT>`
 * từ phiên Supabase Auth và chuẩn hóa mọi lỗi thành `ApiError` (RFC 9457).
 */
export async function rawApiRequest<T>(
  path: string,
  options: RequestOptions = {},
): Promise<T> {
  const { body, useRootPath = false, skipAuth = false, headers, ...rest } = options;

  const finalHeaders = new Headers(headers);
  if (!finalHeaders.has("Accept")) {
    finalHeaders.set("Accept", "application/json, application/problem+json");
  }
  if (body !== undefined && !finalHeaders.has("Content-Type")) {
    finalHeaders.set("Content-Type", "application/json");
  }

  if (!skipAuth) {
    const token = await getAccessToken();
    if (token) {
      finalHeaders.set("Authorization", `Bearer ${token}`);
    }
  }

  const url = buildUrl(path, useRootPath);

  let response: Response;
  try {
    response = await fetch(url, {
      ...rest,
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
    if (parsedBody && typeof parsedBody === "object" && "detail" in parsedBody) {
      const problem = parsedBody as Partial<ProblemDetails>;
      throw new ApiError({
        status: problem.status ?? response.status,
        code: problem.code ?? mapStatusToCode(response.status),
        title: problem.title ?? response.statusText,
        detail: problem.detail ?? response.statusText,
        type: problem.type,
        trace_id: problem.trace_id,
        errors: problem.errors,
      });
    }

    const fallbackDetail =
      typeof parsedBody === "string" && parsedBody.trim().length > 0
        ? parsedBody.trim()
        : `Yêu cầu thất bại với mã HTTP ${response.status}.`;

    throw new ApiError({
      status: response.status,
      code: mapStatusToCode(response.status),
      title: response.statusText || "API_ERROR",
      detail: fallbackDetail,
    });
  }

  return parsedBody as T;
}

/**
 * Gọi endpoint `/api/v1/...` và tự động mở vỏ `ApiResponse<T>` (`{ success, data }`).
 */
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
    case 503:
      return "DATABASE_UNAVAILABLE";
    default:
      return "INTERNAL";
  }
}

// --------------------------- Typed API helpers ------------------------------

export const apiClient = {
  getHealth: () =>
    rawApiRequest<HealthResponse>("/health", {
      method: "GET",
      useRootPath: true,
      skipAuth: true,
    }),

  getMe: () => apiRequest<MeResponse>("/me", { method: "GET" }),

  listIqcChains: () =>
    apiRequest<IqcChainDto[]>("/iqc/chains", { method: "GET" }),

  evaluateIqcChain: (chainId: string, body: EvaluateChainRequest) =>
    apiRequest<EvaluateChainResponse>(`/iqc/chains/${chainId}/evaluate`, {
      method: "POST",
      body,
    }),
};
