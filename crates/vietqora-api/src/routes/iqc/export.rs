//! Gói 1C-A — Xuất 4 nhóm phôi biểu mẫu IQC (5 endpoint `.docx` & `.xlsx`) cho MOD-003.
//!
//! Nguyên tắc bắt buộc:
//! - 100% dữ liệu động (Data-Driven) theo `tenant_id` từ `/catalogs` và bảng vận hành IQC;
//!   tuyệt đối không gán cứng tên cơ sở, tên khoa, tên máy, danh sách xét nghiệm hay người ký.
//! - Mọi endpoint dùng `begin_read` (`TenantTx::begin_repeatable_read` + `ensure_lab_read_access` +
//!   `ensure_module_enabled("MOD-003")`), cho phép đủ 5 vai trò đọc trong cùng tenant và chặn tuyệt
//!   đối IDOR chéo tenant (`404`/`403`).
//! - Zero-PII tuyệt đối; lọc ký tự điều khiển XML 1.0 cho `.docx` và chặn Excel formula injection
//!   (tiền tố `=`, `+`, `-`, `@`, `\t`, `\r`) cho `.xlsx`.
//! - Đóng gói OOXML thuần Rust (ZIP STORE + IEEE CRC-32, 0 `unsafe`, 0 crate ngoài).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use axum::body::Body;
use axum::extract::{Extension, Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, HeaderValue};
use axum::http::{Response, StatusCode};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

use crate::routes::mod014_equipment::vietnam_today;
use crate::state::AppState;

use super::analytics::{DateWindow, ensure_entity_exists, resolve_date_window};
use super::{begin_read, database_error, validate_clinical_date, validate_period_ym};

const DOCX_CONTENT_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const XLSX_CONTENT_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

/// Giới hạn số cột xét nghiệm tối đa trên mỗi tờ A4 ngang của Phôi 1 (tự tách tờ khi vượt).
const MAX_TESTS_PER_DAILY_SHEET: usize = 14;
const MAX_EXPORT_RANGE_DAYS: i64 = 366;
const MAX_EXPORT_ROWS: i64 = 5_000;
const MAX_DAILY_CHAINS: i64 = 500;
const MAX_QUAL_EXPORT_RECORDS: i64 = 500;
const MIN_PLAN_YEAR: i32 = 2000;
const MAX_PLAN_YEAR: i32 = 2100;

// =============================================================================
// 1. Tham số truy vấn & dữ liệu chung
// =============================================================================

#[derive(Deserialize)]
pub(super) struct DailyLedgerQuery {
    period: String,
    equipment_id: Option<Uuid>,
    department: Option<String>,
    level_no: Option<i16>,
}

#[derive(Deserialize)]
pub(super) struct NonconformingQuery {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    equipment_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub(super) struct AnnualPlanQuery {
    year: i32,
    department: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct QualitativeLogQuery {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    record_id: Option<Uuid>,
}

#[derive(Clone, Debug)]
struct TenantMeta {
    organization_name: String,
    lab_name: String,
}

async fn load_tenant_meta(tx: &mut TenantTx<'_>) -> Result<TenantMeta, ApiError> {
    let row = sqlx::query(
        "SELECT name, organization_name
         FROM public.tenants
         WHERE id = $1",
    )
    .bind(tx.tenant_id())
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy thông tin phòng xét nghiệm."))?;

    let raw_name: String = row.try_get("name").map_err(database_error)?;
    let raw_org: Option<String> = row.try_get("organization_name").map_err(database_error)?;
    let lab_name = non_empty_trimmed(&raw_name)
        .unwrap_or("Khoa Xét nghiệm")
        .to_owned();
    let organization_name = raw_org
        .as_deref()
        .and_then(non_empty_trimmed)
        .unwrap_or(&lab_name)
        .to_owned();

    Ok(TenantMeta {
        organization_name,
        lab_name,
    })
}

fn non_empty_trimmed(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn optional_trimmed(raw: Option<String>) -> Option<String> {
    raw.and_then(|v| non_empty_trimmed(&v).map(str::to_owned))
}

fn vietnam_date_of(ts: DateTime<Utc>) -> NaiveDate {
    (ts + Duration::hours(7)).date_naive()
}

fn format_vn_date(d: NaiveDate) -> String {
    format!("{:02}/{:02}/{:04}", d.day(), d.month(), d.year())
}

fn format_vn_datetime(ts: DateTime<Utc>) -> String {
    let vn = ts + Duration::hours(7);
    vn.format("%d/%m/%Y %H:%M").to_string()
}

fn format_num(val: f64, decimals: i16) -> String {
    if !val.is_finite() {
        return String::new();
    }
    let dp = decimals.clamp(0, 4) as usize;
    format!("{val:.dp$}")
}

fn format_compact_num(val: f64) -> String {
    if !val.is_finite() {
        return String::new();
    }
    let s = format!("{val:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn display_actor(full_name: Option<&str>, employee_code: Option<&str>) -> String {
    if let Some(name) = full_name.and_then(non_empty_trimmed) {
        name.to_owned()
    } else if let Some(code) = employee_code.and_then(non_empty_trimmed) {
        code.to_owned()
    } else {
        String::new()
    }
}

fn translate_frequency(freq: Option<&str>) -> &'static str {
    match freq {
        Some("PER_SHIFT") => "Mỗi ca làm việc",
        Some("DAILY") => "Hằng ngày",
        Some("WEEKLY") => "Hằng tuần",
        Some("CUSTOM") => "Theo lịch tùy chỉnh",
        _ => "Theo quy định khoa",
    }
}

fn translate_source_type(source: &str) -> &'static str {
    match source {
        "EQA_SAMPLE" => "Mẫu ngoại kiểm (EQA)",
        "REFERENCE_MATERIAL" => "Mẫu chuẩn tham chiếu",
        "IN_HOUSE_POOL" => "Mẫu nội kiểm tự pha (Pool)",
        _ => "Nguồn mẫu chuẩn",
    }
}

fn translate_sample_role(role: &str) -> &str {
    match role {
        "POSITIVE" => "Chứng dương",
        "NEGATIVE" => "Chứng âm",
        "MIXED" => "Hỗn hợp",
        _ => role,
    }
}

fn translate_control_type(ct: &str) -> &str {
    match ct {
        "POSITIVE" => "Chứng dương",
        "NEGATIVE" => "Chứng âm",
        _ => ct,
    }
}

fn translate_conclusion(c: &str) -> &str {
    match c {
        "PASS" => "Đạt",
        "FAIL" => "Không đạt",
        _ => c,
    }
}

fn translate_approval(s: &str) -> &str {
    match s {
        "APPROVED" => "Đã xem xét/duyệt",
        "DRAFT" => "Chờ xem xét",
        _ => s,
    }
}

// =============================================================================
// 2. Bảo mật: Lọc XML 1.0, Escape XML, Chặn Excel Formula Injection & Header HTTP
// =============================================================================

/// Loại bỏ ký tự điều khiển không hợp lệ theo đặc tả XML 1.0 (chỉ giữ HT, LF, CR và >= 0x20).
pub(crate) fn sanitize_xml_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let code = ch as u32;
        let valid = matches!(code, 0x09 | 0x0A | 0x0D)
            || (0x20..=0xD7FF).contains(&code)
            || (0xE000..=0xFFFD).contains(&code)
            || (0x10000..=0x10FFFF).contains(&code);
        if valid {
            out.push(ch);
        }
    }
    out
}

/// Escape đầy đủ 5 thực thể XML sau khi lọc ký tự điều khiển XML 1.0.
fn xml_escape(raw: &str) -> String {
    let clean = sanitize_xml_text(raw);
    let mut out = String::with_capacity(clean.len() + 16);
    for ch in clean.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Chặn Excel Formula Injection: mọi chuỗi ô bắt đầu bằng `=`, `+`, `-`, `@`, `\t`, `\r`, `\n`
/// (kể cả sau khoảng trắng Unicode bất kỳ) đều được gắn tiền tố `'` để Excel không thực thi công thức.
pub(crate) fn sanitize_excel_cell(raw: &str) -> String {
    let clean = sanitize_xml_text(raw);
    let starts_ctrl = matches!(clean.chars().next(), Some('\t' | '\r' | '\n'));
    let first_non_ws = clean.chars().find(|c| !c.is_whitespace());
    let starts_dangerous = starts_ctrl || matches!(first_non_ws, Some('=' | '+' | '-' | '@'));

    if starts_dangerous {
        let mut out = String::with_capacity(clean.len() + 1);
        out.push('\'');
        out.push_str(&clean);
        out
    } else {
        clean
    }
}

fn sanitize_filename_ascii(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
            out.push(ch);
        } else {
            out.push('-');
        }
    }
    if out.is_empty() {
        "export".to_owned()
    } else {
        out
    }
}

fn percent_encode_utf8(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() * 2);
    for b in raw.as_bytes() {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(*b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn build_attachment_response(
    content_type: &'static str,
    utf8_filename: &str,
    bytes: Vec<u8>,
) -> Result<Response<Body>, ApiError> {
    let ascii_name = sanitize_filename_ascii(utf8_filename);
    let encoded_name = percent_encode_utf8(utf8_filename);
    let disposition =
        format!("attachment; filename=\"{ascii_name}\"; filename*=UTF-8''{encoded_name}");

    let ct_val = HeaderValue::from_static(content_type);
    let disp_val = HeaderValue::from_str(&disposition).map_err(|_| ApiError::internal())?;

    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, ct_val)
        .header(CONTENT_DISPOSITION, disp_val)
        .header(CACHE_CONTROL, HeaderValue::from_static("no-store"))
        .header(
            "x-content-type-options",
            HeaderValue::from_static("nosniff"),
        )
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())
}

// =============================================================================
// 3. Bộ đóng gói ZIP thuần Rust (STORE method 0 + IEEE 802.3 CRC-32, 0 unsafe)
// =============================================================================

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

struct ZipBuilder {
    entries: Vec<(String, Vec<u8>)>,
}

impl ZipBuilder {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    fn add_file(&mut self, name: impl Into<String>, content: impl Into<Vec<u8>>) {
        self.entries.push((name.into(), content.into()));
    }

    fn finish(self) -> Result<Vec<u8>, ApiError> {
        let mut out = Vec::new();
        let mut central_dir = Vec::new();
        let count = u16::try_from(self.entries.len()).map_err(|_| ApiError::internal())?;

        // DOS date/time cố định hợp lệ: 2026-01-01 00:00:00
        let dos_time: u16 = 0;
        let dos_date: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;

        for (name, data) in self.entries {
            let local_offset = u32::try_from(out.len()).map_err(|_| ApiError::internal())?;
            let name_bytes = name.as_bytes();
            let name_len = u16::try_from(name_bytes.len()).map_err(|_| ApiError::internal())?;
            let crc = crc32_ieee(&data);
            let size = u32::try_from(data.len()).map_err(|_| ApiError::internal())?;

            // Local File Header (30 bytes + filename + data)
            out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed 2.0
            out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 filename flag
            out.extend_from_slice(&0u16.to_le_bytes()); // method 0 (STORE)
            out.extend_from_slice(&dos_time.to_le_bytes());
            out.extend_from_slice(&dos_date.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&name_len.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&data);

            // Central Directory File Header (46 bytes + filename)
            central_dir.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
            central_dir.extend_from_slice(&20u16.to_le_bytes()); // version made by
            central_dir.extend_from_slice(&20u16.to_le_bytes()); // version needed
            central_dir.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
            central_dir.extend_from_slice(&0u16.to_le_bytes()); // method 0
            central_dir.extend_from_slice(&dos_time.to_le_bytes());
            central_dir.extend_from_slice(&dos_date.to_le_bytes());
            central_dir.extend_from_slice(&crc.to_le_bytes());
            central_dir.extend_from_slice(&size.to_le_bytes());
            central_dir.extend_from_slice(&size.to_le_bytes());
            central_dir.extend_from_slice(&name_len.to_le_bytes());
            central_dir.extend_from_slice(&0u16.to_le_bytes()); // extra len
            central_dir.extend_from_slice(&0u16.to_le_bytes()); // comment len
            central_dir.extend_from_slice(&0u16.to_le_bytes()); // disk number
            central_dir.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            central_dir.extend_from_slice(&0u32.to_le_bytes()); // external attrs
            central_dir.extend_from_slice(&local_offset.to_le_bytes());
            central_dir.extend_from_slice(name_bytes);
        }

        let cd_offset = u32::try_from(out.len()).map_err(|_| ApiError::internal())?;
        let cd_size = u32::try_from(central_dir.len()).map_err(|_| ApiError::internal())?;
        out.extend_from_slice(&central_dir);

        // End of Central Directory Record (22 bytes)
        out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // disk number
        out.extend_from_slice(&0u16.to_le_bytes()); // start disk
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        Ok(out)
    }
}

// =============================================================================
// 4. Bộ sinh WordprocessingML (.docx) chuẩn Times New Roman & TableBorders.NONE
// =============================================================================

#[derive(Clone, Copy)]
struct PageSetup {
    width_twips: u32,
    height_twips: u32,
    landscape: bool,
    margin_top: u32,
    margin_right: u32,
    margin_bottom: u32,
    margin_left: u32,
}

impl PageSetup {
    const A4_LANDSCAPE: Self = Self {
        width_twips: 16838,
        height_twips: 11906,
        landscape: true,
        margin_top: 720,
        margin_right: 720,
        margin_bottom: 720,
        margin_left: 720,
    };

    const A4_PORTRAIT: Self = Self {
        width_twips: 11906,
        height_twips: 16838,
        landscape: false,
        margin_top: 1080,
        margin_right: 960,
        margin_bottom: 960,
        margin_left: 1200,
    };

    fn usable_width(&self) -> u32 {
        self.width_twips
            .saturating_sub(self.margin_left + self.margin_right)
    }
}

#[derive(Clone)]
struct DocxCell {
    text: String,
    bold: bool,
    italic: bool,
    align: &'static str, // "left" | "center" | "right"
    size_half_pt: u16,   // e.g. 20 = 10pt, 18 = 9pt, 22 = 11pt
    fill_hex: Option<&'static str>,
    color_hex: Option<&'static str>,
    col_span: u16,
}

impl DocxCell {
    fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            bold: false,
            italic: false,
            align: "left",
            size_half_pt: 20,
            fill_hex: None,
            color_hex: None,
            col_span: 1,
        }
    }

    fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    fn align(mut self, align: &'static str) -> Self {
        self.align = align;
        self
    }

    fn size(mut self, half_pt: u16) -> Self {
        self.size_half_pt = half_pt;
        self
    }

    fn fill(mut self, hex: &'static str) -> Self {
        self.fill_hex = Some(hex);
        self
    }

    fn color(mut self, hex: &'static str) -> Self {
        self.color_hex = Some(hex);
        self
    }

    fn span(mut self, span: u16) -> Self {
        self.col_span = span.max(1);
        self
    }
}

fn docx_run_xml(
    text: &str,
    bold: bool,
    italic: bool,
    size_half_pt: u16,
    color_hex: Option<&str>,
) -> String {
    let mut rpr = String::from(
        "<w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/>",
    );
    if bold {
        rpr.push_str("<w:b/>");
    }
    if italic {
        rpr.push_str("<w:i/>");
    }
    if let Some(hex) = color_hex {
        let _ = write!(rpr, "<w:color w:val=\"{hex}\"/>");
    }
    let _ = write!(
        rpr,
        "<w:sz w:val=\"{size_half_pt}\"/><w:szCs w:val=\"{size_half_pt}\"/></w:rPr>"
    );

    let mut out = String::new();
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    for (idx, line) in lines.iter().enumerate() {
        out.push_str("<w:r>");
        out.push_str(&rpr);
        if idx > 0 {
            out.push_str("<w:br/>");
        }
        out.push_str("<w:t xml:space=\"preserve\">");
        out.push_str(&xml_escape(line));
        out.push_str("</w:t></w:r>");
    }
    out
}

fn docx_paragraph(
    text: &str,
    align: &str,
    bold: bool,
    italic: bool,
    size_half_pt: u16,
    space_before: u16,
    space_after: u16,
) -> String {
    format!(
        "<w:p><w:pPr><w:jc w:val=\"{align}\"/><w:spacing w:before=\"{space_before}\" w:after=\"{space_after}\"/></w:pPr>{}</w:p>",
        docx_run_xml(text, bold, italic, size_half_pt, None)
    )
}

fn docx_page_break() -> &'static str {
    "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"
}

