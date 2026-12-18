use serde_json::Value;
use vietqora_domain::{ApiError, TenantContext};

use crate::{
    auth::{require_knowledge_mod_edit, require_super_admin, require_write},
    routes::validation::{ensure_validation_zero_pii_json, ensure_validation_zero_pii_text},
};

pub(super) const MODULES: [&str; 6] = [
    "MOD-005", "MOD-006", "MOD-007", "MOD-008", "MOD-009", "MOD-010",
];
pub(super) const MAX_CONTENT_BYTES: usize = 512 * 1024;

pub(super) fn valid_module(code: &str) -> bool {
    MODULES.contains(&code) || code == "MOD-002"
}

pub(super) fn require_item_edit(
    ctx: &TenantContext,
    module: &str,
    global: bool,
) -> Result<(), ApiError> {
    if global {
        return require_super_admin(ctx);
    }
    require_write(ctx)?;
    if module == "MOD-002" {
        return if ctx.role.is_lab_admin_or_super() {
            ctx.ensure_lab_active()
        } else {
            Err(ApiError::forbidden())
        };
    }
    if ctx.role.is_lab_admin_or_super() {
        ctx.ensure_lab_active()
    } else {
        require_knowledge_mod_edit(ctx, module)
    }
}

pub(super) fn validate_content(value: &Value) -> Result<(), ApiError> {
    let bytes =
        serde_json::to_vec(value).map_err(|_| ApiError::validation("Nội dung không hợp lệ."))?;
    if bytes.len() > MAX_CONTENT_BYTES {
        return Err(ApiError::validation("Nội dung vượt quá giới hạn 512 KB."));
    }
    ensure_validation_zero_pii_json(value)?;
    check_urls(value)
}

fn check_urls(value: &Value) -> Result<(), ApiError> {
    match value {
        Value::String(s) => {
            let normalized = s.trim().to_ascii_lowercase();
            if normalized.contains("javascript:") || normalized.contains("data:") {
                return Err(ApiError::validation("Liên kết hoặc media không an toàn."));
            }
            Ok(())
        }
        Value::Array(items) => items.iter().try_for_each(check_urls),
        Value::Object(map) => map.values().try_for_each(check_urls),
        _ => Ok(()),
    }
}

pub(super) fn validate_title_slug(title: &str, slug: &str) -> Result<(), ApiError> {
    if title.trim().is_empty()
        || title.len() > 300
        || slug.trim().is_empty()
        || slug.len() > 160
        || !slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(ApiError::validation("Tiêu đề hoặc slug không hợp lệ."));
    }
    ensure_validation_zero_pii_text(title)?;
    ensure_validation_zero_pii_text(slug)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    use vietqora_domain::{LabStatus, ScopedPermissions};

    fn context(role: vietqora_domain::RoleCode) -> TenantContext {
        TenantContext {
            tenant_id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            role,
            lab_status: LabStatus::Active,
            is_active: true,
            permission_flags: Vec::new(),
            scoped_permissions: ScopedPermissions::default(),
            super_session_id: None,
        }
    }

    #[test]
    fn knowledge_scope_permissions_are_module_specific() {
        let mut staff = context(vietqora_domain::RoleCode::LabStaff);
        staff
            .scoped_permissions
            .knowledge_mods
            .push("MOD-005".into());
        assert!(require_item_edit(&staff, "MOD-005", false).is_ok());
        assert_eq!(
            require_item_edit(&staff, "MOD-006", false)
                .err()
                .map(|e| e.status),
            Some(403)
        );
        assert_eq!(
            require_item_edit(&staff, "MOD-005", true)
                .err()
                .map(|e| e.status),
            Some(403)
        );
        assert!(
            require_item_edit(
                &context(vietqora_domain::RoleCode::SuperAdmin),
                "MOD-010",
                true
            )
            .is_ok()
        );
    }

    #[test]
    fn content_validation_rejects_pii_and_active_script_schemes() {
        assert_eq!(
            validate_content(&serde_json::json!({"body":"Patient phone 0912345678"}))
                .err()
                .map(|e| e.status),
            Some(422)
        );
        assert_eq!(
            validate_content(&serde_json::json!({"image":"javascript:alert(1)"}))
                .err()
                .map(|e| e.status),
            Some(422)
        );
        assert_eq!(
            validate_content(&serde_json::json!({"image":"data:text/html,x"}))
                .err()
                .map(|e| e.status),
            Some(422)
        );
        assert!(validate_content(&serde_json::json!({"body":"Nội dung kiến thức"})).is_ok());
        assert!(validate_content(&serde_json::json!({"body":"Theo QĐ 2429 ngày 05/03/2026, ngưỡng HbA1c 6.5% và glucose 3.9-5.6 mmol/L (mẫu 1234)"})).is_ok());
        for phone in ["LH 0912345678", "091.234.5678", "+84 912 345 678"] {
            assert_eq!(
                validate_content(&serde_json::json!({"body":phone}))
                    .err()
                    .map(|e| e.status),
                Some(422),
                "{phone}"
            );
        }
        assert_eq!(
            validate_content(&serde_json::json!({"body":"CCCD 079095001234"}))
                .err()
                .map(|e| e.status),
            Some(422)
        );
        assert_eq!(
            validate_content(&serde_json::json!({"body":"PID|1||123"}))
                .err()
                .map(|e| e.status),
            Some(422)
        );
    }
}
