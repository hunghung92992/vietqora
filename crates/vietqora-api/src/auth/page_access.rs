//! Cưỡng chế phân quyền chi tiết theo từng trang con (`page_permissions`) tại tầng API middleware.
//!
//! - `NONE`: chặn `403 FORBIDDEN` mọi phương thức HTTP tới các route thuộc trang con đó.
//! - `VIEW`: chỉ cho phép đọc (`GET`/`HEAD`) và các endpoint tương tác an toàn (`documents/{id}/ack`,
//!   `knowledge/items/{id}/practice`, `audit-logs/verify-chain`), chặn `403` mọi thao tác ghi/sửa/xóa.
//! - `EDIT` hoặc không cấu hình (mặc định vai trò): để tầng RBAC/route xử lý như chuẩn hiện hành.

use axum::http::Method;
use uuid::Uuid;
use vietqora_domain::{ApiError, PageAccessLevel, TenantContext};

const PREFIX_MAP: &[(&str, &str)] = &[
    ("/api/v1/dashboard", "dashboard"),
    ("/api/v1/catalogs", "catalogs"),
    ("/api/v1/iqc", "iqc"),
    ("/api/v1/eqa", "eqa"),
    ("/api/v1/validation", "validation"),
    ("/api/v1/capa", "capa"),
    ("/api/v1/iso2429", "iso-2429"),
    ("/api/v1/hiv-dossier", "hiv-dossier"),
    ("/api/v1/documents", "documents"),
    ("/api/v1/equipment", "equipment-inventory"),
    ("/api/v1/inventory", "equipment-inventory"),
    ("/api/v1/procurement", "equipment-inventory"),
    ("/api/v1/suppliers", "equipment-inventory"),
    ("/api/v1/lis-bridge", "lis-bridge"),
    ("/api/v1/calendar", "calendar"),
    ("/api/v1/alerts", "calendar"),
    ("/api/v1/shift-handovers", "calendar"),
    ("/api/v1/reports", "reports"),
    ("/api/v1/audit-logs", "audit-logs"),
];

fn matches_prefix(path: &str, prefix: &str) -> bool {
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Ánh xạ đường dẫn API sang mã trang con chuẩn (6 phân hệ Tri thức `/api/v1/knowledge/*`
/// được kiểm tra riêng theo `module_code` trong các handler `routes/knowledge/*`).
pub(crate) fn page_key_for_api_path(path: &str) -> Option<&'static str> {
    PREFIX_MAP
        .iter()
        .find(|(prefix, _)| matches_prefix(path, prefix))
        .map(|(_, key)| *key)
}

fn is_mutation_method(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

fn is_view_mode_allowed_post(method: &Method, path: &str) -> bool {
    if *method != Method::POST {
        return false;
    }
    if path == "/api/v1/audit-logs/verify-chain" {
        return true;
    }
    if let Some(id) = path
        .strip_prefix("/api/v1/documents/")
        .and_then(|tail| tail.strip_suffix("/ack"))
        && !id.contains('/')
        && Uuid::parse_str(id).is_ok()
    {
        return true;
    }
    false
}

/// Cưỡng chế mức truy cập `NONE` / `VIEW` cho request API theo `page_permissions`.
pub(crate) fn enforce_page_permission(
    ctx: &TenantContext,
    method: &Method,
    path: &str,
) -> Result<(), ApiError> {
    let Some(page_key) = page_key_for_api_path(path) else {
        return Ok(());
    };
    match ctx.effective_page_access(page_key) {
        Some(PageAccessLevel::None) => Err(ApiError::forbidden()),
        Some(PageAccessLevel::View)
            if is_mutation_method(method) && !is_view_mode_allowed_post(method, path) =>
        {
            Err(ApiError::forbidden())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vietqora_domain::{LabStatus, RoleCode, ScopedPermissions};

    fn make_ctx(role: RoleCode) -> TenantContext {
        TenantContext {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role,
            lab_status: LabStatus::Active,
            is_active: true,
            permission_flags: Vec::new(),
            scoped_permissions: ScopedPermissions::default(),
            super_session_id: None,
        }
    }

    #[test]
    fn maps_every_non_knowledge_prefix_on_segment_boundary() {
        assert_eq!(page_key_for_api_path("/api/v1/iqc"), Some("iqc"));
        assert_eq!(page_key_for_api_path("/api/v1/iqc/runs"), Some("iqc"));
        assert_eq!(page_key_for_api_path("/api/v1/iqc-extra"), None);
        assert_eq!(
            page_key_for_api_path("/api/v1/inventory/lots"),
            Some("equipment-inventory")
        );
        assert_eq!(
            page_key_for_api_path("/api/v1/shift-handovers"),
            Some("calendar")
        );
        assert_eq!(
            page_key_for_api_path("/api/v1/hiv-dossier/cabinets/2026"),
            Some("hiv-dossier")
        );
        assert_eq!(page_key_for_api_path("/api/v1/me"), None);
        assert_eq!(page_key_for_api_path("/api/v1/knowledge/items"), None);
    }

    #[test]
    fn enforces_none_and_view_for_staff_while_exempting_lab_admin() {
        let mut staff = make_ctx(RoleCode::LabStaff);
        staff
            .scoped_permissions
            .page_permissions
            .insert("hiv-dossier".into(), PageAccessLevel::None);
        staff
            .scoped_permissions
            .page_permissions
            .insert("iqc".into(), PageAccessLevel::View);
        staff
            .scoped_permissions
            .page_permissions
            .insert("documents".into(), PageAccessLevel::View);

        assert!(
            enforce_page_permission(&staff, &Method::GET, "/api/v1/hiv-dossier/cabinets/2026")
                .is_err()
        );
        assert!(enforce_page_permission(&staff, &Method::GET, "/api/v1/iqc/chains").is_ok());
        assert!(enforce_page_permission(&staff, &Method::POST, "/api/v1/iqc/runs").is_err());

        let doc_id = Uuid::new_v4();
        assert!(
            enforce_page_permission(
                &staff,
                &Method::POST,
                &format!("/api/v1/documents/{doc_id}/ack")
            )
            .is_ok()
        );
        assert!(
            enforce_page_permission(
                &staff,
                &Method::POST,
                &format!("/api/v1/documents/{doc_id}/publish")
            )
            .is_err()
        );

        let mut admin = make_ctx(RoleCode::LabAdmin);
        admin
            .scoped_permissions
            .page_permissions
            .insert("iqc".into(), PageAccessLevel::None);
        assert!(enforce_page_permission(&admin, &Method::POST, "/api/v1/iqc/runs").is_ok());
    }
}