fn docx_table(
    col_widths: &[u32],
    rows: &[(bool, Vec<DocxCell>)], // (is_header_row, cells)
    bordered: bool,
) -> String {
    let total_w: u32 = col_widths.iter().sum();
    let mut xml = String::new();
    xml.push_str("<w:tbl><w:tblPr>");
    let _ = write!(xml, "<w:tblW w:w=\"{total_w}\" w:type=\"dxa\"/>");
    xml.push_str("<w:tblLayout w:type=\"fixed\"/>");
    if bordered {
        xml.push_str(
            "<w:tblBorders>\
             <w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"94A3B8\"/>\
             <w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"94A3B8\"/>\
             <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"94A3B8\"/>\
             <w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"94A3B8\"/>\
             <w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\
             <w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"CBD5E1\"/>\
             </w:tblBorders>",
        );
    } else {
        // Bắt buộc đặt tường minh TableBorders.NONE để tránh rò viền trên Word/LibreOffice
        xml.push_str(
            "<w:tblBorders>\
             <w:top w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
             <w:left w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
             <w:bottom w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
             <w:right w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
             <w:insideH w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
             <w:insideV w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
             </w:tblBorders>",
        );
    }
    xml.push_str(
        "<w:tblCellMar>\
         <w:top w:w=\"45\" w:type=\"dxa\"/>\
         <w:left w:w=\"65\" w:type=\"dxa\"/>\
         <w:bottom w:w=\"45\" w:type=\"dxa\"/>\
         <w:right w:w=\"65\" w:type=\"dxa\"/>\
         </w:tblCellMar>",
    );
    xml.push_str("</w:tblPr><w:tblGrid>");
    for &w in col_widths {
        let _ = write!(xml, "<w:gridCol w:w=\"{w}\"/>");
    }
    xml.push_str("</w:tblGrid>");

    for (is_header, cells) in rows {
        xml.push_str("<w:tr><w:trPr><w:cantSplit/>");
        if *is_header {
            xml.push_str("<w:tblHeader/>");
        }
        xml.push_str("</w:trPr>");

        let mut col_cursor: usize = 0;
        for cell in cells {
            let span = cell.col_span as usize;
            let cell_w: u32 = col_widths
                .get(col_cursor..col_cursor.saturating_add(span).min(col_widths.len()))
                .map(|slice| slice.iter().sum())
                .unwrap_or(1000);
            col_cursor = col_cursor.saturating_add(span);

            xml.push_str("<w:tc><w:tcPr>");
            let _ = write!(xml, "<w:tcW w:w=\"{cell_w}\" w:type=\"dxa\"/>");
            if cell.col_span > 1 {
                let _ = write!(xml, "<w:gridSpan w:val=\"{}\"/>", cell.col_span);
            }
            if let Some(fill) = cell.fill_hex {
                let _ = write!(
                    xml,
                    "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{fill}\"/>"
                );
            }
            xml.push_str("<w:vAlign w:val=\"center\"/></w:tcPr>");
            let _ = write!(
                xml,
                "<w:p><w:pPr><w:jc w:val=\"{}\"/><w:spacing w:before=\"20\" w:after=\"20\"/></w:pPr>{}</w:p>",
                cell.align,
                docx_run_xml(
                    &cell.text,
                    cell.bold,
                    cell.italic,
                    cell.size_half_pt,
                    cell.color_hex
                )
            );
            xml.push_str("</w:tc>");
        }
        xml.push_str("</w:tr>");
    }

    xml.push_str("</w:tbl>");
    xml
}

fn package_docx(
    page: PageSetup,
    header_left: &str,
    header_right: &str,
    footer_left: &str,
    body_xml: &str,
) -> Result<Vec<u8>, ApiError> {
    let orient_attr = if page.landscape {
        " w:orient=\"landscape\""
    } else {
        ""
    };
    let usable = page.usable_width();
    let half = usable / 2;

    let header_table = docx_table(
        &[half, usable - half],
        &[(
            false,
            vec![
                DocxCell::text(header_left)
                    .size(18)
                    .italic()
                    .color("475569"),
                DocxCell::text(header_right)
                    .size(18)
                    .italic()
                    .align("right")
                    .color("475569"),
            ],
        )],
        false,
    );
    let header_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         {header_table}\
         </w:hdr>"
    );

    let footer_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:ftr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         <w:tbl><w:tblPr>\
         <w:tblW w:w=\"{usable}\" w:type=\"dxa\"/>\
         <w:tblBorders>\
         <w:top w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
         <w:left w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
         <w:bottom w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
         <w:right w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
         <w:insideH w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
         <w:insideV w:val=\"none\" w:sz=\"0\" w:space=\"0\" w:color=\"auto\"/>\
         </w:tblBorders></w:tblPr>\
         <w:tblGrid><w:gridCol w:w=\"{half}\"/><w:gridCol w:w=\"{}\"/></w:tblGrid>\
         <w:tr>\
         <w:tc><w:tcPr><w:tcW w:w=\"{half}\" w:type=\"dxa\"/></w:tcPr>\
         <w:p><w:pPr><w:jc w:val=\"left\"/></w:pPr>{}</w:p></w:tc>\
         <w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/></w:tcPr>\
         <w:p><w:pPr><w:jc w:val=\"right\"/></w:pPr>\
         {}\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:fldChar w:fldCharType=\"begin\"/></w:r>\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:fldChar w:fldCharType=\"separate\"/></w:r>\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:t>1</w:t></w:r>\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:fldChar w:fldCharType=\"end\"/></w:r>\
         {}\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:fldChar w:fldCharType=\"begin\"/></w:r>\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:instrText xml:space=\"preserve\"> NUMPAGES </w:instrText></w:r>\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:fldChar w:fldCharType=\"separate\"/></w:r>\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:t>1</w:t></w:r>\
         <w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/><w:sz w:val=\"18\"/><w:color w:val=\"475569\"/></w:rPr><w:fldChar w:fldCharType=\"end\"/></w:r>\
         </w:p></w:tc></w:tr></w:tbl></w:ftr>",
        usable - half,
        docx_run_xml(footer_left, false, true, 18, Some("475569")),
        usable - half,
        docx_run_xml("Trang ", false, false, 18, Some("475569")),
        docx_run_xml(" / ", false, false, 18, Some("475569")),
    );

    let document_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
         <w:body>{body_xml}\
         <w:sectPr>\
         <w:headerReference w:type=\"default\" r:id=\"rId2\"/>\
         <w:footerReference w:type=\"default\" r:id=\"rId3\"/>\
         <w:pgSz w:w=\"{}\" w:h=\"{}\"{orient_attr}/>\
         <w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"420\" w:footer=\"420\" w:gutter=\"0\"/>\
         </w:sectPr>\
         </w:body></w:document>",
        page.width_twips,
        page.height_twips,
        page.margin_top,
        page.margin_right,
        page.margin_bottom,
        page.margin_left
    );

    let styles_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
        <w:docDefaults><w:rPrDefault><w:rPr>\
        <w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/>\
        <w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/>\
        </w:rPr></w:rPrDefault></w:docDefaults>\
        <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\">\
        <w:name w:val=\"Normal\"/>\
        </w:style></w:styles>";

    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
        <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
        <Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>\
        <Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>\
        </Types>";

    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
        </Relationships>";

    let doc_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
        <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header1.xml\"/>\
        <Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/>\
        </Relationships>";

    let mut zip = ZipBuilder::new();
    zip.add_file("[Content_Types].xml", content_types.as_bytes());
    zip.add_file("_rels/.rels", root_rels.as_bytes());
    zip.add_file("word/_rels/document.xml.rels", doc_rels.as_bytes());
    zip.add_file("word/styles.xml", styles_xml.as_bytes());
    zip.add_file("word/header1.xml", header_xml.as_bytes());
    zip.add_file("word/footer1.xml", footer_xml.as_bytes());
    zip.add_file("word/document.xml", document_xml.as_bytes());
    zip.finish()
}

// =============================================================================
// 5. Bộ sinh SpreadsheetML (.xlsx) chuẩn in ấn (đóng băng, auto-fit, chống formula injection)
// =============================================================================

#[derive(Clone)]
enum XlsxVal {
    Text(String),
    Number(f64),
    Int(usize),
}

fn xlsx_col_letter(mut col_zero_based: usize) -> String {
    let mut chars = Vec::new();
    loop {
        chars.push((b'A' + (col_zero_based % 26) as u8) as char);
        if col_zero_based < 26 {
            break;
        }
        col_zero_based = col_zero_based / 26 - 1;
    }
    chars.into_iter().rev().collect()
}

fn package_nonconforming_xlsx(
    tenant: &TenantMeta,
    from: NaiveDate,
    to: NaiveDate,
    equipment_label: Option<&str>,
    rows: &[NonconformingRow],
) -> Result<Vec<u8>, ApiError> {
    let headers = [
        "STT",
        "Ngày chạy",
        "Máy xét nghiệm",
        "Xét nghiệm",
        "Lô QC",
        "Mức",
        "Trạng thái",
        "Giá trị",
        "Mean ± SD",
        "Z-score",
        "Luật Westgard vi phạm",
        "Mã phiếu SKPH",
        "Nguyên nhân & Hành động khắc phục",
        "Kết quả chạy lại",
        "Người thực hiện",
        "Người duyệt",
    ];
    let col_count = headers.len();
    let last_col = xlsx_col_letter(col_count - 1);

    let mut max_widths: Vec<usize> = headers.iter().map(|h| h.chars().count() + 4).collect();
    let mut table_rows: Vec<(u8, Vec<XlsxVal>)> = Vec::with_capacity(rows.len());

    for (idx, item) in rows.iter().enumerate() {
        // style_kind: 1 = REJECT/FAIL (nền đỏ dịu), 2 = WARNING (nền vàng dịu)
        let style_kind: u8 = if matches!(item.status.as_str(), "REJECT" | "FAIL") {
            1
        } else {
            2
        };

        let value_cell = match item.numeric_value {
            Some(v) if v.is_finite() => XlsxVal::Number(v),
            _ => XlsxVal::Text(item.value_display.clone()),
        };
        let z_cell = match item.z_score {
            Some(z) if z.is_finite() => {
                let rounded = (z * 100.0).round() / 100.0;
                if rounded.is_finite() {
                    XlsxVal::Number(rounded)
                } else {
                    XlsxVal::Text(String::new())
                }
            }
            _ => XlsxVal::Text(String::new()),
        };

        let vals = vec![
            XlsxVal::Int(idx + 1),
            XlsxVal::Text(item.run_date_display.clone()),
            XlsxVal::Text(item.equipment_display.clone()),
            XlsxVal::Text(item.test_display.clone()),
            XlsxVal::Text(item.lot_display.clone()),
            XlsxVal::Text(item.level_display.clone()),
            XlsxVal::Text(item.status.clone()),
            value_cell,
            XlsxVal::Text(item.mean_sd_display.clone()),
            z_cell,
            XlsxVal::Text(item.rules_display.clone()),
            XlsxVal::Text(item.capa_code.clone()),
            XlsxVal::Text(item.root_cause_action.clone()),
            XlsxVal::Text(item.rerun_display.clone()),
            XlsxVal::Text(item.performer.clone()),
            XlsxVal::Text(item.approver.clone()),
        ];

        for (ci, val) in vals.iter().enumerate() {
            let len = match val {
                XlsxVal::Text(s) => s.lines().map(|l| l.chars().count()).max().unwrap_or(0),
                XlsxVal::Number(n) => format!("{n:.2}").len(),
                XlsxVal::Int(n) => n.to_string().len(),
            };
            if len + 3 > max_widths[ci] {
                max_widths[ci] = len + 3;
            }
        }
        table_rows.push((style_kind, vals));
    }

    let mut cols_xml = String::from("<cols>");
    for (ci, raw_w) in max_widths.iter().enumerate() {
        let w = (*raw_w).clamp(8, 44);
        let col_idx = ci + 1;
        let _ = write!(
            cols_xml,
            "<col min=\"{col_idx}\" max=\"{col_idx}\" width=\"{w}\" customWidth=\"1\"/>"
        );
    }
    cols_xml.push_str("</cols>");

    let subtitle = match equipment_label {
        Some(eq) => format!(
            "Từ ngày {} đến ngày {} · Thiết bị: {}",
            format_vn_date(from),
            format_vn_date(to),
            eq
        ),
        None => format!(
            "Từ ngày {} đến ngày {} · Tất cả thiết bị",
            format_vn_date(from),
            format_vn_date(to)
        ),
    };

    let mut sheet_data = String::from("<sheetData>");
    // Row 1: Đơn vị & Khoa
    let _ = write!(
        sheet_data,
        "<row r=\"1\" ht=\"22\" customHeight=\"1\"><c r=\"A1\" s=\"1\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c></row>",
        xml_escape(&sanitize_excel_cell(&format!(
            "{} — {}",
            tenant.organization_name, tenant.lab_name
        )))
    );
    // Row 2: Tiêu đề
    let _ = write!(
        sheet_data,
        "<row r=\"2\" ht=\"26\" customHeight=\"1\"><c r=\"A2\" s=\"2\" t=\"inlineStr\"><is><t>{}</t></is></c></row>",
        xml_escape("BẢNG GHI NHẬN KẾT QUẢ NỘI KIỂM KHÔNG ĐẠT")
    );
    // Row 3: Khoảng thời gian & bộ lọc
    let _ = write!(
        sheet_data,
        "<row r=\"3\" ht=\"20\" customHeight=\"1\"><c r=\"A3\" s=\"3\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c></row>",
        xml_escape(&sanitize_excel_cell(&subtitle))
    );
    // Row 4: trống ngăn cách
    sheet_data.push_str("<row r=\"4\" ht=\"10\" customHeight=\"1\"/>");

    // Row 5: Tiêu đề cột (đóng băng)
    sheet_data.push_str("<row r=\"5\" ht=\"30\" customHeight=\"1\">");
    for (ci, h) in headers.iter().enumerate() {
        let cell_ref = format!("{}5", xlsx_col_letter(ci));
        let _ = write!(
            sheet_data,
            "<c r=\"{cell_ref}\" s=\"4\" t=\"inlineStr\"><is><t>{}</t></is></c>",
            xml_escape(h)
        );
    }
    sheet_data.push_str("</row>");

    // Các dòng dữ liệu từ dòng 6
    let last_data_row = if table_rows.is_empty() {
        sheet_data.push_str(&format!(
            "<row r=\"6\" ht=\"22\" customHeight=\"1\"><c r=\"A6\" s=\"5\" t=\"inlineStr\"><is><t>{}</t></is></c></row>",
            xml_escape("Không có bản ghi nội kiểm không đạt trong khoảng thời gian đã chọn.")
        ));
        6usize
    } else {
        for (idx, (style_kind, vals)) in table_rows.iter().enumerate() {
            let row_num = 6 + idx;
            let _ = write!(sheet_data, "<row r=\"{row_num}\">");
            for (ci, val) in vals.iter().enumerate() {
                let cell_ref = format!("{}{row_num}", xlsx_col_letter(ci));
                // Style index:
                // 5 = thường căn trái, 6 = thường căn phải/số
                // 7 = REJECT/FAIL nền đỏ dịu trái, 8 = REJECT/FAIL nền đỏ dịu số/phải
                // 9 = WARNING nền vàng dịu trái, 10 = WARNING nền vàng dịu số/phải
                let is_num_col = matches!(ci, 0 | 7 | 9);
                let style_id = match (*style_kind, is_num_col) {
                    (1, false) => 7,
                    (1, true) => 8,
                    (2, false) => 9,
                    (2, true) => 10,
                    (_, false) => 5,
                    (_, true) => 6,
                };
                match val {
                    XlsxVal::Int(n) => {
                        let _ = write!(
                            sheet_data,
                            "<c r=\"{cell_ref}\" s=\"{style_id}\" t=\"n\"><v>{n}</v></c>"
                        );
                    }
                    XlsxVal::Number(n) if n.is_finite() => {
                        let _ = write!(
                            sheet_data,
                            "<c r=\"{cell_ref}\" s=\"{style_id}\" t=\"n\"><v>{n}</v></c>"
                        );
                    }
                    XlsxVal::Number(_) => {
                        let _ = write!(
                            sheet_data,
                            "<c r=\"{cell_ref}\" s=\"{style_id}\" t=\"inlineStr\"><is><t></t></is></c>"
                        );
                    }
                    XlsxVal::Text(s) => {
                        let safe = sanitize_excel_cell(s);
                        let _ = write!(
                            sheet_data,
                            "<c r=\"{cell_ref}\" s=\"{style_id}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                            xml_escape(&safe)
                        );
                    }
                }
            }
            sheet_data.push_str("</row>");
        }
        5 + table_rows.len()
    };
    sheet_data.push_str("</sheetData>");

    let merge_empty = if table_rows.is_empty() {
        format!("<mergeCell ref=\"A6:{last_col}6\"/>")
    } else {
        String::new()
    };
    let merge_count = if table_rows.is_empty() { 4 } else { 3 };

    let sheet_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
         <sheetPr><pageSetUpPr fitToPage=\"1\"/></sheetPr>\
         <dimension ref=\"A1:{last_col}{last_data_row}\"/>\
         <sheetViews><sheetView tabSelected=\"1\" workbookViewId=\"0\">\
         <pane ySplit=\"5\" topLeftCell=\"A6\" activePane=\"bottomLeft\" state=\"frozen\"/>\
         </sheetView></sheetViews>\
         <sheetFormatPr defaultRowHeight=\"20\"/>\
         {cols_xml}\
         {sheet_data}\
         <autoFilter ref=\"A5:{last_col}{last_data_row}\"/>\
         <mergeCells count=\"{merge_count}\">\
         <mergeCell ref=\"A1:{last_col}1\"/>\
         <mergeCell ref=\"A2:{last_col}2\"/>\
         <mergeCell ref=\"A3:{last_col}3\"/>\
         {merge_empty}\
         </mergeCells>\
         <pageMargins left=\"0.4\" right=\"0.4\" top=\"0.5\" bottom=\"0.5\" header=\"0.25\" footer=\"0.25\"/>\
         <pageSetup paperSize=\"9\" orientation=\"landscape\" fitToWidth=\"1\" fitToHeight=\"0\"/>\
         </worksheet>"
    );

    let styles_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
        <fonts count=\"6\">\
        <font><sz val=\"11\"/><name val=\"Times New Roman\"/></font>\
        <font><b/><sz val=\"11\"/><color rgb=\"FF0F172A\"/><name val=\"Times New Roman\"/></font>\
        <font><b/><sz val=\"14\"/><color rgb=\"FF0F4C81\"/><name val=\"Times New Roman\"/></font>\
        <font><b/><sz val=\"11\"/><color rgb=\"FFFFFFFF\"/><name val=\"Times New Roman\"/></font>\
        <font><sz val=\"11\"/><color rgb=\"FF991B1B\"/><name val=\"Times New Roman\"/></font>\
        <font><sz val=\"11\"/><color rgb=\"FF92400E\"/><name val=\"Times New Roman\"/></font>\
        </fonts>\
        <fills count=\"5\">\
        <fill><patternFill patternType=\"none\"/></fill>\
        <fill><patternFill patternType=\"gray125\"/></fill>\
        <fill><patternFill patternType=\"solid\"><fgColor rgb=\"FF0F4C81\"/><bgColor indexed=\"64\"/></patternFill></fill>\
        <fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFFEE2E2\"/><bgColor indexed=\"64\"/></patternFill></fill>\
        <fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFFEF3C7\"/><bgColor indexed=\"64\"/></patternFill></fill>\
        </fills>\
        <borders count=\"2\">\
        <border><left/><right/><top/><bottom/><diagonal/></border>\
        <border>\
        <left style=\"thin\"><color rgb=\"FFCBD5E1\"/></left>\
        <right style=\"thin\"><color rgb=\"FFCBD5E1\"/></right>\
        <top style=\"thin\"><color rgb=\"FFCBD5E1\"/></top>\
        <bottom style=\"thin\"><color rgb=\"FFCBD5E1\"/></bottom>\
        <diagonal/></border>\
        </borders>\
        <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
        <cellXfs count=\"11\">\
        <xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>\
        <xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyAlignment=\"1\"><alignment horizontal=\"left\" vertical=\"center\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"2\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyAlignment=\"1\"><alignment horizontal=\"center\" vertical=\"center\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyAlignment=\"1\"><alignment horizontal=\"center\" vertical=\"center\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"3\" fillId=\"2\" borderId=\"1\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\"><alignment horizontal=\"center\" vertical=\"center\" wrapText=\"1\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"1\" xfId=\"0\" applyBorder=\"1\" applyAlignment=\"1\"><alignment horizontal=\"left\" vertical=\"center\" wrapText=\"1\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"1\" xfId=\"0\" applyBorder=\"1\" applyAlignment=\"1\"><alignment horizontal=\"right\" vertical=\"center\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"4\" fillId=\"3\" borderId=\"1\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\"><alignment horizontal=\"left\" vertical=\"center\" wrapText=\"1\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"4\" fillId=\"3\" borderId=\"1\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\"><alignment horizontal=\"right\" vertical=\"center\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"5\" fillId=\"4\" borderId=\"1\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\"><alignment horizontal=\"left\" vertical=\"center\" wrapText=\"1\"/></xf>\
        <xf numFmtId=\"0\" fontId=\"5\" fillId=\"4\" borderId=\"1\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\"><alignment horizontal=\"right\" vertical=\"center\"/></xf>\
        </cellXfs>\
        <cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>\
        </styleSheet>";

    let workbook_xml = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
        xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
        <sheets><sheet name=\"NoiKiemKhongDat\" sheetId=\"1\" r:id=\"rId1\"/></sheets>\
        </workbook>";

    let workbook_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/>\
        <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
        </Relationships>";

    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
        </Relationships>";

    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
        <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
        <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
        <Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>\
        <Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\
        </Types>";

    let mut zip = ZipBuilder::new();
    zip.add_file("[Content_Types].xml", content_types.as_bytes());
    zip.add_file("_rels/.rels", root_rels.as_bytes());
    zip.add_file("xl/_rels/workbook.xml.rels", workbook_rels.as_bytes());
    zip.add_file("xl/workbook.xml", workbook_xml.as_bytes());
    zip.add_file("xl/styles.xml", styles_xml.as_bytes());
    zip.add_file("xl/worksheets/sheet1.xml", sheet_xml.as_bytes());
    zip.finish()
}

