//! Sổ tay chuyên môn QLCL nhúng sẵn (Westgard, Six Sigma, ISO 13528, FEFO, CAPA, 2429-BYT, XNGTSD)
//! và bộ tìm kiếm HDSD/QLCL không dấu lọc theo vai trò.

use serde_json::{Value, json};
use vietqora_domain::RoleCode;

use super::knowledge_guide::{GUIDE_ENTRIES, GuideEntry};
use super::knowledge_guide_validation::GUIDE_VALIDATION_ENTRIES;
use super::pii_guard::fold_vietnamese_ascii;

pub const QLCL_ENTRIES: &[GuideEntry] = &[
    GuideEntry {
        id: "qlcl-westgard",
        route: None,
        title: "Sổ tay QLCL: 12 Quy tắc Westgard + 7T + Across-Level",
        keywords: &[
            "westgard",
            "1-2s",
            "1-3s",
            "2-2s",
            "r-4s",
            "4-1s",
            "10x",
            "8x",
            "9x",
            "12x",
            "3-1s",
            "6x",
            "2of3-2s",
            "7t",
            "across level",
            "sai so ngau nhien",
            "sai so he thong",
        ],
        summary: "Bộ luật đa quy tắc phát hiện sớm sai số ngẫu nhiên và sai số hệ thống trong IQC.",
        viewer_steps: &[
            "Cảnh báo (WARNING): 1-2s (1 điểm vượt ±2SD) — kích hoạt kiểm tra các luật từ chối, chưa bác bỏ ngay.",
            "Sai số ngẫu nhiên (REJECT): 1-3s (1 điểm vượt ±3SD), R-4s (hiệu 2 mức cùng lần chạy > 4SD).",
            "Sai số hệ thống (REJECT): 2-2s, 2of3-2s, 3-1s, 4-1s, 6x, 8x, 9x, 10x, 12x (nhiều điểm liên tiếp lệch cùng phía) và 7T (7 điểm tăng/giảm đơn điệu).",
            "Across-Level: đánh giá đồng thời nhiều mức QC (L1/L2/L3) trong cùng lượt chạy để phát hiện lệch hệ thống toàn dải.",
        ],
        staff_steps: &[],
        admin_steps: &[],
    },
    GuideEntry {
        id: "qlcl-six-sigma",
        route: None,
        title: "Sổ tay QLCL: Six Sigma & OPSpecs",
        keywords: &[
            "six sigma",
            "sigma",
            "tea",
            "cv%",
            "bias%",
            "opspecs",
            "cusum",
        ],
        summary: "Công thức Sigma = (TEa% - |Bias%|) / CV% đánh giá năng lực phương pháp xét nghiệm.",
        viewer_steps: &[
            "Sigma >= 6 (Xuất sắc): chỉ cần luật đơn giản 1-3s (N=2).",
            "Sigma 5..6 (Rất tốt): dùng 1-3s / 2-2s / R-4s (N=2).",
            "Sigma 4..5 (Tốt): dùng đa luật 1-3s / 2-2s / R-4s / 4-1s (N=2 hoặc 4).",
            "Sigma 3..4 (Cận biên): cần đa luật đầy đủ (kể cả 10x) với N=4..6 và kiểm soát chặt; Sigma < 3: cần cải tiến/xem xét phương pháp.",
        ],
        staff_steps: &[],
        admin_steps: &[],
    },
    GuideEntry {
        id: "qlcl-iso13528",
        route: None,
        title: "Sổ tay QLCL: Đánh giá EQA theo ISO 13528 (Z-score, SDI, %Bias, En)",
        keywords: &[
            "iso 13528",
            "z-score",
            "zscore",
            "sdi",
            "en",
            "bias",
            "eqa",
            "ngoai kiem",
        ],
        summary: "Tiêu chuẩn thống kê đánh giá kết quả ngoại kiểm định lượng, bán định lượng và định tính.",
        viewer_steps: &[
            "Z-score / SDI = (x_lab - x_peer) / SD_peer: |Z| <= 2.0 Đạt (PASS), 2.0 < |Z| < 3.0 Cảnh báo (WARNING), |Z| >= 3.0 Không đạt (FAIL).",
            "%Bias = ((x_lab - x_assigned) / x_assigned) * 100%: đối chiếu với ngưỡng TEa% hoặc giới hạn chương trình.",
            "En = (x_lab - x_ref) / sqrt(U_lab^2 + U_ref^2): |En| <= 1.0 Đạt (PASS), |En| > 1.0 Không đạt (FAIL).",
            "Mọi kết quả FAIL/WARNING trên đợt hợp lệ (không phải VOID) cần phân tích nguyên nhân và mở phiếu CAPA.",
        ],
        staff_steps: &[],
        admin_steps: &[],
    },
    GuideEntry {
        id: "qlcl-fefo-capa-2429-mv",
        route: None,
        title: "Sổ tay QLCL: FEFO, CAPA 5-Why/5M, QĐ 2429-BYT & XNGTSD (CLSI/ISO)",
        keywords: &[
            "fefo",
            "5-why",
            "5m",
            "2429",
            "2429-byt",
            "12 ngan",
            "iso 15189",
            "xngtsd",
            "xac nhan gia tri su dung",
            "clsi",
            "ep15",
            "ep09",
            "ep06",
            "ep12",
        ],
        summary: "Tóm tắt nguyên tắc thực hành kho FEFO, phân tích nguyên nhân gốc CAPA, Tủ hồ sơ 2429-BYT và Xác nhận giá trị sử dụng phương pháp.",
        viewer_steps: &[
            "FEFO (First Expired First Out): luôn xuất lô có ngày hết hạn hiệu lực sớm nhất (min giữa expiry_date và open_expiry_date sau mở nắp).",
            "CAPA 5-Why / 5M: truy nguyên nhân gốc qua 5 câu hỏi Tại sao trên 5 yếu tố Man (Nhân lực), Machine (Thiết bị), Material (Hóa chất/QC), Method (Quy trình), Measurement/Environment (Đo lường/Môi trường).",
            "QĐ 2429/QĐ-BYT: 12 chương (ngăn tủ hồ sơ) đánh giá chất lượng phòng xét nghiệm từ Mức 1 đến Mức 5, gắn tiêu chí sao (*, ***) và bằng chứng thực tế.",
            "XNGTSD (MOD-002): xác nhận độ chụm/độ đúng (CLSI EP15-A3), so sánh phương pháp (EP09), khoảng tuyến tính (EP06), định tính (EP12) và 22 chuẩn CLSI/ISO.",
        ],
        staff_steps: &[],
        admin_steps: &[],
    },
    GuideEntry {
        id: "qlcl-validation-22-protocols",
        route: Some("/validation"),
        title: "Sổ tay XNGTSD: 22 chuẩn CLSI/ISO cho phương pháp, sinh phẩm và hóa chất",
        keywords: &[
            "xngtsd",
            "validation",
            "22 chuẩn",
            "ep05",
            "ep24",
            "ep25",
            "mm03",
            "mu",
            "u_rw",
            "u_bias",
        ],
        summary: "Nguyên tắc chọn thiết kế xác nhận, đọc cảnh báo và lưu hồ sơ bằng chứng theo từng chuẩn.",
        viewer_steps: &[
            "Nhóm A gồm tám chuẩn lõi; Nhóm B gồm tám chuẩn đánh giá mở rộng; Nhóm C gồm sáu chuẩn sinh phẩm, hóa chất và vi sinh.",
            "Đọc độ chụm EP05 cùng khoảng tin cậy, ROC EP24 cùng AUC/Youden, và ổn định EP25 cùng thời gian ước lượng.",
            "Trong MU, diễn giải u_Rw từ IQC và u_bias từ EQA cùng nguồn dữ liệu và cảnh báo đi kèm.",
            "Xem dấu toàn vẹn SHA-256 của hồ sơ đã khóa và liên kết tình trạng nghiệm thu/cách ly lô FEFO.",
        ],
        staff_steps: &[],
        admin_steps: &[],
    },
];

