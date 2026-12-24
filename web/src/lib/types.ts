export type ErrorCode =
  | "BAD_REQUEST"
  | "TENANT_CODE_REQUIRED"
  | "VALIDATION_FAILED"
  | "UNAUTHORIZED"
  | "INVALID_CREDENTIALS"
  | "ACCOUNT_DISABLED"
  | "MFA_REQUIRED"
  | "FORBIDDEN"
  | "LAB_NOT_ACTIVE"
  | "NOT_FOUND"
  | "CONFLICT"
  | "RECORD_LOCKED"
  | "SESSION_LOCKED"
  | "HARD_LOCK_ACTIVE"
  | "ACCOUNT_LOCKED"
  | "PII_REJECTED"
  | "FILE_INTEGRITY_MISMATCH"
  | "SAMPLE_DATA_LOCK_BLOCKED"
  | "CALCULATION_ERROR"
  | "DATABASE_UNAVAILABLE"
  | "INTERNAL"
  | "NETWORK_ERROR";

export type AccountTier = "ACC-001" | "ACC-002" | "ACC-003";

export type RoleCode =
  | "SUPER_ADMIN"
  | "LAB_ADMIN"
  | "TRUONG_KHOA"
  | "QA"
  | "LAB_STAFF"
  | "VIEWER";

export type LabStatus =
  | "PENDING"
  | "APPROVED"
  | "REJECTED"
  | "ACTIVE"
  | "SUSPENDED";

export type PermissionFlag =
  | "VIEW_INVENTORY_FINANCIAL"
  | "EMERGENCY_UNLOCK_HARDLOCK"
  | "REOPEN_LOCKED_PERIOD"
  | "APPROVE_VALIDATION_DOSSIER"
  | "MANAGE_LIS_BRIDGE_SANDBOX"
  | "EXPORT_RAW_BI_DATA"
  | "VIEW_EXPORT_AUDIT_LOGS";

export type PageAccessLevel = "NONE" | "VIEW" | "EDIT";