// =============================================================================
// 6. Phôi 1 — Sổ theo dõi kết quả nội kiểm hàng ngày (.docx, A4 ngang, tự tách tờ >14 cột)
// =============================================================================

struct DailyChainCol {
    chain_id: Uuid,
    equipment_name: String,
    department: String,
    test_code: String,
    lot_number: String,
    expiry_date: Option<NaiveDate>,
    level_no: i16,
    target_mean: Option<f64>,
    target_sd: Option<f64>,
}

struct DailyRunCell {
    chain_id: Uuid,
    day: u32,
    value: Option<f64>,
    qual_value: Option<String>,
    status: String,
    is_excluded: bool,
    westgard_rules: Vec<String>,
    actor_display: String,
}

struct SigmaMonthStat {
    n_points: i32,
    mean_val: Option<f64>,
    sd_val: Option<f64>,
    cv_pct: Option<f64>,
    sigma_val: Option<f64>,
    approval_status: String,
}

pub(super) async fn daily_ledger_docx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<DailyLedgerQuery>,
) -> Result<Response<Body>, ApiError> {
    let period = req.period.trim().to_owned();
    let (period_start, period_end) = validate_period_ym(&period)?;
    if let Some(level) = req.level_no
        && !(1..=3).contains(&level)
    {
        return Err(ApiError::validation(
            "Mức QC (level_no) phải nằm trong 1..=3.",
        ));
    }
    let department = optional_trimmed(req.department);

    let mut tx = begin_read(&state, &ctx).await?;
    if let Some(eq_id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", eq_id, "Không tìm thấy thiết bị.").await?;
    }

    let tenant = load_tenant_meta(&mut tx).await?;
    let window = DateWindow {
        from: period_start,
        to: period_end,
        period_ym: Some(period.clone()),
    };

    let chain_rows = sqlx::query(
        "SELECT c.id AS chain_id,
                e.name AS equipment_name,
                COALESCE(NULLIF(BTRIM(e.department), ''), NULLIF(BTRIM(tc.department), ''), 'GENERAL') AS department,
                tc.code AS test_code,
                ql.lot_number,
                COALESCE(ql.open_expiry_date, ql.closed_expiry_date) AS expiry_date,
                c.level_no,
                cl.target_mean::double precision AS target_mean,
                cl.target_sd::double precision AS target_sd
         FROM public.iqc_chains c
         JOIN public.equipment e ON e.tenant_id = c.tenant_id AND e.id = c.equipment_id
         JOIN public.test_catalogs tc ON tc.tenant_id = c.tenant_id AND tc.id = c.test_id
         JOIN public.qc_lots ql ON ql.tenant_id = c.tenant_id AND ql.id = c.qc_lot_id
         LEFT JOIN LATERAL (
           SELECT l.target_mean, l.target_sd
           FROM public.iqc_control_limits l
           WHERE l.tenant_id = c.tenant_id
             AND l.chain_id = c.id
             AND l.effective_from <= $5
             AND (l.effective_to IS NULL OR l.effective_to >= $4)
           ORDER BY l.effective_from DESC, l.created_at DESC
           LIMIT 1
         ) cl ON TRUE
         WHERE c.tenant_id = $1
           AND (
             c.is_active = TRUE
             OR EXISTS (
               SELECT 1 FROM public.iqc_runs r
               WHERE r.tenant_id = c.tenant_id AND r.chain_id = c.id
                 AND r.measured_at >= $7 AND r.measured_at < $8
             )
             OR EXISTS (
               SELECT 1 FROM public.iqc_sigma_snapshots s
               WHERE s.tenant_id = c.tenant_id AND s.chain_id = c.id AND s.period_ym = $9
             )
           )
           AND c.is_deleted = FALSE
           AND e.is_deleted = FALSE
           AND ql.is_deleted = FALSE
           AND ($2::uuid IS NULL OR c.equipment_id = $2)
           AND ($3::text IS NULL OR e.department = $3 OR tc.department = $3)
           AND ($6::smallint IS NULL OR c.level_no = $6)
         ORDER BY department ASC, e.code ASC, tc.code ASC, c.level_no ASC, c.id ASC
         LIMIT $10",
    )
    .bind(tx.tenant_id())
    .bind(req.equipment_id)
    .bind(department.as_deref())
    .bind(period_start)
    .bind(period_end)
    .bind(req.level_no)
    .bind(window.start_utc())
    .bind(window.end_exclusive_utc())
    .bind(&period)
    .bind(MAX_DAILY_CHAINS + 1)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    if chain_rows.len() as i64 > MAX_DAILY_CHAINS {
        return Err(ApiError::validation(
            "Số chuỗi nội kiểm vượt giới hạn xuất 500 chuỗi/lần; vui lòng lọc theo bộ phận hoặc thiết bị.",
        ));
    }

    let mut chains = Vec::with_capacity(chain_rows.len());
    for row in chain_rows {
        chains.push(DailyChainCol {
            chain_id: row.try_get("chain_id").map_err(database_error)?,
            equipment_name: row.try_get("equipment_name").map_err(database_error)?,
            department: row.try_get("department").map_err(database_error)?,
            test_code: row.try_get("test_code").map_err(database_error)?,
            lot_number: row.try_get("lot_number").map_err(database_error)?,
            expiry_date: row.try_get("expiry_date").map_err(database_error)?,
            level_no: row.try_get("level_no").map_err(database_error)?,
            target_mean: row.try_get("target_mean").map_err(database_error)?,
            target_sd: row.try_get("target_sd").map_err(database_error)?,
        });
    }

    let chain_ids: Vec<Uuid> = chains.iter().map(|c| c.chain_id).collect();
    let mut runs_by_chain_day: HashMap<(Uuid, u32), Vec<DailyRunCell>> = HashMap::new();
    let mut stats_by_chain: HashMap<Uuid, SigmaMonthStat> = HashMap::new();

    if !chain_ids.is_empty() {
        let run_rows = sqlx::query(
            "SELECT r.chain_id,
                    r.measured_at,
                    r.value::double precision AS value,
                    r.qual_value,
                    r.status::text AS status,
                    r.is_excluded,
                    r.westgard_rules,
                    u.full_name,
                    u.employee_code
             FROM public.iqc_runs r
             LEFT JOIN public.users u ON u.tenant_id = r.tenant_id AND u.id = r.actor_id
             WHERE r.tenant_id = $1
               AND r.chain_id = ANY($2)
               AND r.measured_at >= $3
               AND r.measured_at < $4
             ORDER BY r.measured_at ASC, r.created_at ASC",
        )
        .bind(tx.tenant_id())
        .bind(&chain_ids)
        .bind(window.start_utc())
        .bind(window.end_exclusive_utc())
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        for row in run_rows {
            let chain_id: Uuid = row.try_get("chain_id").map_err(database_error)?;
            let measured_at: DateTime<Utc> = row.try_get("measured_at").map_err(database_error)?;
            let day = vietnam_date_of(measured_at).day();
            let full_name: Option<String> = row.try_get("full_name").map_err(database_error)?;
            let emp_code: Option<String> = row.try_get("employee_code").map_err(database_error)?;
            let cell = DailyRunCell {
                chain_id,
                day,
                value: row.try_get("value").map_err(database_error)?,
                qual_value: row.try_get("qual_value").map_err(database_error)?,
                status: row.try_get("status").map_err(database_error)?,
                is_excluded: row.try_get("is_excluded").map_err(database_error)?,
                westgard_rules: row
                    .try_get::<Option<Vec<String>>, _>("westgard_rules")
                    .map_err(database_error)?
                    .unwrap_or_default(),
                actor_display: display_actor(full_name.as_deref(), emp_code.as_deref()),
            };
            runs_by_chain_day
                .entry((cell.chain_id, cell.day))
                .or_default()
                .push(cell);
        }

        let snap_rows = sqlx::query(
            "SELECT chain_id,
                    n_points,
                    mean_val::double precision AS mean_val,
                    sd_val::double precision AS sd_val,
                    cv_pct::double precision AS cv_pct,
                    sigma_val::double precision AS sigma_val,
                    approval_status::text AS approval_status
             FROM public.iqc_sigma_snapshots
             WHERE tenant_id = $1
               AND period_ym = $2
               AND chain_id = ANY($3)",
        )
        .bind(tx.tenant_id())
        .bind(&period)
        .bind(&chain_ids)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        for row in snap_rows {
            let cid: Uuid = row.try_get("chain_id").map_err(database_error)?;
            stats_by_chain.insert(
                cid,
                SigmaMonthStat {
                    n_points: row.try_get("n_points").map_err(database_error)?,
                    mean_val: row.try_get("mean_val").map_err(database_error)?,
                    sd_val: row.try_get("sd_val").map_err(database_error)?,
                    cv_pct: row.try_get("cv_pct").map_err(database_error)?,
                    sigma_val: row.try_get("sigma_val").map_err(database_error)?,
                    approval_status: row.try_get("approval_status").map_err(database_error)?,
                },
            );
        }
    }

    let lock_rows = sqlx::query(
        "SELECT department, status::text AS status, integrity_hash
         FROM public.iqc_month_locks
         WHERE tenant_id = $1
           AND period_ym = $2
           AND ($3::text IS NULL OR department = $3)
         ORDER BY department ASC",
    )
    .bind(tx.tenant_id())
    .bind(&period)
    .bind(department.as_deref())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let active_chain_depts: BTreeSet<&str> = chains.iter().map(|c| c.department.as_str()).collect();
    let mut lock_summary_parts = Vec::new();
    for row in lock_rows {
        let dept: String = row.try_get("department").map_err(database_error)?;
        let st: String = row.try_get("status").map_err(database_error)?;
        let hash: Option<String> = row.try_get("integrity_hash").map_err(database_error)?;
        if department.is_none()
            && req.equipment_id.is_some()
            && !active_chain_depts.contains(dept.as_str())
        {
            continue;
        }
        if st == "LOCKED" {
            let short_hash = hash
                .as_deref()
                .map(|h| h.chars().take(12).collect::<String>())
                .unwrap_or_else(|| "—".to_owned());
            lock_summary_parts.push(format!("{dept}: ĐÃ CHỐT SỔ (SHA-256: {short_hash}…)"));
        }
    }
    let lock_banner = if lock_summary_parts.is_empty() {
        "Trạng thái kỳ: Đang mở".to_owned()
    } else {
        lock_summary_parts.join(" · ")
    };

    tx.commit().await?;

    let days_in_month = period_end.day();
    let chunks: Vec<&[DailyChainCol]> = if chains.is_empty() {
        vec![&[]]
    } else {
        chains.chunks(MAX_TESTS_PER_DAILY_SHEET).collect()
    };
    let total_sheets = chunks.len();
    let page = PageSetup::A4_LANDSCAPE;
    let usable = page.usable_width();

    let mut body = String::new();
    for (sheet_idx, chunk) in chunks.iter().enumerate() {
        if sheet_idx > 0 {
            body.push_str(docx_page_break());
        }
        let sheet_no = sheet_idx + 1;

        let depts: BTreeSet<&str> = chunk.iter().map(|c| c.department.as_str()).collect();
        let equips: BTreeSet<&str> = chunk.iter().map(|c| c.equipment_name.as_str()).collect();
        let dept_label = if let Some(ref d) = department {
            d.clone()
        } else if depts.is_empty() {
            "Tất cả bộ phận".to_owned()
        } else {
            depts.into_iter().collect::<Vec<_>>().join(", ")
        };
        let equip_label = if equips.is_empty() {
            "Chưa có chuỗi IQC hoạt động".to_owned()
        } else {
            equips.into_iter().collect::<Vec<_>>().join(", ")
        };
        let level_label = match req.level_no {
            Some(lv) => format!("Mức L{lv}"),
            None => "Tất cả mức".to_owned(),
        };

        // Đầu trang mỗi tờ (borderless)
        let left_w = usable * 62 / 100;
        let right_w = usable - left_w;
        body.push_str(&docx_table(
            &[left_w, right_w],
            &[(
                false,
                vec![
                    DocxCell::text(format!(
                        "{}\n{}\nBộ phận: {} · Thiết bị: {}",
                        tenant.organization_name, tenant.lab_name, dept_label, equip_label
                    ))
                    .bold()
                    .size(18),
                    DocxCell::text(format!(
                        "Tờ {sheet_no}/{total_sheets}\nKỳ nội kiểm: {period} · {level_label}\n{lock_banner}"
                    ))
                    .align("right")
                    .size(18),
                ],
            )],
            false,
        ));

        body.push_str(&docx_paragraph(
            "SỔ THEO DÕI KẾT QUẢ NỘI KIỂM HÀNG NGÀY",
            "center",
            true,
            false,
            26,
            80,
            60,
        ));

        if chunk.is_empty() {
            body.push_str(&docx_paragraph(
                "Không có chuỗi nội kiểm hoạt động phù hợp bộ lọc trong kỳ này.",
                "center",
                false,
                true,
                20,
                120,
                120,
            ));
        } else {
            let n_cols = chunk.len();
            let day_w: u32 = 620;
            let actor_w: u32 = 1380;
            let note_w: u32 = 1780;
            let rem_w = usable.saturating_sub(day_w + actor_w + note_w);
            let test_w = (rem_w / n_cols as u32).max(600);
            let mut col_widths = Vec::with_capacity(n_cols + 3);
            col_widths.push(day_w);
            for _ in 0..n_cols {
                col_widths.push(test_w);
            }
            col_widths.push(actor_w);
            col_widths.push(usable.saturating_sub(day_w + actor_w + test_w * n_cols as u32));

            let mut rows: Vec<(bool, Vec<DocxCell>)> =
                Vec::with_capacity(days_in_month as usize + 8);

            // Header Row 1: Tên xét nghiệm + Mức
            let mut h1 = vec![
                DocxCell::text("Ngày")
                    .bold()
                    .align("center")
                    .size(16)
                    .fill("0F4C81")
                    .color("FFFFFF"),
            ];
            for c in *chunk {
                h1.push(
                    DocxCell::text(format!("{}\n(L{})", c.test_code, c.level_no))
                        .bold()
                        .align("center")
                        .size(16)
                        .fill("0F4C81")
                        .color("FFFFFF"),
                );
            }
            h1.push(
                DocxCell::text("Người thực hiện")
                    .bold()
                    .align("center")
                    .size(16)
                    .fill("0F4C81")
                    .color("FFFFFF"),
            );
            h1.push(
                DocxCell::text("Ghi chú / Vi phạm")
                    .bold()
                    .align("center")
                    .size(16)
                    .fill("0F4C81")
                    .color("FFFFFF"),
            );
            rows.push((true, h1));

            // Header Row 2: Lô QC
            let mut h_lot = vec![
                DocxCell::text("Lô QC")
                    .bold()
                    .align("center")
                    .size(15)
                    .fill("F1F5F9"),
            ];
            for c in *chunk {
                h_lot.push(
                    DocxCell::text(&c.lot_number)
                        .align("center")
                        .size(15)
                        .fill("F1F5F9"),
                );
            }
            h_lot.push(DocxCell::text("").size(15).fill("F1F5F9"));
            h_lot.push(DocxCell::text("").size(15).fill("F1F5F9"));
            rows.push((true, h_lot));

            // Header Row 3: HSD
            let mut h_exp = vec![
                DocxCell::text("HSD")
                    .bold()
                    .align("center")
                    .size(15)
                    .fill("F8FAFC"),
            ];
            for c in *chunk {
                let exp = c
                    .expiry_date
                    .map(format_vn_date)
                    .unwrap_or_else(|| "—".to_owned());
                h_exp.push(DocxCell::text(exp).align("center").size(15).fill("F8FAFC"));
            }
            h_exp.push(DocxCell::text("").size(15).fill("F8FAFC"));
            h_exp.push(DocxCell::text("").size(15).fill("F8FAFC"));
            rows.push((true, h_exp));

            // Header Row 4: Mean ± SD
            let mut h_target = vec![
                DocxCell::text("Mean±SD")
                    .bold()
                    .align("center")
                    .size(15)
                    .fill("F1F5F9"),
            ];
            for c in *chunk {
                let label = match (c.target_mean, c.target_sd) {
                    (Some(m), Some(s)) if m.is_finite() && s.is_finite() => {
                        format!("{}±{}", format_num(m, 2), format_num(s, 2))
                    }
                    _ => "—".to_owned(),
                };
                h_target.push(
                    DocxCell::text(label)
                        .align("center")
                        .size(15)
                        .fill("F1F5F9"),
                );
            }
            h_target.push(DocxCell::text("").size(15).fill("F1F5F9"));
            h_target.push(DocxCell::text("").size(15).fill("F1F5F9"));
            rows.push((true, h_target));

            // Các dòng ngày 1..=days_in_month
            for day in 1..=days_in_month {
                let mut row_cells = Vec::with_capacity(n_cols + 3);
                row_cells.push(DocxCell::text(format!("{day:02}")).align("center").size(16));

                let mut day_actors: BTreeSet<String> = BTreeSet::new();
                let mut day_notes: Vec<String> = Vec::new();

                for c in *chunk {
                    if let Some(entries) = runs_by_chain_day.get(&(c.chain_id, day)) {
                        let mut parts = Vec::with_capacity(entries.len());
                        let mut has_reject = false;
                        let mut has_warn = false;
                        let mut all_excluded = true;

                        for e in entries {
                            if !e.actor_display.is_empty() {
                                day_actors.insert(e.actor_display.clone());
                            }
                            let val_str = match (e.value, e.qual_value.as_deref()) {
                                (Some(v), _) => format_num(v, 2),
                                (None, Some(q)) => q.to_owned(),
                                _ => "—".to_owned(),
                            };
                            if e.is_excluded {
                                parts.push(format!("({val_str}) [LT]"));
                            } else {
                                all_excluded = false;
                                match e.status.as_str() {
                                    "REJECT" => {
                                        has_reject = true;
                                        parts.push(format!("{val_str} [LỖI]"));
                                        if !e.westgard_rules.is_empty() {
                                            day_notes.push(format!(
                                                "{}: {}",
                                                c.test_code,
                                                e.westgard_rules.join(",")
                                            ));
                                        }
                                    }
                                    "WARNING" => {
                                        has_warn = true;
                                        parts.push(format!("{val_str} [CB]"));
                                        if !e.westgard_rules.is_empty() {
                                            day_notes.push(format!(
                                                "{}: {}",
                                                c.test_code,
                                                e.westgard_rules.join(",")
                                            ));
                                        }
                                    }
                                    _ => parts.push(val_str),
                                }
                            }
                        }

                        let mut cell = DocxCell::text(parts.join("\n")).align("right").size(15);
                        if all_excluded {
                            cell = cell.italic().fill("F1F5F9").color("64748B");
                        } else if has_reject {
                            cell = cell.bold().fill("FEE2E2").color("991B1B");
                        } else if has_warn {
                            cell = cell.bold().fill("FEF3C7").color("92400E");
                        }
                        row_cells.push(cell);
                    } else {
                        row_cells.push(DocxCell::text("").align("right").size(15));
                    }
                }

                let actors_text = day_actors.into_iter().collect::<Vec<_>>().join(", ");
                let notes_text = day_notes.join("; ");
                row_cells.push(DocxCell::text(actors_text).size(15));
                row_cells.push(DocxCell::text(notes_text).size(15));
                rows.push((false, row_cells));
            }

            // Dòng thống kê cuối tháng (từ iqc_sigma_snapshots nếu có, ngược lại tính trực tiếp trên điểm hợp lệ)
            let mut stat_n = vec![
                DocxCell::text("Thống kê N")
                    .bold()
                    .align("center")
                    .size(15)
                    .fill("E2E8F0"),
            ];
            let mut stat_ms = vec![
                DocxCell::text("Mean / SD")
                    .bold()
                    .align("center")
                    .size(15)
                    .fill("F1F5F9"),
            ];
            let mut stat_cv = vec![
                DocxCell::text("CV% / Sigma")
                    .bold()
                    .align("center")
                    .size(15)
                    .fill("F8FAFC"),
            ];

            for c in *chunk {
                if let Some(snap) = stats_by_chain.get(&c.chain_id) {
                    let lock_tag = if snap.approval_status == "LOCKED" {
                        " (Chốt)"
                    } else {
                        ""
                    };
                    stat_n.push(
                        DocxCell::text(format!("{}{lock_tag}", snap.n_points))
                            .align("right")
                            .size(15)
                            .fill("E2E8F0"),
                    );
                    let ms = match (snap.mean_val, snap.sd_val) {
                        (Some(m), Some(s)) => {
                            format!("{} / {}", format_num(m, 2), format_num(s, 2))
                        }
                        _ => "—".to_owned(),
                    };
                    stat_ms.push(DocxCell::text(ms).align("right").size(15).fill("F1F5F9"));
                    let cs = match (
                        snap.cv_pct.filter(|v| v.is_finite()),
                        snap.sigma_val.filter(|v| v.is_finite()),
                    ) {
                        (Some(cv), Some(sg)) => format!("{cv:.2}% / {sg:.2}σ"),
                        (Some(cv), None) => format!("{cv:.2}% / —"),
                        _ => "—".to_owned(),
                    };
                    stat_cv.push(DocxCell::text(cs).align("right").size(15).fill("F8FAFC"));
                } else {
                    // Tính nhanh từ các điểm không bị loại trừ trong tháng
                    let mut vals = Vec::new();
                    for day in 1..=days_in_month {
                        if let Some(entries) = runs_by_chain_day.get(&(c.chain_id, day)) {
                            for e in entries {
                                if !e.is_excluded
                                    && e.status != "PENDING"
                                    && let Some(v) = e.value
                                    && v.is_finite()
                                {
                                    vals.push(v);
                                }
                            }
                        }
                    }
                    stat_n.push(
                        DocxCell::text(vals.len().to_string())
                            .align("right")
                            .size(15)
                            .fill("E2E8F0"),
                    );
                    if vals.len() >= 2 {
                        let n = vals.len() as f64;
                        let mean = vals.iter().sum::<f64>() / n;
                        let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
                        let sd = var.sqrt();
                        let cv = if mean.abs() > f64::EPSILON {
                            Some((sd / mean.abs()) * 100.0)
                        } else {
                            None
                        };
                        stat_ms.push(
                            DocxCell::text(format!(
                                "{} / {}",
                                format_num(mean, 2),
                                format_num(sd, 2)
                            ))
                            .align("right")
                            .size(15)
                            .fill("F1F5F9"),
                        );
                        stat_cv.push(
                            DocxCell::text(
                                cv.map(|x| format!("{x:.2}%"))
                                    .unwrap_or_else(|| "—".to_owned()),
                            )
                            .align("right")
                            .size(15)
                            .fill("F8FAFC"),
                        );
                    } else {
                        stat_ms.push(DocxCell::text("—").align("right").size(15).fill("F1F5F9"));
                        stat_cv.push(DocxCell::text("—").align("right").size(15).fill("F8FAFC"));
                    }
                }
            }
            for srow in [&mut stat_n, &mut stat_ms, &mut stat_cv] {
                srow.push(DocxCell::text("").size(15).fill("F8FAFC"));
                srow.push(DocxCell::text("").size(15).fill("F8FAFC"));
            }
            rows.push((false, stat_n));
            rows.push((false, stat_ms));
            rows.push((false, stat_cv));

            body.push_str(&docx_table(&col_widths, &rows, true));
        }

        body.push_str(&docx_paragraph(
            "Chú thích: [CB] Cảnh báo (WARNING) · [LỖI] Không đạt (REJECT) · [LT] Điểm loại trừ (is_excluded).",
            "left",
            false,
            true,
            16,
            60,
            80,
        ));

        // Khung chữ ký lặp lại ở cuối mỗi tờ (borderless 3 cột)
        let sig_w = usable / 3;
        body.push_str(&docx_table(
            &[sig_w, sig_w, usable - sig_w * 2],
            &[(
                false,
                vec![
                    DocxCell::text("NGƯỜI THỰC HIỆN\n(Ký, ghi rõ họ tên)\n\n\n")
                        .bold()
                        .align("center")
                        .size(18),
                    DocxCell::text("NGƯỜI XEM XÉT (QA)\n(Ký, ghi rõ họ tên)\n\n\n")
                        .bold()
                        .align("center")
                        .size(18),
                    DocxCell::text("TRƯỞNG KHOA XÉT NGHIỆM\n(Ký, ghi rõ họ tên)\n\n\n")
                        .bold()
                        .align("center")
                        .size(18),
                ],
            )],
            false,
        ));
    }

    let bytes = package_docx(
        page,
        &tenant.lab_name,
        &format!("Sổ theo dõi nội kiểm hàng ngày · Kỳ {period}"),
        &format!(
            "{} · Hệ thống quản lý chất lượng VIETQORA",
            tenant.organization_name
        ),
        &body,
    )?;

    let filename = format!("so-theo-doi-noi-kiem-{period}.docx");
    build_attachment_response(DOCX_CONTENT_TYPE, &filename, bytes)
}