/// Tìm kiếm top 3 mục HDSD/QLCL phù hợp nhất và lọc bước thao tác đúng vai trò.
pub fn query_embedded_guide(query: &str, current_route: Option<&str>, role: RoleCode) -> Value {
    let q_folded = fold_vietnamese_ascii(query);
    let tokens: Vec<&str> = q_folded
        .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '/' | '-' | '%'))
        .filter(|t| t.len() >= 2)
        .collect();
    let route_norm = current_route
        .map(|r| r.trim().to_ascii_lowercase())
        .filter(|r| !r.is_empty());

    let mut scored: Vec<(i32, &GuideEntry)> = GUIDE_ENTRIES
        .iter()
        .chain(GUIDE_VALIDATION_ENTRIES.iter())
        .chain(QLCL_ENTRIES.iter())
        .map(|entry| {
            let mut score = 0i32;
            if let (Some(r), Some(er)) = (route_norm.as_deref(), entry.route)
                && (r == er || r.starts_with(&format!("{er}/")))
            {
                score += 6;
            }
            let title_f = fold_vietnamese_ascii(entry.title);
            let sum_f = fold_vietnamese_ascii(entry.summary);
            for kw in entry.keywords {
                if q_folded.contains(kw) {
                    score += 8;
                }
            }
            for tok in &tokens {
                if title_f.contains(tok) {
                    score += 4;
                }
                if sum_f.contains(tok) {
                    score += 2;
                }
                if entry.keywords.iter().any(|kw| kw.contains(tok)) {
                    score += 3;
                }
            }
            (score, entry)
        })
        .filter(|(s, _)| *s > 0)
        .collect();

    if route_norm.as_deref() == Some("/validation") {
        scored.retain(|(_, entry)| entry.route == Some("/validation"));
    }
    scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    if scored.is_empty() {
        scored = if route_norm.as_deref() == Some("/validation") {
            GUIDE_VALIDATION_ENTRIES
                .iter()
                .map(|entry| (1, entry))
                .collect()
        } else {
            GUIDE_ENTRIES
                .iter()
                .take(2)
                .map(|entry| (1, entry))
                .collect()
        };
    }

    let items: Vec<Value> = scored
        .into_iter()
        .take(3)
        .map(|(_, e)| {
            let mut steps: Vec<&'static str> = e.viewer_steps.to_vec();
            match role {
                RoleCode::Viewer => {}
                RoleCode::LabStaff => {
                    steps.extend_from_slice(e.staff_steps);
                }
                RoleCode::Qa | RoleCode::TruongKhoa | RoleCode::LabAdmin | RoleCode::SuperAdmin => {
                    steps.extend_from_slice(e.staff_steps);
                    steps.extend_from_slice(e.admin_steps);
                }
            }
            json!({
                "id": e.id,
                "route": e.route,
                "title": e.title,
                "summary": e.summary,
                "steps": steps,
            })
        })
        .collect();

    json!({
        "role": format!("{role:?}"),
        "current_route": current_route,
        "matches": items,
    })
}
