//! Danh mục Plugin `ProtocolRegistry` & 7 Mẫu Hồ sơ Chuẩn (`GET /api/v1/validation/protocols`).

use axum::extract::State;
use axum::routing::get;
use axum::{Extension, Router};
use serde::Serialize;
use serde_json::Value;

use vietqora_calc_engine::validation::ProtocolGroup;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::state::AppState;

use super::{PROTOCOL_REGISTRY, ensure_read, ensure_validation_enabled};

pub(super) fn router() -> Router<AppState> {
    Router::new().route("/api/v1/validation/protocols", get(list_protocols))
}

#[derive(Debug, Serialize)]
pub struct ProtocolCatalogItem {
    pub code: &'static str,
    pub version: &'static str,
    pub group: ProtocolGroup,
    pub name_vi: &'static str,
    pub standard_ref: &'static str,
    pub description_vi: &'static str,
    pub sample_payload: Value,
}

#[derive(Debug, Serialize)]
pub struct DossierTemplateItem {
    pub code: &'static str,
    pub name_vi: &'static str,
    pub target_type: &'static str,
    pub description_vi: &'static str,
    pub suggested_protocols: &'static [&'static str],
}

#[derive(Debug, Serialize)]
pub struct ProtocolsCatalogResponse {
    pub engine_version: &'static str,
    pub protocols: Vec<ProtocolCatalogItem>,
    pub templates: Vec<DossierTemplateItem>,
}

/// 7 mẫu hồ sơ chuẩn theo `WEB_SPEC.md v3.0-RS §3.8`.
pub(super) fn dossier_templates() -> Vec<DossierTemplateItem> {
    vec![
        DossierTemplateItem {
            code: "TEMPLATE_METHOD_QUANT",
            name_vi: "Xác nhận Phương pháp Định lượng (ISO 15189)",
            target_type: "METHOD",
            description_vi: "Bộ chuẩn lõi xác nhận độ chụm, độ đúng, MU, tuyến tính, KTC, LoB/LoD/LoQ và so sánh phương pháp.",
            suggested_protocols: &[
                "EP15_A3",
                "ISO_20914_MU",
                "EP06_ED2",
                "EP28_A3C",
                "EP17_A2",
                "EP09C",
            ],
        },
        DossierTemplateItem {
            code: "TEMPLATE_METHOD_QUAL",
            name_vi: "Xác nhận Phương pháp Định tính / Bán định lượng",
            target_type: "METHOD",
            description_vi: "Đánh giá ma trận 2x2 PPA/NPA/Kappa, đường cong C5–C95 và kiểm định Fisher.",
            suggested_protocols: &["EP12_ED3"],
        },
        DossierTemplateItem {
            code: "TEMPLATE_REAGENT_LOT_QUANT",
            name_vi: "Nghiệm thu Lô Hóa chất Định lượng (Chương VII 2429)",
            target_type: "REAGENT_LOT",
            description_vi: "So sánh lô mới – lô cũ theo CLSI EP26-Ed2, theo dõi độ trôi tích lũy và độ chụm.",
            suggested_protocols: &["EP26_ED2", "EP15_A3"],
        },
        DossierTemplateItem {
            code: "TEMPLATE_REAGENT_LOT_QUAL",
            name_vi: "Nghiệm thu Lô Sinh phẩm / Que thử Định tính",
            target_type: "REAGENT_LOT",
            description_vi: "Đánh giá tương đồng lô sinh phẩm định tính theo CLSI EP12-Ed3 / 2429-BYT.",
            suggested_protocols: &["EP12_ED3"],
        },
        DossierTemplateItem {
            code: "TEMPLATE_CONSUMABLE_LOT",
            name_vi: "Nghiệm thu Lô Vật tư tiêu hao / Ống mẫu",
            target_type: "CONSUMABLE",
            description_vi: "Đánh giá sai lệch cặp mẫu và mức độ chấp nhận lô vật tư mới.",
            suggested_protocols: &["EP26_ED2", "EP12_ED3"],
        },
        DossierTemplateItem {
            code: "TEMPLATE_MU_PERIODIC",
            name_vi: "Ước tính Độ không đảm bảo đo định kỳ (ISO/TS 20914)",
            target_type: "METHOD",
            description_vi: "Kéo tự động u_Rw từ IQC dài hạn và u_bias từ EQA để ước tính U mở rộng.",
            suggested_protocols: &["ISO_20914_MU"],
        },
        DossierTemplateItem {
            code: "TEMPLATE_EQUIPMENT_COMPARE",
            name_vi: "So sánh tương đồng đa thiết bị / phương pháp",
            target_type: "METHOD",
            description_vi: "Hồi quy Passing-Bablok, Deming, biểu đồ Bland-Altman và độ chụm.",
            suggested_protocols: &["EP09C", "EP15_A3"],
        },
    ]
}

async fn list_protocols(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<ProtocolsCatalogResponse>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    tx.commit().await?;

    let registry = &*PROTOCOL_REGISTRY;
    let protocols = registry
        .list_metadata()
        .into_iter()
        .filter_map(|meta| {
            let proto = registry.get(meta.code)?;
            Some(ProtocolCatalogItem {
                code: meta.code,
                version: meta.version,
                group: meta.group,
                name_vi: meta.name_vi,
                standard_ref: meta.standard_ref,
                description_vi: meta.description_vi,
                sample_payload: proto.sample_payload(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(ProtocolsCatalogResponse {
        engine_version: vietqora_calc_engine::ENGINE_VERSION,
        protocols,
        templates: dossier_templates(),
    }))
}