// =============================================================================
// 7. Phôi 2 — Bảng ghi nhận nội kiểm không đạt (.xlsx)
// =============================================================================

struct NonconformingRow {
    sort_ts: DateTime<Utc>,
    run_date_display: String,
    equipment_display: String,
    test_display: String,
    lot_display: String,
    level_display: String,
    status: String,
    numeric_value: Option<f64>,
    value_display: String,
    mean_sd_display: String,
    z_score: Option<f64>,
    rules_display: String,
    capa_code: String,
    root_cause_action: String,
    rerun_display: String,
    performer: String,
    approver: String,
}

fn extract_capa_summary(part_a: Option<&Value>, part_b: Option<&Value>) -> String {
    let mut parts = Vec::new();
    if let Some(b) = part_b {
        for key in [
            "root_cause",
            "root_cause_summary",
            "corrective_action",
            "summary",
        ] {
            if let Some(s) = b
                .get(key)
                .and_then(Value::as_str)
                .and_then(non_empty_trimmed)
            {
                parts.push(s.to_owned());
            }
        }
    }
    if parts.is_empty()
        && let Some(a) = part_a
    {
        for key in ["immediate_action", "description", "summary"] {
            if let Some(s) = a
                .get(key)
                .and_then(Value::as_str)
                .and_then(non_empty_trimmed)
            {
                parts.push(s.to_owned());
            }
        }
    }
    parts.join(" · ")
}