export interface ScopedPermissions {
  iso2429_chapters: number[];
  hiv_drawers?: number[];
  knowledge_mods: string[];
  documents_editor: boolean;
  validation_guide_editor?: boolean;
  page_permissions?: Record<string, PageAccessLevel>;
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

export interface AuthUserSummary {
  id: string;
  email: string;
  employee_code: string | null;
  full_name: string;
  role: RoleCode;
  account_tier: AccountTier;
  is_active: boolean;
  totp_enabled: boolean;
}

export interface AuthTenantSummary {
  id: string;
  code: string;
  name: string;
  status: LabStatus;
  lab_code: string;
  plan_code: string;
  expires_at: string | null;
}

export interface QuietHoursConfig {
  enabled: boolean;
  start?: string | null;
  end?: string | null;
}

export interface LabSettingsJson {
  hospital_name?: string;
  department_name?: string;
  sop_footer?: string;
  logo_s3_key?: string;
  auto_lock_minutes?: number;
  require_2fa?: boolean;
  quiet_hours?: QuietHoursConfig;
  [key: string]: unknown;
}

export interface MeTenantDetail extends AuthTenantSummary {
  organization_name: string | null;
  logo_s3_key: string | null;
  logo_url: string | null;
  enabled_modules: string[];
  settings_json: LabSettingsJson;
}

export interface SuperContextInfo {
  session_id: string;
  target_tenant_id: string;
  target_tenant_code: string;
  target_tenant_name: string;
  reason: string;
  started_at: string;
}

export interface MeResponse {
  user: AuthUserSummary;
  tenant: MeTenantDetail;
  role: RoleCode;
  account_tier: AccountTier;
  permission_flags: PermissionFlag[];
  scoped_permissions: ScopedPermissions;
  session_locked: boolean;
  super_context: SuperContextInfo | null;
}

export interface AuthenticatedLoginData {
  status: "OK";
  access_token: string;
  refresh_token: string;
  token_type: string;
  expires_in: number;
  user: AuthUserSummary;
  tenant: AuthTenantSummary;
  permission_flags: PermissionFlag[];
  scoped_permissions: ScopedPermissions;
}

export interface MfaRequiredLoginData {
  status: "MFA_REQUIRED";
  mfa_challenge_token: string;
  expires_in: number;
}

export type LoginResponseData = AuthenticatedLoginData | MfaRequiredLoginData;

export interface Setup2faResponse {
  secret_base32: string;
  otpauth_uri: string;
  totp_enabled: boolean;
}

export interface Activate2faResponse {
  totp_enabled: boolean;
}

export interface LockStateResponse {
  locked: boolean;
  updated_at: string;
}

export interface LabStatusSummary {
  id?: string;
  code: string;
  name: string;
  status: LabStatus;
  lab_code: string;
  plan_code?: string;
  rejection_reason?: string | null;
  created_at?: string;
}

export interface RegisteredOwnerSummary {
  id: string;
  email: string;
  full_name: string;
  employee_code: string | null;
  role: RoleCode;
}

export interface RegisterLabRequest {
  code: string;
  name: string;
  admin_email: string;
  admin_full_name: string;
  admin_password: string;
  admin_employee_code?: string;
}

export interface RegisterLabResponse {
  tenant: LabStatusSummary;
  owner: RegisteredOwnerSummary;
}

export interface SuperLabItem {
  id: string;
  code: string;
  name: string;
  status: LabStatus;
  lab_code: string;
  plan_code: string;
  expires_at: string | null;
  max_users: number;
  storage_quota_gb: number;
  enabled_modules: string[];
  active_users_count: number;
  owner_user_id: string | null;
  rejection_reason: string | null;
  approved_by: string | null;
  approved_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface SuperLabsListResponse {
  labs: SuperLabItem[];
  total: number;
}

export interface CreateSuperLabRequest {
  code: string;
  name: string;
  admin_email: string;
  admin_full_name: string;
  admin_password: string;
  admin_employee_code?: string;
  status?: LabStatus;
  plan_code?: string;
  expires_at?: string | null;
  max_users?: number;
  storage_quota_gb?: number;
  enabled_modules?: string[];
}

export interface CreateSuperLabResponse {
  lab: SuperLabItem;
  owner: RegisteredOwnerSummary;
}

export interface UpdateLabStatusRequest {
  status: LabStatus;
  plan_code?: string;
  expires_at?: string | null;
  max_users?: number;
  storage_quota_gb?: number;
  enabled_modules?: string[];
  rejection_reason?: string;
}

export interface SwitchLabResponse {
  session_id: string;
  target_tenant_id: string;
  tenant_code: string;
  tenant_name: string;
  tenant_status: LabStatus;
  reason: string;
  started_at: string;
}

export interface ExitLabResponse {
  exited: boolean;
  closed_sessions: number;
}

export interface AdminUserDto {
  id: string;
  tenant_id: string;
  email: string;
  employee_code: string | null;
  full_name: string;
  role: RoleCode;
  account_tier: AccountTier;
  permission_flags: PermissionFlag[];
  scoped_permissions: ScopedPermissions;
  is_active: boolean;
  totp_enabled: boolean;
  failed_login_attempts: number;
  locked_until: string | null;
  created_at: string;
  updated_at: string;
}

export interface UsersListResponse {
  tenant_id: string;
  users: AdminUserDto[];
  total: number;
}

export interface CreateLabUserRequest {
  email: string;
  password: string;
  full_name: string;
  employee_code?: string;
  role: Exclude<RoleCode, "SUPER_ADMIN">;
  permission_flags: PermissionFlag[];
  scoped_permissions: ScopedPermissions;
}

export interface UpdateLabUserRequest {
  full_name?: string;
  employee_code?: string;
  role?: Exclude<RoleCode, "SUPER_ADMIN">;
  permission_flags?: PermissionFlag[];
  scoped_permissions?: ScopedPermissions;
  is_active?: boolean;
}

export interface LabSettingsResponse {
  id: string;
  code: string;
  name: string;
  organization_name: string | null;
  logo_s3_key: string | null;
  logo_url: string | null;
  status: LabStatus;
  lab_code: string;
  plan_code: string;
  expires_at: string | null;
  max_users: number;
  storage_quota_gb: number;
  enabled_modules: string[];
  settings_json: LabSettingsJson;
  updated_at: string;
}

export interface UpdateLabSettingsRequest {
  name?: string;
  organization_name?: string;
  hospital_name?: string;
  department_name?: string;
  sop_footer?: string;
  logo_s3_key?: string | null | undefined; // undefined = keep current, null = clear, string = set
  auto_lock_minutes?: number;
  require_2fa?: boolean;
  quiet_hours?: QuietHoursConfig;
}

export interface PresignUploadRequest {
  owner_module: string;
  owner_id: string;
  slot_code?: string;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  client_sha256: string;
}

export interface PresignUploadResponse {
  file_id: string;
  upload_url: string;
  s3_key: string;
  content_type: string;
  expires_in: number;
}

export interface CommitUploadRequest {
  file_id: string;
  s3_key?: string;
  sha256?: string;
}

export interface CommitUploadResponse {
  file_id: string;
  s3_key: string;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  sha256: string;
  status: "PENDING_UPLOAD" | "COMMITTED";
}

export interface AuditLogRecord {
  id: number;
  tenant_id: string;
  actor_id: string;
  actor_is_super: boolean;
  module_code: string;
  action: string;
  is_high_risk: boolean;
  before_json: unknown | null;
  after_json: unknown | null;
  reason: string | null;
  ip_addr: string | null;
  prev_hash: string;
  current_hash: string;
  created_at: string;
}

export interface AuditLogsListResponse {
  tenant_id: string;
  items: AuditLogRecord[];
  page: number;
  per_page: number;
  total: number;
}

export interface AuditLogsFilter {
  module_code?: string;
  action?: string;
  is_high_risk?: boolean;
  actor_id?: string;
  from?: string;
  to?: string;
  page?: number;
  per_page?: number;
}

export interface VerifyAuditChainResponse {
  tenant_id: string;
  status: "VALID" | "BROKEN";
  valid: boolean;
  checked_count: number;
  broken_at_id?: number;
  reason?: string;
  verified_at: string;
}

// =============================================================================
// Vietnamese Metadata Catalogs (WEB_SPEC.md v3.0-RS §1.4 & §2.2)
// =============================================================================

export const ROLE_METADATA: Record<
  RoleCode,
  { label: string; short: string; description: string }
> = {
  SUPER_ADMIN: {
    label: "Quản trị Hệ thống (Super)",
    short: "SUPER_ADMIN",
    description: "Quản trị thương mại đa Lab và chuyển ngữ cảnh kiểm toán.",
  },
  LAB_ADMIN: {
    label: "Quản trị Lab",
    short: "LAB_ADMIN",
    description: "Toàn quyền quản trị cấu hình, nhân sự và nghiệp vụ trong 1 Lab.",
  },
  TRUONG_KHOA: {
    label: "Trưởng khoa XN",
    short: "TRUONG_KHOA",
    description: "Phê duyệt hồ sơ chuyên môn, ký chốt sổ tháng, EQA, CAPA, 2429.",
  },
  QA: {
    label: "Quản lý Chất lượng (QA)",
    short: "QA",
    description: "Giám sát IQC/EQA, xử lý SKPH/CAPA, hồ sơ thẩm định và 2429-BYT.",
  },
  LAB_STAFF: {
    label: "Kỹ thuật viên (KTV)",
    short: "LAB_STAFF",
    description: "Thực hiện nhập kết quả nội kiểm, vận hành thiết bị và kho hàng ngày.",
  },
  VIEWER: {
    label: "Chỉ xem / Thanh tra",
    short: "VIEWER",
    description: "Khóa chỉ đọc 2 lớp (UI + API 403), không được phép ghi hoặc tải tệp.",
  },
};

export const LAB_MEMBER_ROLES: Exclude<RoleCode, "SUPER_ADMIN">[] = [
  "LAB_ADMIN",
  "TRUONG_KHOA",
  "QA",
  "LAB_STAFF",
  "VIEWER",
];

export const PERMISSION_FLAG_METADATA: {
  code: PermissionFlag;
  label: string;
  description: string;
}[] = [
  {
    code: "VIEW_INVENTORY_FINANCIAL",
    label: "Xem giá trị tài chính Kho & Bảo trì",
    description: "Hiển thị cột đơn giá, thành tiền tồn kho và chi phí bảo trì.",
  },
  {
    code: "EMERGENCY_UNLOCK_HARDLOCK",
    label: "Mở khóa khẩn cấp Hard-Lock",
    description: "Mở khóa máy XN đang Hard-Lock (bắt buộc lý do & ghi vết đỏ).",
  },
  {
    code: "REOPEN_LOCKED_PERIOD",
    label: "Mở khóa ngược kỳ đã chốt",
    description: "Mở khóa sổ IQC tháng / đợt EQA / phiếu SKPH đã đóng.",
  },
  {
    code: "APPROVE_VALIDATION_DOSSIER",
    label: "Ký duyệt chốt hồ sơ XNGTSD",
    description: "Phê duyệt hồ sơ thẩm định (MOD-002) và tự mở khóa Lô Kho FEFO.",
  },
  {
    code: "MANAGE_LIS_BRIDGE_SANDBOX",
    label: "Quản trị Cầu nối LIS & Sandbox",
    description: "Cấu hình cổng COM/TCP/FILE, Driver Profile và chạy Sandbox.",
  },
  {
    code: "EXPORT_RAW_BI_DATA",
    label: "Xuất dữ liệu thô BI (CSV/JSON)",
    description: "Cho phép xuất dữ liệu thô hàng loạt từ Báo cáo BI (MOD-016).",
  },
  {
    code: "VIEW_EXPORT_AUDIT_LOGS",
    label: "Tra cứu & xác minh Nhật ký Kiểm toán",
    description: "Truy cập MOD-018, đối chiếu JSON Diff và xác minh chuỗi băm SHA-256.",
  },
];

export const KNOWLEDGE_MODULES: { code: string; label: string }[] = [
  { code: "MOD-005", label: "MOD-005 · Tiêu bản" },
  { code: "MOD-006", label: "MOD-006 · Thư viện XN" },
  { code: "MOD-007", label: "MOD-007 · Mô phỏng 3D" },
  { code: "MOD-008", label: "MOD-008 · Văn bản pháp quy" },
  { code: "MOD-009", label: "MOD-009 · Tin tức" },
  { code: "MOD-010", label: "MOD-010 · Bài viết chuyên môn" },
];

export const ISO_2429_CHAPTERS: number[] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

export const HIV_DOSSIER_DRAWERS: { no: number; label: string }[] = [
  { no: 1, label: "N1 · Pháp lý & Thẩm định" },
  { no: 2, label: "N2 · Tư vấn XN HIV" },
  { no: 3, label: "N3 · Sàng lọc HIV (SP1)" },
  { no: 4, label: "N4 · Khẳng định Chiến Lược III" },
  { no: 5, label: "N5 · Quản lý Mẫu & Lưu -20°C" },
  { no: 6, label: "N6 · Nhân sự & Đào tạo HIV" },
  { no: 7, label: "N7 · CSVC, ATSH Cấp II & Thiết bị" },
  { no: 8, label: "N8 · Nội kiểm, Ngoại kiểm & BC" },
];

export const PLAN_OPTIONS: { code: string; label: string }[] = [
  { code: "FREE", label: "Miễn phí (FREE)" },
  { code: "TRIAL_6M", label: "Dùng thử 6 tháng (TRIAL_6M)" },
  { code: "PRO_1Y", label: "Chuyên nghiệp 1 năm (PRO_1Y)" },
  { code: "PRO_2Y", label: "Chuyên nghiệp 2 năm (PRO_2Y)" },
  { code: "PRO_3Y", label: "Chuyên nghiệp 3 năm (PRO_3Y)" },
  { code: "PERPETUAL", label: "Vĩnh viễn (PERPETUAL)" },
];

export const LAB_STATUS_META: Record<
  LabStatus,
  {
    label: string;
    code: string;
    variant: "warning" | "default" | "destructive" | "success" | "secondary";
    description: string;
  }
> = {
  PENDING: {
    label: "Chờ phê duyệt",
    code: "LAB-01",
    variant: "warning",
    description: "Hồ sơ đăng ký phòng xét nghiệm đang chờ Quản trị Hệ thống phê duyệt.",
  },
  APPROVED: {
    label: "Đã duyệt · Chờ kích hoạt",
    code: "LAB-02",
    variant: "default",
    description: "Phòng xét nghiệm đã được phê duyệt và đang chờ kích hoạt vận hành.",
  },
  REJECTED: {
    label: "Bị từ chối",
    code: "LAB-03",
    variant: "destructive",
    description: "Hồ sơ đăng ký không được phê duyệt. Vui lòng xem lý do bên dưới.",
  },
  ACTIVE: {
    label: "Đang hoạt động",
    code: "LAB-04",
    variant: "success",
    description: "Phòng xét nghiệm đang hoạt động bình thường trên nền tảng VIETQORA.",
  },
  SUSPENDED: {
    label: "Tạm ngưng / Hết hạn",
    code: "LAB-05",
    variant: "destructive",
    description: "Phòng xét nghiệm đang bị tạm ngưng hoặc đã hết hạn gói thuê bao.",
  },
};

// =============================================================================
// Storage — Evidence Files List & Download URL
// =============================================================================

export interface EvidenceFileSummary {
  id: string;
  owner_module: string;
  owner_id: string;
  slot_code: string | null;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  sha256: string;
  uploaded_at: string;
}

export interface EvidenceFilesListResponse {
  items: EvidenceFileSummary[];
  total: number;
}

export interface DownloadUrlResponse {
  file_id: string;
  download_url: string;
  expires_in: number;
}

// =============================================================================
// MOD-014 — Thiết bị LIS & Nhật ký Bảo trì / Hiệu chuẩn / Downtime
// =============================================================================

export type EquipmentGroupType =
  | "MAIN_ANALYZER"
  | "SUPPORT_EQUIPMENT"
  | "MEASURING_TOOL"
  | "IT_INFRA";

export type DeviceStatus = "ACTIVE" | "MAINTENANCE" | "BROKEN" | "RETIRED";

export type LisProtocol = "ASTM_1394" | "HL7_V2" | "RAW_ASCII" | "NONE";

export type CalibrationStatus = "OK" | "DUE_SOON" | "OVERDUE" | "NONE";

export type EquipmentConnectionConfig =
  | { type: "NONE" }
  | { type: "TCP_IP"; ip: string; port: number }
  | {
      type: "SERIAL";
      port_name: string;
      baud_rate: number;
      data_bits: number;
      parity: string;
    }
  | { type: "FILE"; path: string };

export type DecontaminationReason = "CALIBRATION" | "MAINTENANCE" | "REPAIR" | "LIQUIDATION";

export type DecontaminationPostStatus =
  | "NORMAL"
  | "SENT_CALIBRATION"
  | "SENT_REPAIR"
  | "LIQUIDATION";

export type CalibrationReviewResult = "PASS" | "FAIL" | "PASS_WITH_CORRECTION";

export type DirectorDecision = "PENDING" | "APPROVED_TRANSFER";

export type DirectorTransferTarget = "APPRAISAL" | "REPAIR" | "MAINTENANCE";

export interface EquipmentQtql014Meta {
  managing_unit?: string;
  status_changed_date?: string;
  last_decontamination_at?: string;
  last_decontamination_reason?: DecontaminationReason;
  last_decontamination_agent?: string;
  last_decontamination_post_status?: DecontaminationPostStatus;
  decommission_log_id?: string;
  decommission_date?: string;
  decommission_reason?: string;
  decommission_request?: string;
  director_decision?: DirectorDecision;
  director_transfer_targets?: DirectorTransferTarget[];
  director_notes?: string[];
  notes?: string;
  [key: string]: unknown;
}

export interface EquipmentDto {
  id: string;
  tenant_id: string;
  code: string;
  name: string;
  department: string;
  group_type: EquipmentGroupType;
  model: string;
  serial_number: string | null;
  manufacturer: string | null;
  country_of_origin: string | null;
  commissioned_date: string | null;
  operating_range: string | null;
  manager_name: string | null;
  manager_phone: string | null;
  calibration_interval_months: number | null;
  requires_calibration: boolean;
  qtql014_meta: EquipmentQtql014Meta;
  protocol: LisProtocol;
  connection_config: EquipmentConnectionConfig;
  lis_driver_profile: Record<string, unknown> | null;
  maintenance_interval_days: number;
  last_maintenance_date: string | null;
  next_calibration_date: string | null;
  status: DeviceStatus;
  calibration_status: CalibrationStatus;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface EquipmentSummaryCounts {
  total: number;
  active: number;
  maintenance: number;
  broken: number;
  retired: number;
  calibration_due_soon: number;
  calibration_overdue: number;
}

export interface EquipmentListResponse {
  items: EquipmentDto[];
  summary: EquipmentSummaryCounts;
}

export interface CreateEquipmentRequest {
  code: string;
  name: string;
  department?: string;
  group_type: EquipmentGroupType;
  model: string;
  serial_number?: string | null;
  manufacturer?: string | null;
  country_of_origin?: string | null;
  commissioned_date?: string | null;
  operating_range?: string | null;
  manager_name?: string | null;
  manager_phone?: string | null;
  calibration_interval_months?: number | null;
  requires_calibration?: boolean;
  qtql014_meta?: EquipmentQtql014Meta;
  protocol: LisProtocol;
  connection_config: EquipmentConnectionConfig;
  maintenance_interval_days?: number;
  last_maintenance_date?: string | null;
  next_calibration_date?: string | null;
  status?: DeviceStatus;
}

export interface UpdateEquipmentRequest {
  name?: string;
  department?: string;
  group_type?: EquipmentGroupType;
  model?: string;
  serial_number?: string | null;
  manufacturer?: string | null;
  country_of_origin?: string | null;
  commissioned_date?: string | null;
  operating_range?: string | null;
  manager_name?: string | null;
  manager_phone?: string | null;
  calibration_interval_months?: number | null;
  requires_calibration?: boolean;
  qtql014_meta?: EquipmentQtql014Meta;
  protocol?: LisProtocol;
  connection_config?: EquipmentConnectionConfig;
  maintenance_interval_days?: number;
  last_maintenance_date?: string | null;
  next_calibration_date?: string | null;
  status?: DeviceStatus;
}

export type MaintenanceLogType =
  | "MAINTENANCE"
  | "CALIBRATION"
  | "REPAIR"
  | "USAGE_LOG"
  | "DECONTAMINATION"
  | "DECOMMISSION";

export interface CalibrationPointDto {
  standard_value: string;
  indicated_value: string;
  error_value: string;
  passed?: boolean;
  note?: string;
}

export interface CalibrationDetailsJson {
  certificate_no?: string;
  manufacturer_spec?: string;
  correction_factor?: string;
  overall_result?: CalibrationReviewResult;
  reviewer_name?: string;
  reviewed_at?: string;
  points?: CalibrationPointDto[];
  [key: string]: unknown;
}

export interface DecontaminationDetailsJson {
  decon_reason: DecontaminationReason;
  decon_agent: string;
  post_status: DecontaminationPostStatus;
  [key: string]: unknown;
}

export interface DecommissionDetailsJson {
  damage_status: string;
  other_requests?: string;
  director_decision?: DirectorDecision;
  director_transfer_targets?: DirectorTransferTarget[];
  director_notes?: string[];
  [key: string]: unknown;
}

export interface UsageDailyEntry {
  check_reagent?: boolean;
  clean_alcohol70?: boolean;
  run_blank?: boolean;
  run_qc?: boolean;
  empty_waste?: boolean;
  staff?: string;
}

export interface UsageWeeklyEntry {
  wash_chamber?: boolean;
  staff?: string;
  note?: string;
}

export interface UsageMonthlyEntry {
  wash_aperture_date?: string;
  staff?: string;
  note?: string;
}

export interface UsageLogData {
  month?: string;
  daily: Record<string, UsageDailyEntry>;
  weekly: Record<string, UsageWeeklyEntry>;
  monthly: UsageMonthlyEntry;
  custom_labels?: Record<string, string>;
}

export interface EquipmentUsageLogResponse {
  equipment_id: string;
  equipment_code: string;
  equipment_name: string;
  month: string;
  exists: boolean;
  log_id: string | null;
  data: UsageLogData;
  updated_at: string | null;
}

export interface UpsertUsageLogRequest {
  expected_updated_at?: string | null;
  daily: Record<string, UsageDailyEntry>;
  weekly: Record<string, UsageWeeklyEntry>;
  monthly: UsageMonthlyEntry;
  custom_labels?: Record<string, string>;
  notes?: string | null;
}

export interface EquipmentEvidenceFileDto {
  id: string;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  slot_code: string | null;
  sha256: string;
  uploaded_at: string;
}

export interface MaintenanceLogDto {
  id: string;
  tenant_id: string;
  equipment_id: string;
  log_type: MaintenanceLogType;
  reported_at: string | null;
  started_at: string | null;
  completed_at: string | null;
  downtime_minutes: number | null;
  /** Chỉ có trong JSON khi tài khoản có cờ VIEW_INVENTORY_FINANCIAL (không phải VIEWER). */
  cost_amount?: number;
  performed_by: string | null;
  notes: string | null;
  details_json: Record<string, unknown>;
  created_by: string | null;
  created_at: string;
  evidence_files: EquipmentEvidenceFileDto[];
}

export interface EquipmentLogWithDeviceDto {
  id: string;
  tenant_id: string;
  equipment_id: string;
  equipment_code: string;
  equipment_name: string;
  equipment_model: string;
  equipment_serial_number: string | null;
  equipment_department: string;
  equipment_status: DeviceStatus;
  log_type: MaintenanceLogType;
  reported_at: string | null;
  started_at: string | null;
  completed_at: string | null;
  downtime_minutes: number | null;
  cost_amount?: number;
  performed_by: string | null;
  notes: string | null;
  details_json: Record<string, unknown>;
  created_by: string | null;
  created_at: string;
}

export interface EquipmentLogsListResponse {
  tenant_id: string;
  items: EquipmentLogWithDeviceDto[];
  total: number;
}

export interface MaintenanceLogsListResponse {
  equipment_id: string;
  items: MaintenanceLogDto[];
  total: number;
  total_downtime_minutes: number;
}

export interface CreateMaintenanceLogRequest {
  log_type: Exclude<MaintenanceLogType, "USAGE_LOG">;
  reported_at?: string | null;
  started_at?: string | null;
  completed_at?: string | null;
  downtime_minutes?: number | null;
  cost_amount?: number;
  performed_by?: string | null;
  notes?: string | null;
  details_json?: Record<string, unknown>;
  update_equipment_status?: DeviceStatus | null;
  next_calibration_date?: string | null;
}

// =============================================================================
// MOD-014 — Kho Vật tư & Hóa chất FEFO 2429-BYT
// =============================================================================

export type InventoryCategory =
  | "REAGENT"
  | "CALIBRATOR"
  | "IQC_MATERIAL"
  | "CONSUMABLE"
  | "CHEMICAL"
  | "OTHER";

export type ExpiryWarnMode = "FIXED_DAYS" | "LIFESPAN_PCT";

export type LotQcStatus = "PENDING_ACCEPTANCE" | "ACCEPTED" | "QUARANTINED";

export type ExpiryStatus = "OK" | "EXPIRING_SOON" | "EXPIRED";

export type StockTxType = "IMPORT" | "EXPORT" | "OPEN_VIAL" | "DISCARD" | "ADJUST";

export interface InventorySummaryDto {
  total_items: number;
  active_items: number;
  low_stock_items: number;
  total_active_lots: number;
  pending_acceptance_lots: number;
  quarantined_lots: number;
  expiring_soon_lots: number;
  expired_lots: number;
  financial_visible: boolean;
  /** Chỉ có khi tài khoản có cờ VIEW_INVENTORY_FINANCIAL. */
  total_stock_value?: number;
}

export type WarehouseGroup = "HOA_CHAT_XN" | "SINH_PHAM" | "VTTH";

export interface WarehouseItemMetadata {
  warehouse_group?: WarehouseGroup | null;
  barcode?: string | null;
  country_of_origin?: string | null;
  manufacturer?: string | null;
  equipment_id?: string | null;
}

export interface InventoryItemDto extends WarehouseItemMetadata {
  id: string;
  tenant_id: string;
  sku_code: string;
  name: string;
  category: InventoryCategory;
  unit: string;
  min_stock_qty: number;
  expiry_warn_mode: ExpiryWarnMode;
  expiry_warn_value: number;
  default_open_vial_days: number | null;
  is_iqc_material: boolean;
  is_active: boolean;
  total_qty_on_hand: number;
  usable_qty_on_hand: number;
  active_lots_count: number;
  pending_lots_count: number;
  is_low_stock: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreateInventoryItemRequest extends WarehouseItemMetadata {
  sku_code: string;
  name: string;
  category: InventoryCategory;
  unit: string;
  min_stock_qty: number;
  expiry_warn_mode: ExpiryWarnMode;
  expiry_warn_value: number;
  default_open_vial_days?: number | null;
  is_iqc_material: boolean;
  is_active?: boolean;
}

export interface UpdateInventoryItemRequest extends WarehouseItemMetadata {
  sku_code?: string;
  name?: string;
  category?: InventoryCategory;
  unit?: string;
  min_stock_qty?: number;
  expiry_warn_mode?: ExpiryWarnMode;
  expiry_warn_value?: number;
  default_open_vial_days?: number | null;
  is_iqc_material?: boolean;
  is_active?: boolean;
}

export interface LotEvidenceFileDto {
  id: string;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  sha256: string;
  uploaded_at: string;
}

export interface PushedQcLotSummary {
  id: string;
  lot_number: string;
  level: "L1" | "L2" | "L3";
  department: string;
  is_active: boolean;
}

export interface InventoryLotDto {
  id: string;
  tenant_id: string;
  item_id: string;
  sku_code: string;
  item_name: string;
  item_category: InventoryCategory;
  item_unit: string;
  is_iqc_material: boolean;
  lot_number: string;
  mfg_date: string | null;
  expiry_date: string;
  open_date: string | null;
  open_vial_days: number | null;
  open_expiry_date: string | null;
  effective_expiry_date: string;
  days_until_expiry: number;
  expiry_status: ExpiryStatus;
  qty_on_hand: number;
  qc_status: LotQcStatus;
  can_export: boolean;
  fefo_rank: number | null;
  validation_dossier_id: string | null;
  /** Chỉ có khi tài khoản có cờ VIEW_INVENTORY_FINANCIAL. */
  unit_price?: number;
  /** Chỉ có khi tài khoản có cờ VIEW_INVENTORY_FINANCIAL. */
  line_total_value?: number;
  pushed_qc_lots: PushedQcLotSummary[];
  evidence_files: LotEvidenceFileDto[];
  created_at: string;
  updated_at: string;
}

export interface CreateInventoryLotRequest {
  item_id: string;
  lot_number: string;
  mfg_date?: string | null;
  expiry_date: string;
  open_vial_days?: number | null;
  initial_qty: number;
  unit_price?: number;
  qc_status?: LotQcStatus;
  ref_code?: string | null;
  reason?: string | null;
}

export interface UpdateInventoryLotRequest {
  mfg_date?: string | null;
  expiry_date?: string;
  open_vial_days?: number | null;
  unit_price?: number;
  qc_status?: LotQcStatus;
  reason?: string | null;
}

export interface PushToQcLotRequest {
  level: "L1" | "L2" | "L3";
  name?: string;
  department: string;
  manufacturer?: string;
}

export interface PushToQcLotResponse {
  qc_lot_id: string;
  inventory_lot_id: string;
  lot_number: string;
  name: string;
  level: "L1" | "L2" | "L3";
  department: string;
  closed_expiry_date: string;
  open_date: string | null;
  open_expiry_date: string | null;
}

export interface StockTransactionDto {
  id: string;
  tenant_id: string;
  lot_id: string;
  lot_number: string;
  item_id: string;
  sku_code: string;
  item_name: string;
  item_unit: string;
  tx_type: StockTxType;
  qty_delta: number;
  balance_after: number;
  /** Chỉ có khi tài khoản có cờ VIEW_INVENTORY_FINANCIAL. */
  unit_price_snapshot?: number;
  /** Chỉ có khi tài khoản có cờ VIEW_INVENTORY_FINANCIAL. */
  tx_total_value?: number;
  ref_code: string | null;
  actor_id: string;
  actor_name: string;
  actor_employee_code: string | null;
  reason: string | null;
  created_at: string;
}

export interface StockTransactionsListResponse {
  items: StockTransactionDto[];
  total: number;
  page: number;
  per_page: number;
}

export interface CreateStockTransactionRequest {
  recipient_name?: string | null;
  lot_id: string;
  tx_type: StockTxType;
  qty_delta: number;
  unit_price_snapshot?: number;
  open_vial_days_override?: number | null;
  ref_code?: string | null;
  reason?: string | null;
}

export interface CreateStockTransactionResponse {
  transaction: StockTransactionDto;
  lot_qty_on_hand: number;
  lot_open_date: string | null;
  lot_open_expiry_date: string | null;
}

// =============================================================================
// MOD-003-CAT — Danh mục Xét nghiệm, Lô QC, Chuỗi IQC, Mốc CLSI C24, Westgard & LIS Mapping
// =============================================================================

export type TestDataType = "QUANT" | "SEMI_QUANT" | "QUAL";
export type TeaSource = "CLIA" | "RICOS" | "BV" | "LAB" | "OTHER";
export type QcLevelCode = "L1" | "L2" | "L3";
export type ControlLimitSource =
  | "LAB_ESTABLISHED"
  | "MANUFACTURER"
  | "PEER_GROUP"
  | "CLONE_EP26A"
  | "CLSI_C24_SUGGESTED";

export type WestgardRuleCode =
  | "1_2s"
  | "1_3s"
  | "2_2s"
  | "R_4s"
  | "2of3_2s"
  | "3_1s"
  | "4_1s"
  | "6_x"
  | "8_x"
  | "9_x"
  | "10_x"
  | "12_x"
  | "7T";

export interface SemiQuantScaleConfig {
  levels: string[];
  tolerance_steps?: number;
}

export interface TestCatalogDto {
  id: string;
  tenant_id: string;
  code: string;
  name: string;
  department: string;
  data_type: TestDataType;
  unit: string | null;
  tea_percent: number | null;
  tea_source: TeaSource | null;
  decimal_places: number;
  ref_range_json: Record<string, unknown>;
  semi_quant_scale_json: SemiQuantScaleConfig | null;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreateTestCatalogRequest {
  code: string;
  name: string;
  department?: string;
  data_type?: TestDataType;
  unit?: string | null;
  tea_percent?: number | null;
  tea_source?: TeaSource | null;
  decimal_places?: number;
  ref_range_json?: Record<string, unknown>;
  semi_quant_scale_json?: SemiQuantScaleConfig | null;
  is_active?: boolean;
}

export interface UpdateTestCatalogRequest {
  name?: string;
  department?: string;
  data_type?: TestDataType;
  unit?: string | null;
  tea_percent?: number | null;
  tea_source?: TeaSource | null;
  decimal_places?: number;
  ref_range_json?: Record<string, unknown>;
  semi_quant_scale_json?: SemiQuantScaleConfig | null;
  is_active?: boolean;
}

export interface QcLotDto {
  id: string;
  tenant_id: string;
  inventory_lot_id: string | null;
  from_inventory: boolean;
  inventory_qty_on_hand: number | null;
  inventory_qc_status: string | null;
  lot_number: string;
  name: string;
  department: string;
  manufacturer: string | null;
  level: QcLevelCode;
  closed_expiry_date: string;
  open_date: string | null;
  open_expiry_date: string | null;
  effective_expiry_date: string;
  days_until_expiry: number;
  expiry_status: ExpiryStatus;
  is_expired: boolean;
  is_active: boolean;
  chains_count: number;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface CreateQcLotRequest {
  inventory_lot_id?: string | null;
  lot_number: string;
  name: string;
  department?: string;
  manufacturer?: string | null;
  level: QcLevelCode;
  closed_expiry_date: string;
  open_date?: string | null;
  open_expiry_date?: string | null;
  is_active?: boolean;
}

export interface UpdateQcLotRequest {
  name?: string;
  department?: string;
  manufacturer?: string | null;
  level?: QcLevelCode;
  closed_expiry_date?: string;
  open_date?: string | null;
  open_expiry_date?: string | null;
  is_active?: boolean;
}

export interface CloneChainTrialInput {
  source_chain_id: string;
  values: number[];
  filter_outliers_3sd?: boolean;
  create_draft_limit?: boolean;
}

export interface CloneQcLotRequest {
  new_lot_number: string;
  new_name?: string | null;
  closed_expiry_date: string;
  open_date?: string | null;
  open_expiry_date?: string | null;
  manufacturer?: string | null;
  inventory_lot_id?: string | null;
  copy_chains?: boolean;
  copy_westgard_configs?: boolean;
  trial_runs?: CloneChainTrialInput[];
}

export interface CloneChainEp26aSummary {
  source_chain_id: string;
  new_chain_id: string;
  test_code: string;
  test_name: string;
  old_mean: number | null;
  new_mean: number | null;
  new_sd: number | null;
  new_cv_pct: number | null;
  n_input: number;
  n_used: number;
  outliers_removed: number;
  bias_abs: number | null;
  bias_pct: number | null;
  low_n_warning: boolean;
  created_limit_id: string | null;
}

export interface CloneQcLotResponse {
  new_lot: QcLotDto;
  cloned_chains_count: number;
  cloned_westgard_count: number;
  ep26a_summaries: CloneChainEp26aSummary[];
}

export interface ActiveControlLimitSummary {
  id: string;
  effective_from: string;
  effective_to: string | null;
  target_mean: number;
  target_sd: number;
  cv_pct: number | null;
  lower_2sd: number;
  upper_2sd: number;
  lower_3sd: number;
  upper_3sd: number;
  source_type: ControlLimitSource;
  in_use_runs_count: number;
  is_locked_by_runs: boolean;
}

export interface IqcChainDto {
  id: string;
  tenant_id: string;
  equipment_id: string;
  equipment_code: string;
  equipment_name: string;
  test_id: string;
  test_code: string;
  test_name: string;
  data_type: TestDataType;
  unit: string | null;
  tea_percent: number | null;
  decimal_places: number;
  semi_quant_scale_json: SemiQuantScaleConfig | null;
  qc_lot_id: string;
  lot_number: string;
  level_no: number;
  method_name: string | null;
  is_active: boolean;
  active_limit: ActiveControlLimitSummary | null;
  westgard_rules_count: number;
  across_level_enabled: boolean;
  auto_sigma_mode: boolean;
  version: number;
  created_at: string;
  updated_at: string;
}

export interface CreateIqcChainRequest {
  equipment_id: string;
  test_id: string;
  qc_lot_id: string;
  level_no?: number;
  method_name?: string | null;
  is_active?: boolean;
}

export interface UpdateIqcChainRequest {
  level_no?: number;
  method_name?: string | null;
  is_active?: boolean;
}

export interface ControlLimitDto {
  id: string;
  tenant_id: string;
  chain_id: string;
  effective_from: string;
  effective_to: string | null;
  target_mean: number;
  target_sd: number;
  cv_pct: number | null;
  lower_1sd: number;
  upper_1sd: number;
  lower_2sd: number;
  upper_2sd: number;
  lower_3sd: number;
  upper_3sd: number;
  source_type: ControlLimitSource;
  superseded_by_id: string | null;
  in_use_runs_count: number;
  is_locked_by_runs: boolean;
  created_by: string | null;
  created_at: string;
  updated_at: string;
}

export interface ClsiC24SuggestionDto {
  n_points: number;
  min_recommended_n: number;
  suggested_mean: number | null;
  suggested_sd: number | null;
  suggested_cv_pct: number | null;
  low_n_warning: boolean;
  ready: boolean;
}

export interface ControlLimitsListResponse {
  chain_id: string;
  items: ControlLimitDto[];
  clsi_c24_suggestion: ClsiC24SuggestionDto;
}

export interface CreateControlLimitRequest {
  effective_from: string;
  effective_to?: string | null;
  target_mean: number;
  target_sd: number;
  source_type?: ControlLimitSource;
}

export interface UpdateControlLimitRequest {
  effective_from?: string;
  effective_to?: string | null;
  target_mean?: number;
  target_sd?: number;
  source_type?: ControlLimitSource;
}

export interface WestgardConfigDto {
  id: string | null;
  chain_id: string;
  enabled_rules: WestgardRuleCode[];
  across_level_enabled: boolean;
  reset_on_lot_change: boolean;
  auto_sigma_mode: boolean;
  updated_at: string | null;
}

export interface UpsertWestgardConfigRequest {
  enabled_rules: WestgardRuleCode[];
  across_level_enabled: boolean;
  reset_on_lot_change: boolean;
  auto_sigma_mode: boolean;
}

export interface LisDeviceTestMapDto {
  id: string;
  tenant_id: string;
  equipment_id: string;
  equipment_code: string;
  equipment_name: string;
  lis_test_code: string;
  test_id: string;
  test_code: string;
  test_name: string;
  test_data_type: TestDataType;
  test_unit: string | null;
  decimal_places: number;
  qc_sample_pattern: string | null;
  conversion_factor: number;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreateLisMapRequest {
  equipment_id: string;
  lis_test_code: string;
  test_id: string;
  qc_sample_pattern?: string | null;
  conversion_factor?: number;
  is_active?: boolean;
}

export interface UpdateLisMapRequest {
  lis_test_code?: string;
  test_id?: string;
  qc_sample_pattern?: string | null;
  conversion_factor?: number;
  is_active?: boolean;
}

export interface LisUnmappedMessageDto {
  id: string;
  tenant_id: string;
  equipment_id: string;
  equipment_code: string;
  equipment_name: string;
  unmapped_code: string | null;
  raw_payload: string;
  parse_status: string;
  already_mapped: boolean;
  ingested_at: string;
  reprocessed_at: string | null;
}

export interface DryRunLisMapRequest {
  equipment_id: string;
  lis_test_code: string;
  raw_value: string;
  sample_id?: string | null;
}

export interface DryRunMatchedChainDto {
  chain_id: string;
  qc_lot_id: string;
  qc_lot_number: string;
  qc_lot_name: string;
  level_no: number;
  is_lot_expired: boolean;
  target_mean: number | null;
  target_sd: number | null;
  preview_z_score: number | null;
}

export interface DryRunLisMapResponse {
  matched: boolean;
  message: string;
  map_id: string | null;
  equipment_id: string;
  equipment_code: string;
  equipment_name: string;
  lis_test_code: string;
  test_id: string | null;
  test_code: string | null;
  test_name: string | null;
  test_data_type: TestDataType | null;
  test_unit: string | null;
  conversion_factor: number | null;
  decimal_places: number | null;
  raw_value: string;
  numeric_raw_value: number | null;
  converted_numeric: number | null;
  converted_display: string | null;
  scale_matched: boolean | null;
  qc_sample_pattern: string | null;
  sample_pattern_matched: boolean | null;
  matched_chains: DryRunMatchedChainDto[];
}


// =============================================================================
// MOD-011 — Sự cố, Sự không phù hợp (SKPH) & CAPA (XN.QTQL.025-BM.01)
// =============================================================================

export type CapaSourceType =
  | "IQC"
  | "EQA"
  | "EQUIPMENT"
  | "INVENTORY"
  | "ANALYTICAL"
  | "CLINICAL_2429"
  | "BIOSAFETY_OTHER";

export type CapaSubSource = "PRE_ANALYTICAL" | "ANALYTICAL" | "POST_ANALYTICAL";

export type CapaRiskLevel = "LOW" | "MEDIUM" | "HIGH" | "CRITICAL";

export type CapaStatus =
  | "NEW"
  | "ANALYZING"
  | "IN_PROGRESS"
  | "VERIFYING"
  | "CLOSED";

export type CapaEffectivenessStatus = "PENDING" | "EFFECTIVE" | "INEFFECTIVE";

export type CapaActionType = "CORRECTION" | "CORRECTIVE" | "PREVENTIVE";

export interface CapaStatusCounts {
  new: number;
  analyzing: number;
  in_progress: number;
  verifying: number;
  closed: number;
}

export interface CapaRiskCounts {
  low: number;
  medium: number;
  high: number;
  critical: number;
}

export interface CapaSummaryDto {
  total_open: number;
  overdue_count: number;
  waiting_verification: number;
  closed_this_month: number;
  by_status: CapaStatusCounts;
  by_risk: CapaRiskCounts;
}

export interface CapaAssigneeOptionDto {
  id: string;
  full_name: string;
  employee_code: string | null;
  role: RoleCode;
}

export interface CapaEvidenceDto {
  id: string;
  slot_code: string | null;
  file_name: string;
  mime_type: string;
  file_size_bytes: number;
  sha256: string;
  is_locked: boolean;
  uploaded_at: string;
}

export interface CapaActionDto {
  id: string;
  capa_id: string;
  action_type: CapaActionType;
  description: string;
  assignee_id: string | null;
  assignee_name: string | null;
  due_date: string | null;
  completed_at: string | null;
  is_overdue: boolean;
  created_at: string;
  updated_at: string;
}

export interface CapaFishbone5M {
  man?: string;
  machine?: string;
  material?: string;
  method?: string;
  environment?: string;
}

export interface CapaReopenEntry {
  reopened_at: string;
  reopened_by: string;
  reopened_role: string;
  target_status: string;
  reason: string;
}

export interface CapaRootCauseJson {
  five_why?: string[];
  fishbone_5m?: CapaFishbone5M;
  root_cause_summary?: string;
  effectiveness_note?: string;
  recurrence_check?: string;
  approved_by?: string;
  approved_at?: string;
  reopen_history?: CapaReopenEntry[];
}

export interface CapaIncidentDto {
  id: string;
  tenant_id: string;
  ticket_code: string;
  title: string;
  department: string | null;
  source_type: CapaSourceType;
  sub_source: CapaSubSource | null;
  source_ref_id: string | null;
  equipment_id: string | null;
  equipment_code: string | null;
  equipment_name: string | null;
  inventory_lot_id: string | null;
  inventory_lot_number: string | null;
  qc_lot_id: string | null;
  risk_level: CapaRiskLevel;
  status: CapaStatus;
  description: string;
  immediate_action: string | null;
  occurred_at: string | null;
  assignee_id: string | null;
  assignee_name: string | null;
  due_date: string | null;
  is_overdue: boolean;
  part_a_json: Record<string, unknown>;
  part_b_root_cause_json: CapaRootCauseJson | null;
  effectiveness_status: CapaEffectivenessStatus | null;
  followup_ticket_id: string | null;
  closed_at: string | null;
  integrity_hash: string | null;
  created_by: string | null;
  created_by_name: string | null;
  actions_count: number;
  completed_actions_count: number;
  evidence_count: number;
  created_at: string;
  updated_at: string;
}

export interface CapaIncidentDetailDto extends CapaIncidentDto {
  actions: CapaActionDto[];
  evidence_files: CapaEvidenceDto[];
}

export interface CapaIncidentsListResponse {
  items: CapaIncidentDto[];
  total: number;
  summary: CapaSummaryDto;
}

export interface CreateCapaIncidentRequest {
  title: string;
  source_type: CapaSourceType;
  sub_source?: CapaSubSource | null;
  department?: string | null;
  risk_level?: CapaRiskLevel;
  description: string;
  immediate_action?: string | null;
  occurred_at?: string | null;
  equipment_id?: string | null;
  inventory_lot_id?: string | null;
  qc_lot_id?: string | null;
  assignee_id?: string | null;
  due_date?: string | null;
}

export interface UpdateCapaIncidentRequest {
  title?: string;
  source_type?: CapaSourceType;
  sub_source?: CapaSubSource | null;
  department?: string | null;
  risk_level?: CapaRiskLevel;
  description?: string;
  immediate_action?: string | null;
  equipment_id?: string | null;
  inventory_lot_id?: string | null;
  qc_lot_id?: string | null;
  assignee_id?: string | null;
  due_date?: string | null;
  part_b_root_cause_json?: CapaRootCauseJson;
  effectiveness_status?: CapaEffectivenessStatus | null;
  followup_ticket_id?: string | null;
}

export interface TransitionCapaRequest {
  target_status: CapaStatus;
  effectiveness_status?: "EFFECTIVE" | "INEFFECTIVE";
  effectiveness_note?: string;
  recurrence_check?: string;
  reopen_reason?: string;
}

export interface CreateCapaActionRequest {
  action_type: CapaActionType;
  description: string;
  assignee_id?: string | null;
  due_date?: string | null;
}

export interface UpdateCapaActionRequest {
  action_type?: CapaActionType;
  description?: string;
  assignee_id?: string | null;
  due_date?: string | null;
  completed?: boolean;
}

// =============================================================================
// MOD-003 (/iqc) — Vận hành Nội kiểm IQC (Gói 1A / 1B)
// =============================================================================

export type IqcAutoSource = "LIS_AUTO" | "ANALYZER_AUTO";
export type IqcRunSource = "MANUAL" | "EXCEL" | IqcAutoSource;
export type IqcRunStatus = "PASS" | "WARNING" | "REJECT";
export type IqcViolationSeverity = "WARNING" | "REJECT";
export type IqcViolationScope = "WITHIN_LEVEL" | "ACROSS_LEVEL";

export interface IqcStepTargetDto {
  levels: string[];
  expected: string;
  tolerance_steps: number;
}

export interface IqcTargetDto {
  id: string;
  effective_from: string;
  effective_to: string | null;
  target_mean: number | null;
  target_sd: number | null;
  tea_percent: number | null;
  step_target: IqcStepTargetDto | null;
}

export interface IqcOperationalChainDto {
  id: string;
  equipment_id: string;
  equipment_name: string;
  test_id: string;
  test_code: string;
  test_name: string;
  data_type: TestDataType;
  unit: string | null;
  qc_lot_id: string;
  lot_number: string;
  level_no: 1 | 2 | 3;
  method_name: string | null;
  target: IqcTargetDto | null;
  across_level_enabled: boolean;
  reset_on_lot_change: boolean;
  auto_sigma_mode: boolean;
  has_run_today: boolean;
  is_active_on_day?: boolean;
}

export interface IqcActiveChainsResponse {
  on: string;
  items: IqcOperationalChainDto[];
}

export interface RecordIqcRunPointInput {
  chain_id: string;
  value?: number;
  qual_value?: string;
}

export interface RecordIqcRunRequest {
  measured_at?: string;
  source?: "MANUAL" | "EXCEL";
  across_level?: boolean;
  points: RecordIqcRunPointInput[];
  review_key?: string;
}

export interface IqcGradedViolationDto {
  id: string;
  rule_code: string;
  severity: IqcViolationSeverity;
  scope: IqcViolationScope;
}

export interface IqcGradedPointDto {
  id: string;
  chain_id: string;
  level_no: number;
  target: IqcTargetDto;
  value: number | null;
  qual_value: string | null;
  z_score: number | null;
  status: IqcRunStatus;
  violations: IqcGradedViolationDto[];
  sigma_frequency_warning: boolean;
}

export interface IqcRunResultDto {
  batch_id: string;
  status: IqcRunStatus;
  measured_at: string;
  points: IqcGradedPointDto[];
  review_key: string;
}

export type IqcWorklistPreviewDto = { result: IqcRunResultDto } | { error: string };

export interface IqcFilterChainDto {
  equipment_id: string;
  equipment_name: string;
  test_id: string;
  test_code: string;
  test_name: string;
  qc_lot_id: string;
  lot_number: string;
}

export interface IqcSharedFilters {
  equipment_id?: string;
  test_id?: string;
  qc_lot_id?: string;
}

export interface IqcHistoryQuery extends IqcSharedFilters {
  from: string;
  to: string;
  source?: IqcRunSource;
  status?: IqcRunStatus;
  before_at?: string;
  before_id?: string;
}

export interface IqcHistoryPointDto {
  id: string;
  chain_id: string;
  qc_lot_id: string;
  lot_number: string;
  level_no: 1 | 2 | 3;
  value: number | null;
  qual_value: string | null;
  z_score: number | null;
  status: IqcRunStatus;
  is_excluded: boolean;
  is_locked: boolean;
  is_hard_locked: boolean;
  violations: IqcChartViolationDto[];
}

export interface IqcHistoryBatchDto {
  batch_id: string;
  created_at: string;
  measured_at: string;
  equipment_id: string;
  equipment_name: string;
  test_id: string;
  test_code: string;
  test_name: string;
  method_name: string | null;
  data_type: IqcOperationalChainDto["data_type"];
  source: string;
  status: IqcRunStatus;
  actor_name: string | null;
  points: IqcHistoryPointDto[];
}

export interface IqcHistoryResponse {
  items: IqcHistoryBatchDto[];
  filter_chains: IqcFilterChainDto[];
  next_cursor: { before_at: string; before_id: string } | null;
}

export interface IqcStagedBatchDto {
  id: string;
  source: IqcAutoSource;
  equipment_name: string;
  test_code: string;
  test_name: string;
  method_name: string | null;
  measured_at: string;
  points: Pick<IqcHistoryPointDto,
    "chain_id" | "level_no" | "lot_number" | "value" | "qual_value">[];
}

export interface IqcInboxResponse {
  connected: boolean;
  items: IqcStagedBatchDto[];
  next_cursor: { after_at: string; after_id: string } | null;
}

export interface IqcChartViolationDto {
  id: string;
  rule_code: string;
  severity: IqcViolationSeverity;
  scope: IqcViolationScope;
  capa_ticket_id: string | null;
  capa_ticket_code: string | null;
}

export interface IqcChartPointDto {
  id: string;
  batch_id: string;
  control_limit_id: string;
  level_no: number;
  value: number | null;
  qual_value: string | null;
  z_score: number | null;
  status: string;
  source: string;
  measured_at: string;
  actor_name: string | null;
  is_excluded: boolean;
  exclude_reason: string | null;
  corrective_note: string | null;
  is_locked: boolean;
  violations: IqcChartViolationDto[];
}

export interface IqcChartCursorDto {
  after_at: string;
  after_id: string;
}

export interface IqcChartSeriesDto {
  chain_id: string;
  equipment_id: string;
  equipment_name: string;
  test_id: string;
  test_code: string;
  test_name: string;
  method_name: string | null;
  qc_lot_id: string;
  lot_number: string;
  level_no: 1 | 2 | 3;
  data_type: TestDataType;
  unit: string | null;
  reset_on_lot_change: boolean;
  targets: IqcTargetDto[];
  points: IqcChartPointDto[];
  next_cursor: IqcChartCursorDto | null;
}

export interface IqcChartResponse {
  chain_id: string | null;
  data_type: TestDataType | "";
  unit: string | null;
  targets: IqcTargetDto[];
  points: IqcChartPointDto[];
  next_cursor: IqcChartCursorDto | null;
  series?: IqcChartSeriesDto[];
}

export interface UpdateIqcNoteRequest {
  corrective_note: string;
}

export interface UpdateIqcNoteResponse {
  id: string;
  corrective_note: string;
}

export interface IqcCapaLinkDto {
  id: string;
  ticket_code: string;
  iqc_batch_id: string;
}

export interface CreateStepTargetRequest {
  effective_from: string;
  effective_to?: string | null;
  target: IqcStepTargetDto;
}

// =============================================================================
// MOD-003 (/iqc) — Gói 2A / 2B: Thống kê chuyên sâu, Chốt sổ, Lịch/Hard-Lock,
// Tách chiết mẫu nội kiểm (Aliquoting) & Đánh giá IQC Định tính (Vạch C/T)
// =============================================================================

export type SigmaTier =
  | "WORLD_CLASS"
  | "EXCELLENT"
  | "GOOD"
  | "MARGINAL"
  | "UNACCEPTABLE";

export type SigmaReasonCode =
  | "NON_QUANTITATIVE"
  | "INSUFFICIENT_DATA_N_LT_2"
  | "MISSING_TARGET_VALUE"
  | "ZERO_TARGET_VALUE"
  | "ZERO_OBSERVED_MEAN"
  | "ZERO_CV"
  | "MISSING_TEA"
  | "NON_FINITE_RESULT"
  | "CALCULATION_ERROR";

export type SigmaConfidence = "STANDARD" | "PROVISIONAL";

export interface SigmaRecommendationDto {
  rules: string[];
  qc_levels_per_run: [number, number] | null;
  max_patient_samples_between_qc: number | null;
  frequency_note: string;
  confidence: SigmaConfidence;
  method_inadequate: boolean;
  missing_input: boolean;
}

export interface ChainSigmaMetricsDto {
  chain_id: string;
  equipment_id: string;
  equipment_name: string;
  test_id: string;
  test_code: string;
  test_name: string;
  department: string;
  unit: string | null;
  qc_lot_id: string;
  lot_number: string;
  level_no: number;
  method_name: string | null;
  data_type: TestDataType | string;
  n: number;
  n_excluded: number;
  n_warning: number;
  n_reject: number;
  low_n_warning: boolean;
  insufficient_data: boolean;
  target_mean: number | null;
  target_sd: number | null;
  observed_mean: number | null;
  observed_sd: number | null;
  cv_percent: number | null;
  bias_abs: number | null;
  bias_percent: number | null;
  tea_percent: number | null;
  te_percent: number | null;
  meets_tea: boolean | null;
  sigma: number | null;
  sigma_tier: SigmaTier | null;
  sigma_reason: SigmaReasonCode | string | null;
  sigma_reason_message: string | null;
  recommendation: SigmaRecommendationDto;
}

export interface SixSigmaSummaryDto {
  total_chains: number;
  evaluated_chains: number;
  world_class: number;
  excellent: number;
  good: number;
  marginal: number;
  unacceptable: number;
  uncomputable: number;
}

export interface SixSigmaQuery {
  period_ym?: string;
  from?: string;
  to?: string;
  department?: string;
  equipment_id?: string;
  test_id?: string;
  qc_lot_id?: string;
  chain_id?: string;
}

export interface SixSigmaResponse {
  from: string;
  to: string;
  period_ym: string | null;
  summary: SixSigmaSummaryDto;
  items: ChainSigmaMetricsDto[];
}

export interface CusumQuery {
  chain_id: string;
  period_ym?: string;
  from?: string;
  to?: string;
  k?: number;
  h?: number;
  limit?: number;
}

export type CusumSignal =
  | "CUSUM_POS_SHIFT"
  | "CUSUM_NEG_SHIFT"
  | "CUSUM_BOTH_SHIFT";

export interface CusumPointDto {
  run_id: string;
  measured_at: string;
  value: number | null;
  z_score: number;
  s_h: number;
  s_l: number;
  pos_shift: boolean;
  neg_shift: boolean;
  signal: CusumSignal | null;
}

export interface CusumResponse {
  chain_id: string;
  equipment_name: string;
  test_code: string;
  test_name: string;
  lot_number: string;
  level_no: number;
  from: string;
  to: string;
  period_ym: string | null;
  k: number;
  h: number;
  total_points: number;
  pos_shift_count: number;
  neg_shift_count: number;
  max_s_h: number;
  max_s_l: number;
  has_signal: boolean;
  points: CusumPointDto[];
}

export type YoudenPairingMode = "AUTO" | "BATCH" | "DAY";
export type YoudenDominantError = "NONE" | "SYSTEMATIC" | "RANDOM" | "MIXED";

export interface YoudenQuery {
  chain_x_id: string;
  chain_y_id: string;
  period_ym?: string;
  from?: string;
  to?: string;
  pairing?: YoudenPairingMode;
  limit?: number;
}

export interface YoudenChainInfoDto {
  chain_id: string;
  equipment_id: string;
  equipment_name: string;
  test_id: string;
  test_code: string;
  test_name: string;
  lot_number: string;
  level_no: number;
}

export interface YoudenPointDto {
  run_x_id: string;
  run_y_id: string;
  batch_id: string | null;
  measured_at: string;
  pair_mode: "BATCH" | "DAY";
  value_x: number | null;
  value_y: number | null;
  z_x: number;
  z_y: number;
  within_2sd: boolean;
  within_3sd: boolean;
  diagonal_distance: number;
}

export interface YoudenSummaryDto {
  total_pairs: number;
  within_2sd_count: number;
  within_3sd_count: number;
  outside_3sd_count: number;
  mean_x: number | null;
  mean_y: number | null;
  mean_abs_diagonal_distance: number | null;
  dominant_error: YoudenDominantError;
}

export interface YoudenResponse {
  chain_x: YoudenChainInfoDto;
  chain_y: YoudenChainInfoDto;
  pairing: YoudenPairingMode;
  from: string;
  to: string;
  period_ym: string | null;
  summary: YoudenSummaryDto;
  points: YoudenPointDto[];
}

export interface OpSpecsQuery {
  chain_id: string;
  period_ym?: string;
  from?: string;
  to?: string;
}

export interface OpSpecsLineDto {
  sigma_level: number;
  label: string;
  cv_intercept: number;
  bias_intercept: number;
  points: [[number, number], [number, number]];
}

export interface OpSpecsPointDto {
  cv_percent: number;
  bias_abs_percent: number;
  sigma: number;
  sigma_tier: SigmaTier;
  bias_limit_at_6_sigma: number;
  within_6_sigma: boolean;
}

export interface OpSpecsResponse {
  chain_id: string;
  equipment_name: string;
  test_code: string;
  test_name: string;
  lot_number: string;
  level_no: number;
  from: string;
  to: string;
  period_ym: string | null;
  n: number;
  n_excluded: number;
  low_n_warning: boolean;
  cv_percent: number | null;
  bias_percent: number | null;
  tea_percent: number | null;
  sigma: number | null;
  sigma_tier: SigmaTier | null;
  sigma_reason: SigmaReasonCode | string | null;
  sigma_reason_message: string | null;
  axis_cv_max: number | null;
  axis_bias_max: number | null;
  operating_point: OpSpecsPointDto | null;
  sigma_lines: OpSpecsLineDto[];
  recommendation: SigmaRecommendationDto;
}

// Chốt sổ tháng bất biến
export type MonthLockStatus = "OPEN" | "LOCKED" | "REOPENED";
export type SnapshotApprovalStatus = "OPEN" | "QA_CHECKED" | "LOCKED";

export interface MonthLockRecordDto {
  id: string;
  department: string;
  period_ym: string;
  status: MonthLockStatus;
  qa_checked_by: string | null;
  qa_checked_by_name: string | null;
  qa_checked_at: string | null;
  locked_by: string | null;
  locked_by_name: string | null;
  locked_at: string | null;
  reopened_by: string | null;
  reopened_by_name: string | null;
  reopen_reason: string | null;
  integrity_hash: string | null;
  lock_note: string | null;
  summary_snapshot: Record<string, unknown>;
  updated_at: string;
}

export interface MonthPeriodSummaryDto {
  total_chains: number;
  total_runs: number;
  total_excluded: number;
  total_warning: number;
  total_reject: number;
  unresolved_reject_count: number;
  pending_staging_count: number;
  total_qualitative_records: number;
  draft_qualitative_count: number;
  sigma_breakdown: SixSigmaSummaryDto;
}

export interface MonthPreviewChainItemDto extends ChainSigmaMetricsDto {
  snapshot_status: SnapshotApprovalStatus;
  snapshot_id: string | null;
}

export interface MonthPreviewResponse {
  department: string;
  period_ym: string;
  from: string;
  to: string;
  lock_status: MonthLockStatus;
  lock_record: MonthLockRecordDto | null;
  summary: MonthPeriodSummaryDto;
  chains: MonthPreviewChainItemDto[];
}

export interface MonthLocksQuery {
  department?: string;
  year?: number;
  status?: MonthLockStatus;
  limit?: number;
}

export interface MonthLocksResponse {
  items: MonthLockRecordDto[];
}

export interface QaCheckMonthRequest {
  department: string;
  period_ym: string;
  note?: string;
}

export interface LockMonthRequest {
  department: string;
  period_ym: string;
  lock_note?: string;
}

export interface ReopenMonthRequest {
  department: string;
  period_ym: string;
  reason: string;
}

export interface MonthActionResponse {
  lock_record: MonthLockRecordDto;
  snapshots_count: number;
  affected_runs_count: number;
  summary: MonthPeriodSummaryDto;
}

// Tab 4 — Lịch chạy IQC & Hard-Lock
export type IqcScheduleFrequency = "PER_SHIFT" | "DAILY" | "WEEKLY" | "CUSTOM";
export type IqcComplianceStatus =
  | "PASS"
  | "WARNING"
  | "REJECT"
  | "OVERDUE"
  | "PENDING";
export type HardLockTrigger = "REJECT" | "MANUAL" | "OVERDUE";
export type HardLockUnlockMode = "STANDARD" | "EMERGENCY";
export type HardLockLastUnlockMode = "PASS_RERUN" | "CAPA_LINKED" | "EMERGENCY";
export type HardLockEventType =
  | "LOCKED_AUTO_REJECT"
  | "LOCKED_MANUAL"
  | "LOCKED_AUTO_OVERDUE"
  | "UNLOCKED_PASS_RERUN"
  | "UNLOCKED_CAPA"
  | "UNLOCKED_EMERGENCY";

export interface IqcShiftRuleDto {
  shifts?: string[];
  weekdays?: number[];
}

export interface IqcScheduleItemDto {
  id: string;
  equipment_id: string;
  equipment_code: string;
  equipment_name: string;
  chain_id: string;
  test_id: string;
  test_code: string;
  test_name: string;
  department: string;
  qc_lot_id: string;
  lot_number: string;
  level_no: number;
  frequency: IqcScheduleFrequency;
  shift_rule: IqcShiftRuleDto;
  grace_minutes: number;
  is_active: boolean;
  hard_lock_enabled: boolean;
  auto_lock_on_reject: boolean;
  auto_lock_on_overdue: boolean;
  hard_lock_active: boolean;
  hard_locked_at: string | null;
  hard_lock_reason: string | null;
  hard_lock_trigger: HardLockTrigger | null;
  hard_lock_run_id: string | null;
  hard_locked_by: string | null;
  hard_locked_by_name: string | null;
  last_unlocked_at: string | null;
  last_unlocked_by: string | null;
  last_unlocked_by_name: string | null;
  last_unlock_mode: HardLockLastUnlockMode | null;
  last_unlock_reason: string | null;
  last_unlock_run_id: string | null;
  last_unlock_capa_id: string | null;
  emergency_unlocked_by: string | null;
  emergency_unlock_reason: string | null;
  emergency_unlocked_at: string | null;
  notes: string | null;
  created_at: string;
  updated_at: string;
}

export interface HardLockEventDto {
  id: string;
  schedule_id: string;
  equipment_id: string;
  equipment_name: string;
  chain_id: string;
  test_code: string;
  level_no: number;
  event_type: HardLockEventType;
  reason: string;
  trigger_run_id: string | null;
  resolution_run_id: string | null;
  capa_ticket_id: string | null;
  actor_id: string;
  actor_name: string | null;
  created_at: string;
}

export interface ListIqcSchedulesQuery {
  equipment_id?: string;
  test_id?: string;
  chain_id?: string;
  department?: string;
  is_active?: boolean;
  hard_lock_active?: boolean;
}

export interface ListIqcSchedulesResponse {
  items: IqcScheduleItemDto[];
}

export interface CreateIqcScheduleRequest {
  chain_id: string;
  frequency?: IqcScheduleFrequency;
  shift_rule?: IqcShiftRuleDto;
  grace_minutes?: number;
  hard_lock_enabled?: boolean;
  auto_lock_on_reject?: boolean;
  auto_lock_on_overdue?: boolean;
  is_active?: boolean;
  notes?: string;
}

export interface UpdateIqcScheduleRequest {
  frequency?: IqcScheduleFrequency;
  shift_rule?: IqcShiftRuleDto;
  grace_minutes?: number;
  hard_lock_enabled?: boolean;
  auto_lock_on_reject?: boolean;
  auto_lock_on_overdue?: boolean;
  is_active?: boolean;
  notes?: string;
}

export interface IqcComplianceQuery {
  on?: string;
  department?: string;
  equipment_id?: string;
}

export interface IqcComplianceItemDto {
  schedule_id: string;
  equipment_id: string;
  equipment_code: string;
  equipment_name: string;
  chain_id: string;
  test_id: string;
  test_code: string;
  test_name: string;
  department: string;
  lot_number: string;
  level_no: number;
  frequency: IqcScheduleFrequency;
  grace_minutes: number;
  hard_lock_enabled: boolean;
  hard_lock_active: boolean;
  required_runs: number;
  due_runs_by_now: number;
  completed_runs: number;
  compliance_status: IqcComplianceStatus;
  latest_run_id: string | null;
  latest_run_status: string | null;
  latest_measured_at: string | null;
  next_due_time: string | null;
}

export interface IqcComplianceSummaryDto {
  total: number;
  pass: number;
  warning: number;
  reject: number;
  overdue: number;
  pending: number;
  hard_locked: number;
}

export interface IqcComplianceResponse {
  on: string;
  evaluated_at: string;
  summary: IqcComplianceSummaryDto;
  items: IqcComplianceItemDto[];
}

export interface ListHardLocksQuery {
  equipment_id?: string;
  chain_id?: string;
  only_active?: boolean;
  include_events?: boolean;
  events_limit?: number;
}

export interface HardLocksResponse {
  active_count: number;
  locks: IqcScheduleItemDto[];
  recent_events: HardLockEventDto[];
}

export interface ManualHardLockRequest {
  schedule_id?: string;
  chain_id?: string;
  reason: string;
  trigger_run_id?: string;
}

export interface EvaluateOverdueRequest {
  on?: string;
  equipment_id?: string;
  schedule_id?: string;
}

export interface EvaluateOverdueResponse {
  on: string;
  evaluated_at: string;
  locked_count: number;
  locked_schedule_ids: string[];
  events: HardLockEventDto[];
}

export interface UnlockHardLockRequest {
  schedule_id: string;
  mode?: HardLockUnlockMode;
  reason: string;
  resolution_run_id?: string;
  capa_ticket_id?: string;
}

export interface HardLockActionResponse {
  schedule: IqcScheduleItemDto;
  event: HardLockEventDto;
}

export interface HardLockPolicyDto {
  enabled: boolean;
  reason: string | null;
  updated_by: string | null;
  updated_by_name: string | null;
  updated_at: string | null;
}

export interface UpdateHardLockPolicyRequest {
  enabled: boolean;
  reason?: string;
}

// Tab 5 — Tách chiết mẫu nội kiểm (Aliquoting) & IQC Định tính (Vạch C/T)
export type AliquotSourceType =
  | "EQA_SAMPLE"
  | "REFERENCE_MATERIAL"
  | "IN_HOUSE_POOL";
export type AliquotBatchStatus = "ACTIVE" | "COMPLETED" | "ARCHIVED";
export type AliquotSampleRole = "POSITIVE" | "NEGATIVE" | "MIXED";
export type AliquotTubeControlType = "POSITIVE" | "NEGATIVE";
export type AliquotTubeStatus = "AVAILABLE" | "USED" | "DISCARDED" | "EXPIRED";

export interface AliquotBatchSummaryDto {
  id: string;
  batch_code: string;
  source_type: AliquotSourceType;
  eqa_provider: string;
  eqa_round_code: string;
  eqa_result_date: string | null;
  retest_reagent_name: string;
  retest_reagent_lot: string | null;
  retest_reagent_expiry: string | null;
  aliquot_date: string;
  expiry_date: string | null;
  performed_by: string;
  performed_by_name: string | null;
  equipment_id: string | null;
  equipment_name: string | null;
  test_id: string | null;
  test_code: string | null;
  test_name: string | null;
  department: string;
  centrifuge_rpm: number | null;
  centrifuge_minutes: number | null;
  aliquot_volume_ul: number | null;
  storage_temp_c: number | null;
  process_notes: string | null;
  extra_params_json: Record<string, unknown>;
  status: AliquotBatchStatus;
  comparisons_count: number;
  total_tubes: number;
  available_tubes: number;
  used_tubes: number;
  discarded_tubes: number;
  expired_tubes: number;
  created_at: string;
  updated_at: string;
}

export interface AliquotComparisonDto {
  id: string;
  batch_id: string;
  eqa_sample_code: string;
  sample_role: AliquotSampleRole;
  provider_result: string;
  retest_result: string;
  is_concordant: boolean;
  positive_tube_count: number;
  negative_tube_count: number;
  notes: string | null;
  created_at: string;
  updated_at: string;
}

export interface AliquotTubeDto {
  id: string;
  batch_id: string;
  batch_code: string | null;
  comparison_id: string | null;
  eqa_sample_code: string;
  control_type: AliquotTubeControlType;
  seq_no: number;
  tube_code: string;
  volume_ul: number | null;
  storage_location: string | null;
  expiry_date: string | null;
  status: AliquotTubeStatus;
  used_at: string | null;
  used_by: string | null;
  used_by_name: string | null;
  used_in_qual_record_id: string | null;
  used_in_record_code: string | null;
  status_note: string | null;
  created_at: string;
  updated_at: string;
}

export interface AliquotBatchDetailResponse {
  batch: AliquotBatchSummaryDto;
  comparisons: AliquotComparisonDto[];
  tubes: AliquotTubeDto[];
}

export interface AliquotComparisonInput {
  eqa_sample_code: string;
  sample_role?: AliquotSampleRole;
  provider_result: string;
  retest_result: string;
  is_concordant?: boolean;
  positive_tube_count?: number;
  negative_tube_count?: number;
  notes?: string;
}

export interface ListAliquotBatchesQuery {
  department?: string;
  source_type?: AliquotSourceType;
  status?: AliquotBatchStatus;
  equipment_id?: string;
  test_id?: string;
  search?: string;
  limit?: number;
}

export interface ListAliquotBatchesResponse {
  items: AliquotBatchSummaryDto[];
}

export interface CreateAliquotBatchRequest {
  batch_code?: string;
  source_type?: AliquotSourceType;
  eqa_provider: string;
  eqa_round_code: string;
  eqa_result_date?: string;
  retest_reagent_name: string;
  retest_reagent_lot?: string;
  retest_reagent_expiry?: string;
  aliquot_date: string;
  expiry_date?: string;
  equipment_id?: string;
  test_id?: string;
  department?: string;
  centrifuge_rpm?: number;
  centrifuge_minutes?: number;
  aliquot_volume_ul?: number;
  storage_temp_c?: number;
  process_notes?: string;
  extra_params_json?: Record<string, unknown>;
  comparisons?: AliquotComparisonInput[];
  auto_generate_tubes?: boolean;
  storage_location?: string;
}

export interface UpdateAliquotBatchRequest {
  eqa_result_date?: string;
  retest_reagent_name?: string;
  retest_reagent_lot?: string;
  retest_reagent_expiry?: string;
  expiry_date?: string;
  centrifuge_rpm?: number;
  centrifuge_minutes?: number;
  aliquot_volume_ul?: number;
  storage_temp_c?: number;
  process_notes?: string;
  extra_params_json?: Record<string, unknown>;
  status?: AliquotBatchStatus;
  comparisons?: AliquotComparisonInput[];
}

export interface GenerateTubeSpecInput {
  comparison_id?: string;
  eqa_sample_code?: string;
  positive_count?: number;
  negative_count?: number;
  volume_ul?: number;
  storage_location?: string;
  expiry_date?: string;
}

export interface GenerateTubesRequest {
  items?: GenerateTubeSpecInput[];
}

export interface GenerateTubesResponse {
  batch_id: string;
  generated_count: number;
  tubes: AliquotTubeDto[];
}

export interface ListAliquotTubesQuery {
  batch_id?: string;
  status?: AliquotTubeStatus;
  control_type?: AliquotTubeControlType;
  eqa_sample_code?: string;
  search?: string;
  only_usable?: boolean;
  limit?: number;
}

export interface ListAliquotTubesResponse {
  total: number;
  items: AliquotTubeDto[];
}

export interface UpdateAliquotTubeStatusRequest {
  status: AliquotTubeStatus;
  status_note?: string;
  storage_location?: string;
}

// Phiếu đánh giá IQC Định tính (Vạch C/T)
export type QualControlType =
  | "POSITIVE"
  | "NEGATIVE"
  | "INTERNAL_CONTROL"
  | "OTHER";
export type QualControlLineC = "PRESENT" | "ABSENT" | "INVALID" | "NA";
export type QualTestLineT =
  | "POSITIVE"
  | "NEGATIVE"
  | "WEAK_POSITIVE"
  | "INVALID"
  | "NA";
export type QualConclusion = "PASS" | "FAIL";
export type QualApprovalStatus = "DRAFT" | "APPROVED";

export interface QualReadingDto {
  id: string;
  line_order: number;
  control_type: QualControlType;
  control_code: string | null;
  control_line_c: QualControlLineC;
  test_line_t: QualTestLineT;
  observed_result: string;
  expected_result: string | null;
  is_pass: boolean;
  notes: string | null;
}

export interface QualReadingInput {
  line_order?: number;
  control_type: QualControlType;
  control_code?: string;
  control_line_c: QualControlLineC;
  test_line_t: QualTestLineT;
  observed_result: string;
  expected_result?: string;
  is_pass: boolean;
  notes?: string;
}

export interface QualRecordSummaryDto {
  id: string;
  record_code: string;
  performed_date: string;
  performed_at: string;
  department: string;
  equipment_id: string | null;
  equipment_name: string | null;
  test_id: string | null;
  test_code: string | null;
  test_name: string | null;
  qc_lot_id: string | null;
  lot_number: string | null;
  reagent_name: string;
  reagent_lot: string;
  reagent_expiry_date: string;
  control_source: string;
  negative_control_code: string | null;
  negative_aliquot_tube_id: string | null;
  positive_control_code: string | null;
  positive_aliquot_tube_id: string | null;
  conclusion: QualConclusion;
  approval_status: QualApprovalStatus;
  performed_by: string;
  performed_by_name: string | null;
  reviewed_by: string | null;
  reviewed_by_name: string | null;
  reviewed_at: string | null;
  review_note: string | null;
  notes: string | null;
  capa_ticket_id: string | null;
  capa_ticket_code: string | null;
  readings_count: number;
  created_at: string;
  updated_at: string;
}

export interface QualRecordDetailResponse {
  record: QualRecordSummaryDto;
  readings: QualReadingDto[];
}

export interface ListQualitativeQuery {
  department?: string;
  equipment_id?: string;
  test_id?: string;
  qc_lot_id?: string;
  conclusion?: QualConclusion;
  approval_status?: QualApprovalStatus;
  from?: string;
  to?: string;
  limit?: number;
}

export interface ListQualitativeResponse {
  items: QualRecordSummaryDto[];
}

export interface CreateQualitativeRequest {
  record_code?: string;
  performed_date: string;
  performed_at?: string;
  department?: string;
  equipment_id?: string;
  test_id?: string;
  qc_lot_id?: string;
  reagent_name: string;
  reagent_lot: string;
  reagent_expiry_date: string;
  control_source: string;
  negative_control_code?: string;
  negative_aliquot_tube_id?: string;
  positive_control_code?: string;
  positive_aliquot_tube_id?: string;
  conclusion?: QualConclusion;
  notes?: string;
  readings: QualReadingInput[];
}

export interface UpdateQualitativeRequest {
  reagent_name?: string;
  reagent_lot?: string;
  reagent_expiry_date?: string;
  control_source?: string;
  negative_control_code?: string;
  negative_aliquot_tube_id?: string;
  positive_control_code?: string;
  positive_aliquot_tube_id?: string;
  conclusion?: QualConclusion;
  notes?: string;
  readings?: QualReadingInput[];
}

export interface ApproveQualitativeRequest {
  review_note?: string;
}

export interface QualitativeCapaRequest {
  capa_ticket_id?: string;
  description?: string;
}

export interface QualitativeCapaLinkResponse {
  id: string;
  ticket_code: string;
  qualitative_record_id: string;
  created: boolean;
}
