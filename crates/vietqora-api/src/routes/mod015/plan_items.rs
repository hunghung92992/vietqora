//! Conversion from both persisted annual-plan JSON shapes into report items.
#![forbid(unsafe_code)]

use crate::routes::validation::ensure_validation_zero_pii_text;
use vietqora_domain::ApiError;
use vietqora_reports::AnnualPlanItem;

#[derive(Debug, serde::Deserialize)]
struct PlanItem {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    months: Option<Vec<u8>>,
    #[serde(default)]
    progress: Option<u8>,
    #[serde(default)]
    item_label: Option<String>,
    #[serde(default)]
    module_label: Option<String>,
    #[serde(default)]
    owner: Option<String>,
    #[serde(default)]
    progress_pct: Option<u8>,
    #[serde(default)]
    status: Option<String>,
}

pub(super) fn parse_plan_items(value: serde_json::Value) -> Result<Vec<AnnualPlanItem>, ApiError> {
    ensure_validation_zero_pii_text(&value.to_string())?;
    let entries = value
        .as_array()
        .ok_or_else(|| ApiError::validation("items_json phải là một danh sách."))?;
    let items = entries
        .iter()
        .map(|entry| {
            let item: PlanItem = serde_json::from_value(entry.clone())
                .map_err(|_| ApiError::validation("Cấu trúc hạng mục kế hoạch không hợp lệ."))?;
            Ok(AnnualPlanItem {
                item_label: item.item_label.or(item.name).unwrap_or_default(),
                module_label: item.module_label.unwrap_or_default(),
                owner: item.owner.unwrap_or_default(),
                months: item.months.unwrap_or_default(),
                progress_pct: item.progress_pct.or(item.progress).unwrap_or_default(),
                status: item.status.unwrap_or_default(),
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    for item in &items {
        if item.item_label.trim().is_empty()
            || item.progress_pct > 100
            || item.months.iter().any(|month| !(1..=12).contains(month))
        {
            return Err(ApiError::validation(
                "Hạng mục kế hoạch cần tên, tháng và tiến độ hợp lệ.",
            ));
        }
        for value in [
            &item.item_label,
            &item.module_label,
            &item.owner,
            &item.status,
        ] {
            ensure_validation_zero_pii_text(value)?;
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::parse_plan_items;
    use serde_json::json;

    #[test]
    fn parses_frontend_and_report_item_shapes() {
        let parsed = parse_plan_items(json!([
            {"name":"UI plan","months":[1,4],"progress":25},
            {"item_label":"Full plan","module_label":"MOD-015","owner":"QA","months":[2],"progress_pct":80,"status":"APPROVED"}
        ]));
        assert!(parsed.is_ok());
        let items = parsed.unwrap_or_default();
        assert_eq!(items.len(), 2);
        let frontend = items
            .first()
            .map(|item| item.item_label.as_str())
            .unwrap_or_default();
        let report = items
            .get(1)
            .map(|item| item.module_label.as_str())
            .unwrap_or_default();
        assert_eq!(frontend, "UI plan");
        assert_eq!(report, "MOD-015");
    }
}