pub(super) async fn nonconforming_xlsx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<NonconformingQuery>,
) -> Result<Response<Body>, ApiError> {
    let window = resolve_date_window(None, req.from, req.to)?;
    if (window.to - window.from).num_days() >= MAX_EXPORT_RANGE_DAYS {
        return Err(ApiError::validation(
            "Khoảng thời gian xuất tối đa là 366 ngày.",
        ));
    }

    let mut tx = begin_read(&state, &ctx).await?;
    let mut equipment_label: Option<String> = None;
    if let Some(eq_id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", eq_id, "Không tìm thấy thiết bị.").await?;
        let eq_name: String = sqlx::query_scalar(
            "SELECT name FROM public.equipment WHERE tenant_id = $1 AND id = $2",
        )
        .bind(tx.tenant_id())
        .bind(eq_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        equipment_label = Some(eq_name);
    }

    let tenant = load_tenant_meta(&mut tx).await?;
    let mut rows: Vec<NonconformingRow> = Vec::new();

    // 1. Lượt IQC định lượng vi phạm (WARNING / REJECT)
    let quant_rows = sqlx::query(
        "SELECT r.measured_at,
                e.name AS equipment_name,
                tc.code AS test_code,
                tc.name AS test_name,
                ql.lot_number,
                r.level_no,
                r.status::text AS status,
                r.value::double precision AS value,
                r.qual_value,
                r.z_score::double precision AS z_score,
                r.westgard_rules,
                r.corrective_note,
                cl.target_mean::double precision AS target_mean,
                cl.target_sd::double precision AS target_sd,
                u_act.full_name AS actor_name,
                u_act.employee_code AS actor_code,
                capa.ticket_code AS capa_code,
                capa.part_a_json,
                capa.part_b_root_cause_json,
                rerun.value::double precision AS rerun_value,
                rerun.measured_at AS rerun_at,
                u_lock.full_name AS approver_name,
                u_lock.employee_code AS approver_code
         FROM public.iqc_runs r
         JOIN public.equipment e ON e.tenant_id = r.tenant_id AND e.id = r.equipment_id
         JOIN public.test_catalogs tc ON tc.tenant_id = r.tenant_id AND tc.id = r.test_id
         JOIN public.qc_lots ql ON ql.tenant_id = r.tenant_id AND ql.id = r.qc_lot_id
         LEFT JOIN public.iqc_control_limits cl
           ON cl.tenant_id = r.tenant_id AND cl.id = r.control_limit_id
         LEFT JOIN public.users u_act
           ON u_act.tenant_id = r.tenant_id AND u_act.id = r.actor_id
         LEFT JOIN LATERAL (
           SELECT ct.ticket_code, ct.part_a_json, ct.part_b_root_cause_json
           FROM public.iqc_violations v
           JOIN public.capa_tickets ct
             ON ct.tenant_id = v.tenant_id AND ct.id = v.capa_ticket_id
           WHERE v.tenant_id = r.tenant_id AND v.run_id = r.id
           ORDER BY v.id ASC
           LIMIT 1
         ) capa ON TRUE
         LEFT JOIN LATERAL (
           SELECT r2.value, r2.measured_at
           FROM public.iqc_runs r2
           WHERE r2.tenant_id = r.tenant_id
             AND r2.chain_id = r.chain_id
             AND r2.measured_at > r.measured_at
             AND r2.status = 'PASS'
             AND r2.is_excluded = FALSE
           ORDER BY r2.measured_at ASC
           LIMIT 1
         ) rerun ON TRUE
         LEFT JOIN LATERAL (
           SELECT ml.locked_by, ml.qa_checked_by
           FROM public.iqc_month_locks ml
           WHERE ml.tenant_id = r.tenant_id
             AND ml.department = COALESCE(NULLIF(BTRIM(e.department), ''), NULLIF(BTRIM(tc.department), ''), 'GENERAL')
             AND ml.period_ym = to_char(r.measured_at AT TIME ZONE 'Asia/Ho_Chi_Minh', 'YYYY-MM')
             AND ml.status = 'LOCKED'
           ORDER BY ml.locked_at DESC NULLS LAST
           LIMIT 1
         ) ml ON TRUE
         LEFT JOIN public.users u_lock
           ON u_lock.tenant_id = r.tenant_id AND u_lock.id = COALESCE(ml.locked_by, ml.qa_checked_by)
         WHERE r.tenant_id = $1
           AND r.status IN ('WARNING', 'REJECT')
           AND r.is_excluded = FALSE
           AND r.measured_at >= $2
           AND r.measured_at < $3
           AND ($4::uuid IS NULL OR r.equipment_id = $4)
         ORDER BY r.measured_at ASC, r.created_at ASC
         LIMIT $5",
    )
    .bind(tx.tenant_id())
    .bind(window.start_utc())
    .bind(window.end_exclusive_utc())
    .bind(req.equipment_id)
    .bind(MAX_EXPORT_ROWS + 1)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    if quant_rows.len() as i64 > MAX_EXPORT_ROWS {
        return Err(ApiError::validation(
            "Số dòng nội kiểm không đạt vượt giới hạn 5.000 dòng/lần; vui lòng thu hẹp khoảng ngày hoặc chọn thiết bị.",
        ));
    }

    for row in quant_rows {
        let measured_at: DateTime<Utc> = row.try_get("measured_at").map_err(database_error)?;
        let decimal_places: i16 = 2;
        let value: Option<f64> = row.try_get("value").map_err(database_error)?;
        let qual_value: Option<String> = row.try_get("qual_value").map_err(database_error)?;
        let mean: Option<f64> = row.try_get("target_mean").map_err(database_error)?;
        let sd: Option<f64> = row.try_get("target_sd").map_err(database_error)?;
        let rules: Vec<String> = row
            .try_get::<Option<Vec<String>>, _>("westgard_rules")
            .map_err(database_error)?
            .unwrap_or_default();
        let corrective_note: Option<String> =
            row.try_get("corrective_note").map_err(database_error)?;
        let part_a: Option<Value> = row.try_get("part_a_json").map_err(database_error)?;
        let part_b: Option<Value> = row
            .try_get("part_b_root_cause_json")
            .map_err(database_error)?;
        let rerun_val: Option<f64> = row.try_get("rerun_value").map_err(database_error)?;
        let rerun_at: Option<DateTime<Utc>> = row.try_get("rerun_at").map_err(database_error)?;

        let mean_sd_display = match (mean, sd) {
            (Some(m), Some(s)) if m.is_finite() && s.is_finite() => {
                format!(
                    "{} ± {}",
                    format_num(m, decimal_places),
                    format_num(s, decimal_places)
                )
            }
            _ => String::new(),
        };

        let capa_summary = extract_capa_summary(part_a.as_ref(), part_b.as_ref());
        let root_cause_action = match (
            corrective_note.as_deref().and_then(non_empty_trimmed),
            non_empty_trimmed(&capa_summary),
        ) {
            (Some(n), Some(c)) if n != c => format!("{n} | CAPA: {c}"),
            (Some(n), _) => n.to_owned(),
            (None, Some(c)) => c.to_owned(),
            (None, None) => String::new(),
        };

        let rerun_display = match (rerun_val, rerun_at) {
            (Some(v), Some(ts)) => format!(
                "{} (Đạt · {})",
                format_num(v, decimal_places),
                format_vn_datetime(ts)
            ),
            _ => String::new(),
        };

        let actor_name: Option<String> = row.try_get("actor_name").map_err(database_error)?;
        let actor_code: Option<String> = row.try_get("actor_code").map_err(database_error)?;
        let approver_name: Option<String> = row.try_get("approver_name").map_err(database_error)?;
        let approver_code: Option<String> = row.try_get("approver_code").map_err(database_error)?;
        let test_code: String = row.try_get("test_code").map_err(database_error)?;
        let test_name: String = row.try_get("test_name").map_err(database_error)?;

        rows.push(NonconformingRow {
            sort_ts: measured_at,
            run_date_display: format_vn_datetime(measured_at),
            equipment_display: row.try_get("equipment_name").map_err(database_error)?,
            test_display: format!("{test_code} — {test_name}"),
            lot_display: row.try_get("lot_number").map_err(database_error)?,
            level_display: format!(
                "L{}",
                row.try_get::<i16, _>("level_no").map_err(database_error)?
            ),
            status: row.try_get("status").map_err(database_error)?,
            numeric_value: value,
            value_display: value
                .map(|v| format_num(v, decimal_places))
                .or(qual_value)
                .unwrap_or_default(),
            mean_sd_display,
            z_score: row.try_get("z_score").map_err(database_error)?,
            rules_display: rules.join(", "),
            capa_code: row
                .try_get::<Option<String>, _>("capa_code")
                .map_err(database_error)?
                .unwrap_or_default(),
            root_cause_action,
            rerun_display,
            performer: display_actor(actor_name.as_deref(), actor_code.as_deref()),
            approver: display_actor(approver_name.as_deref(), approver_code.as_deref()),
        });
    }

    // 2. Phiếu IQC Định tính KHÔNG ĐẠT (FAIL)
    let qual_rows = sqlx::query(
        "SELECT qr.performed_at,
                qr.performed_date,
                COALESCE(e.name, 'Test nhanh / Thủ công') AS equipment_name,
                COALESCE(tc.code || ' — ' || tc.name, qr.reagent_name) AS test_display,
                qr.reagent_lot,
                qr.record_code,
                qr.notes,
                qr.review_note,
                ct.ticket_code AS capa_code,
                ct.part_a_json,
                ct.part_b_root_cause_json,
                u_perf.full_name AS perf_name,
                u_perf.employee_code AS perf_code,
                u_rev.full_name AS rev_name,
                u_rev.employee_code AS rev_code
         FROM public.iqc_qualitative_records qr
         LEFT JOIN public.equipment e ON e.tenant_id = qr.tenant_id AND e.id = qr.equipment_id
         LEFT JOIN public.test_catalogs tc ON tc.tenant_id = qr.tenant_id AND tc.id = qr.test_id
         LEFT JOIN public.capa_tickets ct ON ct.tenant_id = qr.tenant_id AND ct.id = qr.capa_ticket_id
         LEFT JOIN public.users u_perf ON u_perf.tenant_id = qr.tenant_id AND u_perf.id = qr.performed_by
         LEFT JOIN public.users u_rev ON u_rev.tenant_id = qr.tenant_id AND u_rev.id = qr.reviewed_by
         WHERE qr.tenant_id = $1
           AND qr.conclusion = 'FAIL'
           AND qr.performed_date >= $2
           AND qr.performed_date <= $3
           AND ($4::uuid IS NULL OR qr.equipment_id = $4)
         ORDER BY qr.performed_at ASC
         LIMIT $5",
    )
    .bind(tx.tenant_id())
    .bind(window.from)
    .bind(window.to)
    .bind(req.equipment_id)
    .bind(MAX_EXPORT_ROWS + 1)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    if (rows.len() + qual_rows.len()) as i64 > MAX_EXPORT_ROWS {
        return Err(ApiError::validation(
            "Tổng số dòng nội kiểm không đạt vượt giới hạn 5.000 dòng/lần; vui lòng thu hẹp khoảng ngày.",
        ));
    }

    for row in qual_rows {
        let performed_at: DateTime<Utc> = row.try_get("performed_at").map_err(database_error)?;
        let performed_date: NaiveDate = row.try_get("performed_date").map_err(database_error)?;
        let notes: Option<String> = row.try_get("notes").map_err(database_error)?;
        let review_note: Option<String> = row.try_get("review_note").map_err(database_error)?;
        let part_a: Option<Value> = row.try_get("part_a_json").map_err(database_error)?;
        let part_b: Option<Value> = row
            .try_get("part_b_root_cause_json")
            .map_err(database_error)?;
        let capa_summary = extract_capa_summary(part_a.as_ref(), part_b.as_ref());

        let mut action_parts = Vec::new();
        if let Some(n) = notes.as_deref().and_then(non_empty_trimmed) {
            action_parts.push(n.to_owned());
        }
        if let Some(rn) = review_note.as_deref().and_then(non_empty_trimmed) {
            action_parts.push(rn.to_owned());
        }
        if let Some(c) = non_empty_trimmed(&capa_summary) {
            action_parts.push(format!("CAPA: {c}"));
        }

        let perf_name: Option<String> = row.try_get("perf_name").map_err(database_error)?;
        let perf_code: Option<String> = row.try_get("perf_code").map_err(database_error)?;
        let rev_name: Option<String> = row.try_get("rev_name").map_err(database_error)?;
        let rev_code: Option<String> = row.try_get("rev_code").map_err(database_error)?;
        let record_code: String = row.try_get("record_code").map_err(database_error)?;

        rows.push(NonconformingRow {
            sort_ts: performed_at,
            run_date_display: format_vn_date(performed_date),
            equipment_display: row.try_get("equipment_name").map_err(database_error)?,
            test_display: row.try_get("test_display").map_err(database_error)?,
            lot_display: row.try_get("reagent_lot").map_err(database_error)?,
            level_display: "Định tính".to_owned(),
            status: "FAIL".to_owned(),
            numeric_value: None,
            value_display: format!("Không đạt ({record_code})"),
            mean_sd_display: "Vạch C/T".to_owned(),
            z_score: None,
            rules_display: "Định tính FAIL".to_owned(),
            capa_code: row
                .try_get::<Option<String>, _>("capa_code")
                .map_err(database_error)?
                .unwrap_or_default(),
            root_cause_action: action_parts.join(" · "),
            rerun_display: String::new(),
            performer: display_actor(perf_name.as_deref(), perf_code.as_deref()),
            approver: display_actor(rev_name.as_deref(), rev_code.as_deref()),
        });
    }

    rows.sort_by_key(|r| r.sort_ts);
    tx.commit().await?;

    let bytes = package_nonconforming_xlsx(
        &tenant,
        window.from,
        window.to,
        equipment_label.as_deref(),
        &rows,
    )?;
    let filename = format!(
        "bang-ghi-nhan-noi-kiem-khong-dat-{}-den-{}.xlsx",
        window.from.format("%Y-%m-%d"),
        window.to.format("%Y-%m-%d")
    );
    build_attachment_response(XLSX_CONTENT_TYPE, &filename, bytes)
}

// =============================================================================
// 8. Phôi 3 — Kế hoạch thực hiện nội kiểm năm (.docx, A4 dọc)
// =============================================================================

struct PlanTestAggregate {
    test_name: String,
    method_name: String,
    levels: BTreeSet<i16>,
    frequencies: BTreeSet<&'static str>,
    qc_samples: BTreeSet<String>,
    rules: BTreeSet<String>,
    tea_percent: Option<f64>,
}

fn extract_enabled_rules(rules_json: Option<&Value>) -> Vec<String> {
    let Some(val) = rules_json else {
        return Vec::new();
    };
    if let Some(obj) = val.as_object() {
        let mut enabled: Vec<String> = obj
            .iter()
            .filter_map(|(k, v)| match v {
                Value::Bool(true) => Some(k.clone()),
                Value::String(s) if !s.eq_ignore_ascii_case("OFF") && !s.is_empty() => {
                    Some(k.clone())
                }
                _ => None,
            })
            .collect();
        enabled.sort();
        return enabled;
    }
    if let Some(arr) = val.as_array() {
        let mut enabled: Vec<String> = arr
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        enabled.sort();
        return enabled;
    }
    Vec::new()
}

pub(super) async fn annual_plan_docx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<AnnualPlanQuery>,
) -> Result<Response<Body>, ApiError> {
    if !(MIN_PLAN_YEAR..=MAX_PLAN_YEAR).contains(&req.year) {
        return Err(ApiError::validation(
            "Năm kế hoạch (year) phải nằm trong khoảng 2000..=2100.",
        ));
    }
    let department = optional_trimmed(req.department);

    let mut tx = begin_read(&state, &ctx).await?;
    let tenant = load_tenant_meta(&mut tx).await?;

    let rows = sqlx::query(
        "SELECT COALESCE(NULLIF(BTRIM(e.department), ''), NULLIF(BTRIM(tc.department), ''), 'GENERAL') AS department,
                e.code AS eq_code,
                e.name AS eq_name,
                tc.code AS test_code,
                tc.name AS test_name,
                tc.data_type::text AS data_type,
                COALESCE(cl.tea_percent, tc.tea_percent)::double precision AS tea_percent,
                c.level_no,
                c.method_name,
                ql.name AS lot_name,
                ql.manufacturer AS lot_mfg,
                s.frequency::text AS schedule_freq,
                wc.rules_json
         FROM public.iqc_chains c
         JOIN public.equipment e ON e.tenant_id = c.tenant_id AND e.id = c.equipment_id
         JOIN public.test_catalogs tc ON tc.tenant_id = c.tenant_id AND tc.id = c.test_id
         JOIN public.qc_lots ql ON ql.tenant_id = c.tenant_id AND ql.id = c.qc_lot_id
         LEFT JOIN LATERAL (
           SELECT sc.frequency
           FROM public.iqc_schedules sc
           WHERE sc.tenant_id = c.tenant_id AND sc.chain_id = c.id AND sc.is_active = TRUE
           ORDER BY sc.updated_at DESC
           LIMIT 1
         ) s ON TRUE
         LEFT JOIN public.iqc_westgard_configs wc
           ON wc.tenant_id = c.tenant_id AND wc.chain_id = c.id
         LEFT JOIN LATERAL (
           SELECT l.tea_percent
           FROM public.iqc_control_limits l
           WHERE l.tenant_id = c.tenant_id AND l.chain_id = c.id
           ORDER BY l.effective_from DESC, l.created_at DESC
           LIMIT 1
         ) cl ON TRUE
         WHERE c.tenant_id = $1
           AND c.is_active = TRUE
           AND c.is_deleted = FALSE
           AND e.is_deleted = FALSE
           AND ql.is_deleted = FALSE
           AND ($2::text IS NULL OR e.department = $2 OR tc.department = $2)
         ORDER BY department ASC, e.code ASC, tc.code ASC, c.level_no ASC",
    )
    .bind(tx.tenant_id())
    .bind(department.as_deref())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    tx.commit().await?;

    // Gom nhóm động: Bộ phận -> Máy xét nghiệm -> Xét nghiệm
    let mut tree: BTreeMap<String, BTreeMap<String, BTreeMap<String, PlanTestAggregate>>> =
        BTreeMap::new();
    let mut total_equips: BTreeSet<String> = BTreeSet::new();
    let mut total_tests: BTreeSet<(String, String)> = BTreeSet::new();

    for row in rows {
        let dept: String = row.try_get("department").map_err(database_error)?;
        let eq_code: String = row.try_get("eq_code").map_err(database_error)?;
        let eq_name: String = row.try_get("eq_name").map_err(database_error)?;
        let test_code: String = row.try_get("test_code").map_err(database_error)?;
        let test_name: String = row.try_get("test_name").map_err(database_error)?;
        let data_type: String = row.try_get("data_type").map_err(database_error)?;
        let tea_percent: Option<f64> = row.try_get("tea_percent").map_err(database_error)?;
        let level_no: i16 = row.try_get("level_no").map_err(database_error)?;
        let method_name: Option<String> = row.try_get("method_name").map_err(database_error)?;
        let lot_name: String = row.try_get("lot_name").map_err(database_error)?;
        let lot_mfg: Option<String> = row.try_get("lot_mfg").map_err(database_error)?;
        let schedule_freq: Option<String> = row.try_get("schedule_freq").map_err(database_error)?;
        let rules_json: Option<Value> = row.try_get("rules_json").map_err(database_error)?;

        let eq_key = format!("{eq_code} — {eq_name}");
        total_equips.insert(eq_key.clone());
        total_tests.insert((eq_key.clone(), test_code.clone()));

        let method_display = method_name
            .as_deref()
            .and_then(non_empty_trimmed)
            .unwrap_or(match data_type.as_str() {
                "QUAL" => "Định tính",
                "SEMI_QUANT" => "Bán định lượng",
                _ => "Định lượng tự động",
            })
            .to_owned();

        let sample_label = match lot_mfg.as_deref().and_then(non_empty_trimmed) {
            Some(mfg) => format!("{lot_name} ({mfg})"),
            None => lot_name,
        };

        let entry = tree
            .entry(dept)
            .or_default()
            .entry(eq_key)
            .or_default()
            .entry(test_code.clone())
            .or_insert_with(|| PlanTestAggregate {
                test_name: format!("{test_code} — {test_name}"),
                method_name: method_display,
                levels: BTreeSet::new(),
                frequencies: BTreeSet::new(),
                qc_samples: BTreeSet::new(),
                rules: BTreeSet::new(),
                tea_percent,
            });
        entry.levels.insert(level_no);
        entry
            .frequencies
            .insert(translate_frequency(schedule_freq.as_deref()));
        entry.qc_samples.insert(sample_label);
        for rule in extract_enabled_rules(rules_json.as_ref()) {
            entry.rules.insert(rule);
        }
        if entry.tea_percent.is_none() {
            entry.tea_percent = tea_percent;
        }
    }

    let page = PageSetup::A4_PORTRAIT;
    let usable = page.usable_width();
    let half = usable / 2;

    let mut body = String::new();
    // Quốc hiệu & Đơn vị (borderless 2 cột)
    body.push_str(&docx_table(
        &[half, usable - half],
        &[(
            false,
            vec![
                DocxCell::text(format!(
                    "{}\n{}\nSố: ....../KH-IQC-{}",
                    tenant.organization_name.to_uppercase(),
                    tenant.lab_name.to_uppercase(),
                    req.year
                ))
                .bold()
                .align("center")
                .size(20),
                DocxCell::text(format!(
                    "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM\nĐộc lập - Tự do - Hạnh phúc\nNgày .... tháng .... năm {}",
                    req.year
                ))
                .bold()
                .align("center")
                .size(20),
            ],
        )],
        false,
    ));

    body.push_str(&docx_paragraph(
        &format!(
            "KẾ HOẠCH THỰC HIỆN NỘI KIỂM TRA CHẤT LƯỢNG XÉT NGHIỆM NĂM {}",
            req.year
        ),
        "center",
        true,
        false,
        26,
        160,
        100,
    ));

    let scope_desc = match department.as_deref() {
        Some(d) => format!("Bộ phận {d}"),
        None => "Toàn bộ các bộ phận chuyên môn".to_owned(),
    };
    body.push_str(&docx_paragraph(
        "1. Mục tiêu và phạm vi áp dụng",
        "left",
        true,
        false,
        22,
        100,
        40,
    ));
    body.push_str(&docx_paragraph(
        &format!(
            "Thiết lập lịch và tiêu chuẩn nội kiểm tra chất lượng xét nghiệm (IQC) thống nhất tại {} ({scope_desc}) trong năm {}, bao gồm {} thiết bị và {} chỉ tiêu xét nghiệm đang hoạt động.",
            tenant.lab_name,
            req.year,
            total_equips.len(),
            total_tests.len()
        ),
        "left",
        false,
        false,
        20,
        20,
        80,
    ));

    body.push_str(&docx_paragraph(
        "2. Danh mục chỉ tiêu nội kiểm theo Bộ phận — Thiết bị — Xét nghiệm",
        "left",
        true,
        false,
        22,
        100,
        60,
    ));

    if tree.is_empty() {
        body.push_str(&docx_paragraph(
            "Chưa có chuỗi nội kiểm hoạt động trong danh mục để lập kế hoạch.",
            "center",
            false,
            true,
            20,
            80,
            80,
        ));
    } else {
        // 8 cột: STT | Xét nghiệm | Phương pháp | Số mức | Tần suất | Mẫu nội kiểm | Tiêu chuẩn đánh giá | Chu kỳ rà soát
        let col_widths = [500, 1750, 1150, 820, 1180, 1450, 1850, usable - 8700];
        let mut dept_idx = 0usize;
        for (dept_name, equips) in &tree {
            dept_idx += 1;
            body.push_str(&docx_paragraph(
                &format!("2.{dept_idx}. Bộ phận: {dept_name}"),
                "left",
                true,
                false,
                21,
                100,
                40,
            ));

            for (eq_label, tests) in equips {
                body.push_str(&docx_paragraph(
                    &format!("Thiết bị: {eq_label}"),
                    "left",
                    true,
                    true,
                    20,
                    60,
                    40,
                ));

                let mut tbl_rows: Vec<(bool, Vec<DocxCell>)> = Vec::with_capacity(tests.len() + 1);
                tbl_rows.push((
                    true,
                    vec![
                        DocxCell::text("STT")
                            .bold()
                            .align("center")
                            .size(17)
                            .fill("0F4C81")
                            .color("FFFFFF"),
                        DocxCell::text("Xét nghiệm")
                            .bold()
                            .align("center")
                            .size(17)
                            .fill("0F4C81")
                            .color("FFFFFF"),
                        DocxCell::text("Phương pháp")
                            .bold()
                            .align("center")
                            .size(17)
                            .fill("0F4C81")
                            .color("FFFFFF"),
                        DocxCell::text("Số mức QC")
                            .bold()
                            .align("center")
                            .size(17)
                            .fill("0F4C81")
                            .color("FFFFFF"),
                        DocxCell::text("Tần suất chạy")
                            .bold()
                            .align("center")
                            .size(17)
                            .fill("0F4C81")
                            .color("FFFFFF"),
                        DocxCell::text("Loại mẫu nội kiểm")
                            .bold()
                            .align("center")
                            .size(17)
                            .fill("0F4C81")
                            .color("FFFFFF"),
                        DocxCell::text("Tiêu chuẩn đánh giá")
                            .bold()
                            .align("center")
                            .size(17)
                            .fill("0F4C81")
                            .color("FFFFFF"),
                        DocxCell::text("Rà soát")
                            .bold()
                            .align("center")
                            .size(17)
                            .fill("0F4C81")
                            .color("FFFFFF"),
                    ],
                ));

                for (t_idx, agg) in tests.values().enumerate() {
                    let levels_str = format!(
                        "{} mức ({})",
                        agg.levels.len(),
                        agg.levels
                            .iter()
                            .map(|l| format!("L{l}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    let freq_str = agg
                        .frequencies
                        .iter()
                        .copied()
                        .collect::<Vec<_>>()
                        .join("; ");
                    let sample_str = agg
                        .qc_samples
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("; ");

                    let mut std_parts = Vec::new();
                    if !agg.rules.is_empty() {
                        std_parts.push(format!(
                            "Westgard: {}",
                            agg.rules.iter().cloned().collect::<Vec<_>>().join(", ")
                        ));
                    } else {
                        std_parts.push("Westgard chuẩn".to_owned());
                    }
                    if let Some(tea) = agg.tea_percent
                        && tea.is_finite()
                    {
                        std_parts.push(format!("TEa: {}%", format_compact_num(tea)));
                    }
                    std_parts.push("Sigma >= 3.0".to_owned());

                    tbl_rows.push((
                        false,
                        vec![
                            DocxCell::text((t_idx + 1).to_string())
                                .align("center")
                                .size(17),
                            DocxCell::text(&agg.test_name).size(17),
                            DocxCell::text(&agg.method_name).size(17),
                            DocxCell::text(levels_str).align("center").size(17),
                            DocxCell::text(freq_str).size(17),
                            DocxCell::text(sample_str).size(17),
                            DocxCell::text(std_parts.join(" · ")).size(17),
                            DocxCell::text("Hằng tháng").align("center").size(17),
                        ],
                    ));
                }

                body.push_str(&docx_table(&col_widths, &tbl_rows, true));
            }
        }
    }

    body.push_str(&docx_paragraph(
        "3. Chu kỳ rà soát tháng và xử lý sự cố không phù hợp",
        "left",
        true,
        false,
        22,
        120,
        40,
    ));
    body.push_str(&docx_paragraph(
        "- Thực hiện rà soát dữ liệu nội kiểm định kỳ cuối mỗi tháng (đánh giá Mean, SD, CV%, Bias%, Six Sigma, CUSUM) và chốt sổ điện tử khóa băm SHA-256.\n- Mọi vi phạm quy tắc cảnh báo/từ chối (WARNING/REJECT) hoặc định tính không đạt (FAIL) phải được ghi nhận nguyên nhân, hành động khắc phục và liên kết phiếu SKPH (/capa) theo quy định.",
        "left",
        false,
        false,
        20,
        20,
        120,
    ));

    let sig_w = usable / 3;
    body.push_str(&docx_table(
        &[sig_w, sig_w, usable - sig_w * 2],
        &[(
            false,
            vec![
                DocxCell::text("NGƯỜI LẬP KẾ HOẠCH (QA)\n(Ký, ghi rõ họ tên)\n\n\n")
                    .bold()
                    .align("center")
                    .size(19),
                DocxCell::text("TRƯỞNG KHOA XÉT NGHIỆM\n(Ký, ghi rõ họ tên)\n\n\n")
                    .bold()
                    .align("center")
                    .size(19),
                DocxCell::text("PHÊ DUYỆT LÃNH ĐẠO\n(Ký, đóng dấu)\n\n\n")
                    .bold()
                    .align("center")
                    .size(19),
            ],
        )],
        false,
    ));

    let bytes = package_docx(
        page,
        &tenant.lab_name,
        &format!("Kế hoạch thực hiện nội kiểm năm {}", req.year),
        &format!(
            "{} · Hệ thống quản lý chất lượng VIETQORA",
            tenant.organization_name
        ),
        &body,
    )?;

    let filename = format!("ke-hoach-noi-kiem-nam-{}.docx", req.year);
    build_attachment_response(DOCX_CONTENT_TYPE, &filename, bytes)
}

// =============================================================================
// 9. Phôi 4A — Phiếu / Sổ Đánh giá IQC Định tính (Vạch C/T) (.docx)
// =============================================================================

struct QualRecordExport {
    id: Uuid,
    record_code: String,
    performed_date: NaiveDate,
    department: String,
    equipment_name: Option<String>,
    test_display: Option<String>,
    reagent_name: String,
    reagent_lot: String,
    reagent_expiry_date: NaiveDate,
    control_source: String,
    negative_control_code: Option<String>,
    positive_control_code: Option<String>,
    conclusion: String,
    approval_status: String,
    performer: String,
    reviewer: String,
    review_note: Option<String>,
    notes: Option<String>,
    capa_code: Option<String>,
}

struct QualReadingExport {
    control_type: String,
    control_code: String,
    control_line_c: String,
    test_line_t: String,
    observed_result: String,
    expected_result: String,
    is_pass: bool,
    notes: Option<String>,
}

pub(super) async fn qualitative_log_docx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<QualitativeLogQuery>,
) -> Result<Response<Body>, ApiError> {
    let range_bounds = if req.record_id.is_none() {
        let to = req.to.unwrap_or_else(vietnam_today);
        let from = req.from.unwrap_or_else(|| to - Duration::days(29));
        validate_clinical_date(from)?;
        validate_clinical_date(to)?;
        if from > to {
            return Err(ApiError::validation(
                "Ngày bắt đầu không được lớn hơn ngày kết thúc.",
            ));
        }
        if (to - from).num_days() >= MAX_EXPORT_RANGE_DAYS {
            return Err(ApiError::validation(
                "Khoảng thời gian xuất tối đa là 366 ngày.",
            ));
        }
        Some((from, to))
    } else {
        None
    };

    let mut tx = begin_read(&state, &ctx).await?;
    let tenant = load_tenant_meta(&mut tx).await?;

    let (records, range_label, filename) = if let Some(record_id) = req.record_id {
        let row = sqlx::query(
            "SELECT qr.id,
                    qr.record_code,
                    qr.performed_date,
                    qr.department,
                    e.name AS equipment_name,
                    CASE WHEN tc.id IS NOT NULL THEN tc.code || ' — ' || tc.name ELSE NULL END AS test_display,
                    qr.reagent_name,
                    qr.reagent_lot,
                    qr.reagent_expiry_date,
                    qr.control_source,
                    qr.negative_control_code,
                    qr.positive_control_code,
                    qr.conclusion,
                    qr.approval_status,
                    qr.review_note,
                    qr.notes,
                    ct.ticket_code AS capa_code,
                    u_perf.full_name AS perf_name,
                    u_perf.employee_code AS perf_code,
                    u_rev.full_name AS rev_name,
                    u_rev.employee_code AS rev_code
             FROM public.iqc_qualitative_records qr
             LEFT JOIN public.equipment e ON e.tenant_id = qr.tenant_id AND e.id = qr.equipment_id
             LEFT JOIN public.test_catalogs tc ON tc.tenant_id = qr.tenant_id AND tc.id = qr.test_id
             LEFT JOIN public.capa_tickets ct ON ct.tenant_id = qr.tenant_id AND ct.id = qr.capa_ticket_id
             LEFT JOIN public.users u_perf ON u_perf.tenant_id = qr.tenant_id AND u_perf.id = qr.performed_by
             LEFT JOIN public.users u_rev ON u_rev.tenant_id = qr.tenant_id AND u_rev.id = qr.reviewed_by
             WHERE qr.tenant_id = $1 AND qr.id = $2",
        )
        .bind(tx.tenant_id())
        .bind(record_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy phiếu đánh giá IQC định tính."))?;

        let rec = parse_qual_record_row(&row)?;
        let fname = format!("phieu-noi-kiem-dinh-tinh-{}.docx", rec.record_code);
        let label = format!("Phiếu {}", rec.record_code);
        (vec![rec], label, fname)
    } else {
        let (from, to) = range_bounds.expect("validated range");
        let db_rows = sqlx::query(
            "SELECT qr.id,
                    qr.record_code,
                    qr.performed_date,
                    qr.department,
                    e.name AS equipment_name,
                    CASE WHEN tc.id IS NOT NULL THEN tc.code || ' — ' || tc.name ELSE NULL END AS test_display,
                    qr.reagent_name,
                    qr.reagent_lot,
                    qr.reagent_expiry_date,
                    qr.control_source,
                    qr.negative_control_code,
                    qr.positive_control_code,
                    qr.conclusion,
                    qr.approval_status,
                    qr.review_note,
                    qr.notes,
                    ct.ticket_code AS capa_code,
                    u_perf.full_name AS perf_name,
                    u_perf.employee_code AS perf_code,
                    u_rev.full_name AS rev_name,
                    u_rev.employee_code AS rev_code
             FROM public.iqc_qualitative_records qr
             LEFT JOIN public.equipment e ON e.tenant_id = qr.tenant_id AND e.id = qr.equipment_id
             LEFT JOIN public.test_catalogs tc ON tc.tenant_id = qr.tenant_id AND tc.id = qr.test_id
             LEFT JOIN public.capa_tickets ct ON ct.tenant_id = qr.tenant_id AND ct.id = qr.capa_ticket_id
             LEFT JOIN public.users u_perf ON u_perf.tenant_id = qr.tenant_id AND u_perf.id = qr.performed_by
             LEFT JOIN public.users u_rev ON u_rev.tenant_id = qr.tenant_id AND u_rev.id = qr.reviewed_by
             WHERE qr.tenant_id = $1
               AND qr.performed_date >= $2
               AND qr.performed_date <= $3
             ORDER BY qr.performed_date ASC, qr.created_at ASC
             LIMIT $4",
        )
        .bind(tx.tenant_id())
        .bind(from)
        .bind(to)
        .bind(MAX_QUAL_EXPORT_RECORDS + 1)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        if db_rows.len() as i64 > MAX_QUAL_EXPORT_RECORDS {
            return Err(ApiError::validation(
                "Số phiếu IQC định tính vượt giới hạn 500 phiếu/lần; vui lòng thu hẹp khoảng ngày.",
            ));
        }

        let mut recs = Vec::with_capacity(db_rows.len());
        for row in db_rows {
            recs.push(parse_qual_record_row(&row)?);
        }
        let fname = format!(
            "so-noi-kiem-dinh-tinh-{}-den-{}.docx",
            from.format("%Y-%m-%d"),
            to.format("%Y-%m-%d")
        );
        let label = format!("Từ {} đến {}", format_vn_date(from), format_vn_date(to));
        (recs, label, fname)
    };

    let rec_ids: Vec<Uuid> = records.iter().map(|r| r.id).collect();
    let mut readings_by_rec: HashMap<Uuid, Vec<QualReadingExport>> = HashMap::new();
    if !rec_ids.is_empty() {
        let reading_rows = sqlx::query(
            "SELECT record_id,
                    control_type,
                    control_code,
                    control_line_c,
                    test_line_t,
                    observed_result,
                    expected_result,
                    is_pass,
                    notes
             FROM public.iqc_qualitative_readings
             WHERE tenant_id = $1
               AND record_id = ANY($2)
             ORDER BY record_id ASC, line_order ASC",
        )
        .bind(tx.tenant_id())
        .bind(&rec_ids)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        for row in reading_rows {
            let rid: Uuid = row.try_get("record_id").map_err(database_error)?;
            readings_by_rec
                .entry(rid)
                .or_default()
                .push(QualReadingExport {
                    control_type: row.try_get("control_type").map_err(database_error)?,
                    control_code: row
                        .try_get::<Option<String>, _>("control_code")
                        .map_err(database_error)?
                        .unwrap_or_default(),
                    control_line_c: row.try_get("control_line_c").map_err(database_error)?,
                    test_line_t: row.try_get("test_line_t").map_err(database_error)?,
                    observed_result: row.try_get("observed_result").map_err(database_error)?,
                    expected_result: row.try_get("expected_result").map_err(database_error)?,
                    is_pass: row.try_get("is_pass").map_err(database_error)?,
                    notes: row.try_get("notes").map_err(database_error)?,
                });
        }
    }

    tx.commit().await?;

    let page = PageSetup::A4_PORTRAIT;
    let usable = page.usable_width();
    let half = usable / 2;
    let mut body = String::new();

    if records.is_empty() {
        body.push_str(&docx_paragraph(
            "PHIẾU ĐÁNH GIÁ KẾT QUẢ NỘI KIỂM ĐỊNH TÍNH",
            "center",
            true,
            false,
            26,
            100,
            60,
        ));
        body.push_str(&docx_paragraph(
            &format!("Không có phiếu đánh giá nội kiểm định tính trong phạm vi: {range_label}."),
            "center",
            false,
            true,
            20,
            100,
            100,
        ));
    } else {
        for (idx, rec) in records.iter().enumerate() {
            if idx > 0 {
                body.push_str(docx_page_break());
            }

            body.push_str(&docx_table(
                &[half, usable - half],
                &[(
                    false,
                    vec![
                        DocxCell::text(format!(
                            "{}\n{}",
                            tenant.organization_name, tenant.lab_name
                        ))
                        .bold()
                        .size(19),
                        DocxCell::text(format!(
                            "Mã phiếu: {}\nNgày thực hiện: {}",
                            rec.record_code,
                            format_vn_date(rec.performed_date)
                        ))
                        .align("right")
                        .size(19),
                    ],
                )],
                false,
            ));

            body.push_str(&docx_paragraph(
                "PHIẾU ĐÁNH GIÁ KẾT QUẢ NỘI KIỂM ĐỊNH TÍNH",
                "center",
                true,
                false,
                26,
                120,
                80,
            ));

            let meta_rows = vec![
                (
                    false,
                    vec![
                        DocxCell::text(format!("Bộ phận: {}", rec.department)).size(20),
                        DocxCell::text(format!(
                            "Xét nghiệm: {}",
                            rec.test_display.as_deref().unwrap_or("—")
                        ))
                        .size(20),
                    ],
                ),
                (
                    false,
                    vec![
                        DocxCell::text(format!("Tên sinh phẩm: {}", rec.reagent_name)).size(20),
                        DocxCell::text(format!(
                            "Thiết bị: {}",
                            rec.equipment_name
                                .as_deref()
                                .unwrap_or("Test nhanh / Thủ công")
                        ))
                        .size(20),
                    ],
                ),
                (
                    false,
                    vec![
                        DocxCell::text(format!("Số lô (Lot): {}", rec.reagent_lot)).size(20),
                        DocxCell::text(format!(
                            "Hạn sử dụng (HSD): {}",
                            format_vn_date(rec.reagent_expiry_date)
                        ))
                        .size(20),
                    ],
                ),
                (
                    false,
                    vec![
                        DocxCell::text(format!(
                            "Mã mẫu chứng Âm: {}",
                            rec.negative_control_code.as_deref().unwrap_or("—")
                        ))
                        .size(20),
                        DocxCell::text(format!(
                            "Mã mẫu chứng Dương: {}",
                            rec.positive_control_code.as_deref().unwrap_or("—")
                        ))
                        .size(20),
                    ],
                ),
            ];
            body.push_str(&docx_table(&[half, usable - half], &meta_rows, false));

            body.push_str(&docx_paragraph(
                &format!("Nguồn mẫu đối chứng (Zero-PII): {}", rec.control_source),
                "left",
                false,
                false,
                20,
                40,
                80,
            ));

            // Bảng kết quả Vạch C / Vạch T
            let r_cols = [1450, 1450, 950, 950, 1550, 1450, usable - 7800];
            let mut tbl_rows: Vec<(bool, Vec<DocxCell>)> = vec![(
                true,
                vec![
                    DocxCell::text("Mẫu chứng")
                        .bold()
                        .align("center")
                        .size(18)
                        .fill("0F4C81")
                        .color("FFFFFF"),
                    DocxCell::text("Mã chứng")
                        .bold()
                        .align("center")
                        .size(18)
                        .fill("0F4C81")
                        .color("FFFFFF"),
                    DocxCell::text("Vạch C")
                        .bold()
                        .align("center")
                        .size(18)
                        .fill("0F4C81")
                        .color("FFFFFF"),
                    DocxCell::text("Vạch T")
                        .bold()
                        .align("center")
                        .size(18)
                        .fill("0F4C81")
                        .color("FFFFFF"),
                    DocxCell::text("Kết quả đọc")
                        .bold()
                        .align("center")
                        .size(18)
                        .fill("0F4C81")
                        .color("FFFFFF"),
                    DocxCell::text("Kỳ vọng")
                        .bold()
                        .align("center")
                        .size(18)
                        .fill("0F4C81")
                        .color("FFFFFF"),
                    DocxCell::text("Đánh giá")
                        .bold()
                        .align("center")
                        .size(18)
                        .fill("0F4C81")
                        .color("FFFFFF"),
                ],
            )];

            if let Some(readings) = readings_by_rec.get(&rec.id) {
                for r in readings {
                    let eval_cell = if r.is_pass {
                        DocxCell::text("Đạt")
                            .bold()
                            .align("center")
                            .size(18)
                            .fill("DCFCE7")
                            .color("166534")
                    } else {
                        DocxCell::text("Không đạt")
                            .bold()
                            .align("center")
                            .size(18)
                            .fill("FEE2E2")
                            .color("991B1B")
                    };
                    let mut obs = r.observed_result.clone();
                    if let Some(note) = r.notes.as_deref().and_then(non_empty_trimmed) {
                        obs.push_str(&format!("\n({note})"));
                    }
                    tbl_rows.push((
                        false,
                        vec![
                            DocxCell::text(translate_control_type(&r.control_type)).size(18),
                            DocxCell::text(&r.control_code).align("center").size(18),
                            DocxCell::text(&r.control_line_c).align("center").size(18),
                            DocxCell::text(&r.test_line_t).align("center").size(18),
                            DocxCell::text(obs).align("center").size(18),
                            DocxCell::text(&r.expected_result).align("center").size(18),
                            eval_cell,
                        ],
                    ));
                }
            }
            body.push_str(&docx_table(&r_cols, &tbl_rows, true));

            let mut concl_line = format!(
                "Kết luận: {} · Trạng thái: {}",
                translate_conclusion(&rec.conclusion),
                translate_approval(&rec.approval_status)
            );
            if let Some(capa) = rec.capa_code.as_deref() {
                concl_line.push_str(&format!(" · Mã phiếu SKPH: {capa}"));
            }
            body.push_str(&docx_paragraph(
                &concl_line,
                "left",
                true,
                false,
                20,
                100,
                40,
            ));

            if let Some(n) = rec.notes.as_deref().and_then(non_empty_trimmed) {
                body.push_str(&docx_paragraph(
                    &format!("Ghi chú thực hiện: {n}"),
                    "left",
                    false,
                    false,
                    19,
                    20,
                    30,
                ));
            }
            if let Some(rn) = rec.review_note.as_deref().and_then(non_empty_trimmed) {
                body.push_str(&docx_paragraph(
                    &format!("Nhận xét người xem xét: {rn}"),
                    "left",
                    false,
                    false,
                    19,
                    20,
                    40,
                ));
            }

            let rev_sig = if rec.reviewer.is_empty() {
                "NGƯỜI XEM XÉT\n(Ký, ghi rõ họ tên)\n\n\n".to_owned()
            } else {
                format!("NGƯỜI XEM XÉT\n(Ký, ghi rõ họ tên)\n\n\n{}", rec.reviewer)
            };
            let perf_sig = if rec.performer.is_empty() {
                "NGƯỜI THỰC HIỆN\n(Ký, ghi rõ họ tên)\n\n\n".to_owned()
            } else {
                format!(
                    "NGƯỜI THỰC HIỆN\n(Ký, ghi rõ họ tên)\n\n\n{}",
                    rec.performer
                )
            };
            body.push_str(&docx_table(
                &[half, usable - half],
                &[(
                    false,
                    vec![
                        DocxCell::text(rev_sig).bold().align("center").size(19),
                        DocxCell::text(perf_sig).bold().align("center").size(19),
                    ],
                )],
                false,
            ));
        }
    }

    let bytes = package_docx(
        page,
        &tenant.lab_name,
        &format!("Phiếu đánh giá kết quả nội kiểm định tính · {range_label}"),
        &format!(
            "{} · Hệ thống quản lý chất lượng VIETQORA",
            tenant.organization_name
        ),
        &body,
    )?;
    build_attachment_response(DOCX_CONTENT_TYPE, &filename, bytes)
}

fn parse_qual_record_row(row: &sqlx::postgres::PgRow) -> Result<QualRecordExport, ApiError> {
    let perf_name: Option<String> = row.try_get("perf_name").map_err(database_error)?;
    let perf_code: Option<String> = row.try_get("perf_code").map_err(database_error)?;
    let rev_name: Option<String> = row.try_get("rev_name").map_err(database_error)?;
    let rev_code: Option<String> = row.try_get("rev_code").map_err(database_error)?;

    Ok(QualRecordExport {
        id: row.try_get("id").map_err(database_error)?,
        record_code: row.try_get("record_code").map_err(database_error)?,
        performed_date: row.try_get("performed_date").map_err(database_error)?,
        department: row.try_get("department").map_err(database_error)?,
        equipment_name: row.try_get("equipment_name").map_err(database_error)?,
        test_display: row.try_get("test_display").map_err(database_error)?,
        reagent_name: row.try_get("reagent_name").map_err(database_error)?,
        reagent_lot: row.try_get("reagent_lot").map_err(database_error)?,
        reagent_expiry_date: row.try_get("reagent_expiry_date").map_err(database_error)?,
        control_source: row.try_get("control_source").map_err(database_error)?,
        negative_control_code: row
            .try_get("negative_control_code")
            .map_err(database_error)?,
        positive_control_code: row
            .try_get("positive_control_code")
            .map_err(database_error)?,
        conclusion: row.try_get("conclusion").map_err(database_error)?,
        approval_status: row.try_get("approval_status").map_err(database_error)?,
        performer: display_actor(perf_name.as_deref(), perf_code.as_deref()),
        reviewer: display_actor(rev_name.as_deref(), rev_code.as_deref()),
        review_note: row.try_get("review_note").map_err(database_error)?,
        notes: row.try_get("notes").map_err(database_error)?,
        capa_code: row.try_get("capa_code").map_err(database_error)?,
    })
}

// =============================================================================
// 10. Phôi 4B — Phiếu Tách chiết mẫu nội kiểm (.docx)
// =============================================================================

pub(super) async fn aliquot_batch_docx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id_docx): Path<String>,
) -> Result<Response<Body>, ApiError> {
    let mut tx = begin_read(&state, &ctx).await?;
    let Some(raw_id) = id_docx.strip_suffix(".docx") else {
        return Err(ApiError::not_found(
            "Đường dẫn phiếu tách chiết phải kết thúc bằng .docx.",
        ));
    };
    let batch_id = Uuid::parse_str(raw_id)
        .map_err(|_| ApiError::validation("Mã đợt tách chiết không phải UUID hợp lệ."))?;
    let tenant = load_tenant_meta(&mut tx).await?;

    let batch = sqlx::query(
        "SELECT b.batch_code,
                b.source_type,
                b.eqa_provider,
                b.eqa_round_code,
                b.eqa_result_date,
                b.retest_reagent_name,
                b.retest_reagent_lot,
                b.retest_reagent_expiry,
                b.aliquot_date,
                b.expiry_date,
                b.department,
                b.centrifuge_rpm,
                b.centrifuge_minutes::double precision AS centrifuge_minutes,
                b.aliquot_volume_ul::double precision AS aliquot_volume_ul,
                b.storage_temp_c::double precision AS storage_temp_c,
                b.process_notes,
                e.name AS equipment_name,
                CASE WHEN tc.id IS NOT NULL THEN tc.code || ' — ' || tc.name ELSE NULL END AS test_display,
                u.full_name AS perf_name,
                u.employee_code AS perf_code
         FROM public.iqc_aliquot_batches b
         LEFT JOIN public.equipment e ON e.tenant_id = b.tenant_id AND e.id = b.equipment_id
         LEFT JOIN public.test_catalogs tc ON tc.tenant_id = b.tenant_id AND tc.id = b.test_id
         LEFT JOIN public.users u ON u.tenant_id = b.tenant_id AND u.id = b.performed_by
         WHERE b.tenant_id = $1 AND b.id = $2",
    )
    .bind(tx.tenant_id())
    .bind(batch_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy phiếu tách chiết mẫu nội kiểm."))?;

    let comp_rows = sqlx::query(
        "SELECT eqa_sample_code,
                sample_role,
                provider_result,
                retest_result,
                is_concordant,
                notes
         FROM public.iqc_aliquot_comparisons
         WHERE tenant_id = $1 AND batch_id = $2
         ORDER BY created_at ASC, eqa_sample_code ASC",
    )
    .bind(tx.tenant_id())
    .bind(batch_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let tube_rows = sqlx::query(
        "SELECT eqa_sample_code,
                control_type,
                tube_code,
                storage_location
         FROM public.iqc_aliquot_tubes
         WHERE tenant_id = $1 AND batch_id = $2
         ORDER BY control_type DESC, eqa_sample_code ASC, seq_no ASC",
    )
    .bind(tx.tenant_id())
    .bind(batch_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    tx.commit().await?;

    let batch_code: String = batch.try_get("batch_code").map_err(database_error)?;
    let source_type: String = batch.try_get("source_type").map_err(database_error)?;
    let eqa_provider = optional_trimmed(batch.try_get("eqa_provider").map_err(database_error)?)
        .unwrap_or_else(|| "—".to_owned());
    let eqa_round_code = optional_trimmed(batch.try_get("eqa_round_code").map_err(database_error)?)
        .unwrap_or_else(|| "—".to_owned());
    let eqa_result_date: Option<NaiveDate> =
        batch.try_get("eqa_result_date").map_err(database_error)?;
    let retest_reagent_name = optional_trimmed(
        batch
            .try_get("retest_reagent_name")
            .map_err(database_error)?,
    )
    .unwrap_or_else(|| "—".to_owned());
    let retest_reagent_lot: Option<String> = batch
        .try_get("retest_reagent_lot")
        .map_err(database_error)?;
    let retest_reagent_expiry: Option<NaiveDate> = batch
        .try_get("retest_reagent_expiry")
        .map_err(database_error)?;
    let aliquot_date: NaiveDate = batch.try_get("aliquot_date").map_err(database_error)?;
    let expiry_date: Option<NaiveDate> = batch.try_get("expiry_date").map_err(database_error)?;
    let department: String = batch.try_get("department").map_err(database_error)?;
    let centrifuge_rpm: Option<i32> = batch.try_get("centrifuge_rpm").map_err(database_error)?;
    let centrifuge_minutes: Option<f64> = batch
        .try_get("centrifuge_minutes")
        .map_err(database_error)?;
    let aliquot_volume_ul: Option<f64> =
        batch.try_get("aliquot_volume_ul").map_err(database_error)?;
    let storage_temp_c: Option<f64> = batch.try_get("storage_temp_c").map_err(database_error)?;
    let process_notes: Option<String> = batch.try_get("process_notes").map_err(database_error)?;
    let equipment_name: Option<String> = batch.try_get("equipment_name").map_err(database_error)?;
    let test_display: Option<String> = batch.try_get("test_display").map_err(database_error)?;
    let perf_name: Option<String> = batch.try_get("perf_name").map_err(database_error)?;
    let perf_code: Option<String> = batch.try_get("perf_code").map_err(database_error)?;
    let performer = display_actor(perf_name.as_deref(), perf_code.as_deref());

    let page = PageSetup::A4_PORTRAIT;
    let usable = page.usable_width();
    let half = usable / 2;
    let mut body = String::new();

    body.push_str(&docx_table(
        &[half, usable - half],
        &[(
            false,
            vec![
                DocxCell::text(format!("{}\n{}", tenant.organization_name, tenant.lab_name))
                    .bold()
                    .size(19),
                DocxCell::text(format!(
                    "Mã lô tách chiết: {batch_code}\nNgày tách chiết: {}",
                    format_vn_date(aliquot_date)
                ))
                .align("right")
                .size(19),
            ],
        )],
        false,
    ));

    body.push_str(&docx_paragraph(
        "PHIẾU TÁCH CHIẾT MẪU NỘI KIỂM",
        "center",
        true,
        false,
        26,
        120,
        80,
    ));

    // Phần 1: Thông tin mẫu nguồn
    body.push_str(&docx_paragraph(
        "1. Thông tin mẫu ngoại kiểm / nguồn mẫu",
        "left",
        true,
        false,
        21,
        80,
        40,
    ));
    let info_rows = vec![
        (
            false,
            vec![
                DocxCell::text(format!(
                    "Nguồn mẫu: {}",
                    translate_source_type(&source_type)
                ))
                .size(19),
                DocxCell::text(format!("Bộ phận: {department}")).size(19),
            ],
        ),
        (
            false,
            vec![
                DocxCell::text(format!("Đơn vị ngoại kiểm: {eqa_provider}")).size(19),
                DocxCell::text(format!("Mã đợt ngoại kiểm: {eqa_round_code}")).size(19),
            ],
        ),
        (
            false,
            vec![
                DocxCell::text(format!(
                    "Ngày trả kết quả: {}",
                    eqa_result_date
                        .map(format_vn_date)
                        .unwrap_or_else(|| "—".to_owned())
                ))
                .size(19),
                DocxCell::text(format!(
                    "Hạn dùng sau tách chiết: {}",
                    expiry_date
                        .map(format_vn_date)
                        .unwrap_or_else(|| "—".to_owned())
                ))
                .size(19),
            ],
        ),
        (
            false,
            vec![
                DocxCell::text(format!("Sinh phẩm thử lại: {retest_reagent_name}")).size(19),
                DocxCell::text(format!(
                    "Lô / HSD sinh phẩm: {} / {}",
                    retest_reagent_lot.as_deref().unwrap_or("—"),
                    retest_reagent_expiry
                        .map(format_vn_date)
                        .unwrap_or_else(|| "—".to_owned())
                ))
                .size(19),
            ],
        ),
        (
            false,
            vec![
                DocxCell::text(format!(
                    "Xét nghiệm: {}",
                    test_display.as_deref().unwrap_or("—")
                ))
                .size(19),
                DocxCell::text(format!(
                    "Thiết bị: {}",
                    equipment_name.as_deref().unwrap_or("—")
                ))
                .size(19),
            ],
        ),
    ];
    body.push_str(&docx_table(&[half, usable - half], &info_rows, false));

    // Phần 2: Bảng đối chiếu kết quả gốc vs thử lại
    body.push_str(&docx_paragraph(
        "2. Đối chiếu kết quả đơn vị ngoại kiểm và kết quả thử lại",
        "left",
        true,
        false,
        21,
        100,
        40,
    ));
    let comp_cols = [560, 1450, 1200, 1950, 1950, 1100, usable - 8210];
    let mut comp_tbl: Vec<(bool, Vec<DocxCell>)> = vec![(
        true,
        vec![
            DocxCell::text("STT")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Mã mẫu")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Loại chứng")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Kết quả gốc")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Kết quả thử lại")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Tương đồng")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Ghi chú")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
        ],
    )];
    if comp_rows.is_empty() {
        comp_tbl.push((
            false,
            vec![
                DocxCell::text("Chưa ghi nhận mẫu đối chiếu trong đợt tách chiết này.")
                    .italic()
                    .align("center")
                    .size(18)
                    .span(7),
            ],
        ));
    } else {
        for (idx, row) in comp_rows.iter().enumerate() {
            let sample_code: String = row.try_get("eqa_sample_code").map_err(database_error)?;
            let role: String = row.try_get("sample_role").map_err(database_error)?;
            let prov: String = row.try_get("provider_result").map_err(database_error)?;
            let retest: String = row.try_get("retest_result").map_err(database_error)?;
            let conc: bool = row.try_get("is_concordant").map_err(database_error)?;
            let note: Option<String> = row.try_get("notes").map_err(database_error)?;
            let conc_cell = if conc {
                DocxCell::text("Tương đồng")
                    .bold()
                    .align("center")
                    .size(17)
                    .fill("DCFCE7")
                    .color("166534")
            } else {
                DocxCell::text("Không khớp")
                    .bold()
                    .align("center")
                    .size(17)
                    .fill("FEE2E2")
                    .color("991B1B")
            };
            comp_tbl.push((
                false,
                vec![
                    DocxCell::text((idx + 1).to_string())
                        .align("center")
                        .size(17),
                    DocxCell::text(sample_code).align("center").size(17),
                    DocxCell::text(translate_sample_role(&role))
                        .align("center")
                        .size(17),
                    DocxCell::text(prov).align("center").size(17),
                    DocxCell::text(retest).align("center").size(17),
                    conc_cell,
                    DocxCell::text(note.unwrap_or_default()).size(17),
                ],
            ));
        }
    }
    body.push_str(&docx_table(&comp_cols, &comp_tbl, true));

    // Phần 3: Thông số quy trình tách chiết
    body.push_str(&docx_paragraph(
        "3. Thông số quy trình tách chiết và bảo quản",
        "left",
        true,
        false,
        21,
        100,
        40,
    ));
    let mut step_lines = Vec::new();
    match (centrifuge_rpm, centrifuge_minutes.filter(|v| v.is_finite())) {
        (Some(rpm), Some(min)) => {
            step_lines.push(format!(
                "- Ly tâm mẫu ở tốc độ {rpm} vòng/phút trong {} phút.",
                format_compact_num(min)
            ));
        }
        (Some(rpm), None) => step_lines.push(format!("- Ly tâm mẫu ở tốc độ {rpm} vòng/phút.")),
        (None, Some(min)) => {
            step_lines.push(format!(
                "- Thời gian ly tâm: {} phút.",
                format_compact_num(min)
            ));
        }
        (None, None) => {}
    }
    if let Some(vol) = aliquot_volume_ul.filter(|v| v.is_finite()) {
        step_lines.push(format!(
            "- Thể tích tách chiết mỗi ống eppendorf: {} µL.",
            format_compact_num(vol)
        ));
    }
    if let Some(temp) = storage_temp_c.filter(|v| v.is_finite()) {
        step_lines.push(format!(
            "- Nhiệt độ bảo quản mẫu sau tách chiết: {} °C.",
            format_compact_num(temp)
        ));
    }
    step_lines.push(
        "- Quy ước dán nhãn mã lưu mẫu: [Mã mẫu]/[D1..Dn] đối với Chứng dương và [Mã mẫu]/[A1..An] đối với Chứng âm."
            .to_owned(),
    );
    if let Some(pn) = process_notes.as_deref().and_then(non_empty_trimmed) {
        step_lines.push(format!("- Ghi chú quy trình: {pn}"));
    }
    body.push_str(&docx_paragraph(
        &step_lines.join("\n"),
        "left",
        false,
        false,
        19,
        20,
        60,
    ));

    // Phần 4: Danh sách mã ống lưu mẫu (D1..Dn & A1..An)
    body.push_str(&docx_paragraph(
        "4. Danh sách mã ống mẫu nội kiểm đã tách chiết (D1..Dn & A1..An)",
        "left",
        true,
        false,
        21,
        80,
        40,
    ));

    // Gom nhóm ống theo (control_type, eqa_sample_code)
    type TubeGroupKey = (u8, String, String);
    type TubeGroupValue = (Vec<String>, BTreeSet<String>);
    let mut tube_groups: BTreeMap<TubeGroupKey, TubeGroupValue> = BTreeMap::new();
    for row in tube_rows {
        let sample_code: String = row.try_get("eqa_sample_code").map_err(database_error)?;
        let ct: String = row.try_get("control_type").map_err(database_error)?;
        let code: String = row.try_get("tube_code").map_err(database_error)?;
        let loc: Option<String> = row.try_get("storage_location").map_err(database_error)?;
        let order_key: u8 = if ct == "POSITIVE" { 0 } else { 1 };
        let entry = tube_groups
            .entry((order_key, ct, sample_code))
            .or_insert_with(|| (Vec::new(), BTreeSet::new()));
        entry.0.push(code);
        if let Some(l) = loc.as_deref().and_then(non_empty_trimmed) {
            entry.1.insert(l.to_owned());
        }
    }

    let tube_cols = [1400, 1500, 4400, 750, usable - 8050];
    let mut tube_tbl: Vec<(bool, Vec<DocxCell>)> = vec![(
        true,
        vec![
            DocxCell::text("Loại chứng")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Mã mẫu gốc")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Danh sách mã ống nội kiểm")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("SL")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
            DocxCell::text("Vị trí lưu")
                .bold()
                .align("center")
                .size(17)
                .fill("0F4C81")
                .color("FFFFFF"),
        ],
    )];

    if tube_groups.is_empty() {
        tube_tbl.push((
            false,
            vec![
                DocxCell::text("Chưa sinh mã ống tách chiết (D1..Dn / A1..An) cho đợt này.")
                    .italic()
                    .align("center")
                    .size(18)
                    .span(5),
            ],
        ));
    } else {
        for ((_, ct, sample_code), (codes, locs)) in tube_groups {
            let loc_str = if locs.is_empty() {
                "—".to_owned()
            } else {
                locs.into_iter().collect::<Vec<_>>().join(", ")
            };
            tube_tbl.push((
                false,
                vec![
                    DocxCell::text(translate_control_type(&ct))
                        .align("center")
                        .size(17),
                    DocxCell::text(sample_code).align("center").size(17),
                    DocxCell::text(codes.join("   ")).size(17),
                    DocxCell::text(codes.len().to_string())
                        .align("center")
                        .size(17),
                    DocxCell::text(loc_str).size(17),
                ],
            ));
        }
    }
    body.push_str(&docx_table(&tube_cols, &tube_tbl, true));

    // Khung chữ ký
    let perf_sig = if performer.is_empty() {
        "NGƯỜI THỰC HIỆN\n(Ký, ghi rõ họ tên)\n\n\n".to_owned()
    } else {
        format!("NGƯỜI THỰC HIỆN\n(Ký, ghi rõ họ tên)\n\n\n{performer}")
    };
    body.push_str(&docx_paragraph("", "left", false, false, 16, 80, 20));
    body.push_str(&docx_table(
        &[half, usable - half],
        &[(
            false,
            vec![
                DocxCell::text("NGƯỜI KIỂM TRA\n(Ký, ghi rõ họ tên)\n\n\n")
                    .bold()
                    .align("center")
                    .size(19),
                DocxCell::text(perf_sig).bold().align("center").size(19),
            ],
        )],
        false,
    ));

    let bytes = package_docx(
        page,
        &tenant.lab_name,
        &format!("Phiếu tách chiết mẫu nội kiểm · {batch_code}"),
        &format!(
            "{} · Hệ thống quản lý chất lượng VIETQORA",
            tenant.organization_name
        ),
        &body,
    )?;
    let filename = format!("phieu-tach-chiet-{batch_code}.docx");
    build_attachment_response(DOCX_CONTENT_TYPE, &filename, bytes)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn sanitize_xml_strips_illegal_control_chars_and_keeps_vietnamese() {
        let raw = "Nội kiểm\u{0000}\u{0007}\u{000B} <Đạt> & \"Tốt\"\nDòng 2";
        let clean = sanitize_xml_text(raw);
        assert_eq!(clean, "Nội kiểm <Đạt> & \"Tốt\"\nDòng 2");
        let escaped = xml_escape(raw);
        assert_eq!(
            escaped,
            "Nội kiểm &lt;Đạt&gt; &amp; &quot;Tốt&quot;\nDòng 2"
        );
    }

    #[test]
    fn sanitize_excel_cell_blocks_formula_injection_prefixes() {
        assert_eq!(
            sanitize_excel_cell("=CMD|' /C calc'!A0"),
            "'=CMD|' /C calc'!A0"
        );
        assert_eq!(sanitize_excel_cell("+1+1"), "'+1+1");
        assert_eq!(sanitize_excel_cell("-2+3"), "'-2+3");
        assert_eq!(sanitize_excel_cell("@SUM(A1:A2)"), "'@SUM(A1:A2)");
        assert_eq!(sanitize_excel_cell("\t=1+1"), "'\t=1+1");
        assert_eq!(sanitize_excel_cell("\r=1+1"), "'\r=1+1");
        assert_eq!(
            sanitize_excel_cell("\n=CMD|' /C calc'!A0"),
            "'\n=CMD|' /C calc'!A0"
        );
        assert_eq!(
            sanitize_excel_cell("\u{00A0}=HYPERLINK()"),
            "'\u{00A0}=HYPERLINK()"
        );
        assert_eq!(sanitize_excel_cell("  =HYPERLINK()"), "'  =HYPERLINK()");
        assert_eq!(sanitize_excel_cell("Glucose (mg/dL)"), "Glucose (mg/dL)");
    }
}
