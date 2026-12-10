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
// 3B. Nhúng trực tiếp 10 phôi gốc (`docs/templates/iqc_raw/`) & Giải nén ZIP/DEFLATE thuần Rust
// =============================================================================

const TPL_P1_SINH_HOA: &[u8] =
    include_bytes!("../../../../../docs/templates/iqc_raw/PHIEU THEO DOI QC SINH HOA.docx");
const TPL_P1_HUYET_HOC: &[u8] =
    include_bytes!("../../../../../docs/templates/iqc_raw/PHIEU THEO DOI QC huyet hoc.docx");
const TPL_P1_ION: &[u8] =
    include_bytes!("../../../../../docs/templates/iqc_raw/PHIEU THEO DOI QC Ion.docx");
const TPL_P1_MIEN_DICH: &[u8] =
    include_bytes!("../../../../../docs/templates/iqc_raw/PHIEU THEO DOI QC MIỄN DỊCH.docx");
const TPL_P1_CON: &[u8] =
    include_bytes!("../../../../../docs/templates/iqc_raw/PHIEU THEO DOI QC CỒN.docx");
const TPL_P1_HBA1C: &[u8] =
    include_bytes!("../../../../../docs/templates/iqc_raw/PHIEU THEO DOI QC HbA1c.docx");
const TPL_P2_NONCONFORMING: &[u8] =
    include_bytes!("../../../../../docs/templates/iqc_raw/BANG GHI NHAN NỘI KIỂM KHÔNG ĐẠT.xlsx");
const TPL_P3_ANNUAL_PLAN: &[u8] = include_bytes!(
    "../../../../../docs/templates/iqc_raw/kê hoạch triển khai thực hiện nội kiểm.docx"
);
const TPL_P4A_QUALITATIVE: &[u8] = include_bytes!(
    "../../../../../docs/templates/iqc_raw/PHIEU DANH GIA KQ NOI KIEM ĐỊNH TÍNH.docx"
);
const TPL_P4B_ALIQUOT: &[u8] =
    include_bytes!("../../../../../docs/templates/iqc_raw/phiêu tách chiêt.docx");

const MAX_INFLATE_BYTES: usize = 32 * 1024 * 1024;

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_cnt: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_cnt: 0,
        }
    }

    fn ensure_bits(&mut self, n: u8) -> Result<(), ApiError> {
        while self.bit_cnt < n {
            let b = *self
                .data
                .get(self.byte_pos)
                .ok_or_else(ApiError::internal)?;
            self.byte_pos += 1;
            self.bit_buf |= u64::from(b) << self.bit_cnt;
            self.bit_cnt += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u8) -> Result<u32, ApiError> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure_bits(n)?;
        let mask = (1u64 << n) - 1;
        let val = (self.bit_buf & mask) as u32;
        self.bit_buf >>= n;
        self.bit_cnt -= n;
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        let drop = self.bit_cnt % 8;
        self.bit_buf >>= drop;
        self.bit_cnt -= drop;
    }

    fn read_aligned_u16(&mut self) -> Result<u16, ApiError> {
        let lo = self.read_bits(8)? as u16;
        let hi = self.read_bits(8)? as u16;
        Ok(lo | (hi << 8))
    }

    fn read_aligned_bytes(&mut self, len: usize, out: &mut Vec<u8>) -> Result<(), ApiError> {
        let mut remaining = len;
        while remaining > 0 && self.bit_cnt >= 8 {
            out.push((self.bit_buf & 0xFF) as u8);
            self.bit_buf >>= 8;
            self.bit_cnt -= 8;
            remaining -= 1;
        }
        let end = self
            .byte_pos
            .checked_add(remaining)
            .ok_or_else(ApiError::internal)?;
        let slice = self
            .data
            .get(self.byte_pos..end)
            .ok_or_else(ApiError::internal)?;
        out.extend_from_slice(slice);
        self.byte_pos = end;
        Ok(())
    }
}

struct HuffmanTable {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> Result<Self, ApiError> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            let l = usize::from(len);
            if l > 15 {
                return Err(ApiError::internal());
            }
            if l > 0 {
                counts[l] = counts[l].checked_add(1).ok_or_else(ApiError::internal)?;
            }
        }
        let mut offsets = [0usize; 16];
        let mut total = 0usize;
        for bits in 1..=15 {
            offsets[bits] = total;
            total += usize::from(counts[bits]);
        }
        let mut symbols = vec![0u16; total];
        for (sym, &len) in lengths.iter().enumerate() {
            let l = usize::from(len);
            if l > 0 {
                symbols[offsets[l]] = sym as u16;
                offsets[l] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, ApiError> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: usize = 0;
        for bits in 1..=15 {
            code |= reader.read_bits(1)? as i32;
            let count = i32::from(self.counts[bits]);
            if code - count < first {
                let pos = index + (code - first) as usize;
                return self
                    .symbols
                    .get(pos)
                    .copied()
                    .ok_or_else(ApiError::internal);
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(ApiError::internal())
    }
}

/// Giải nén luồng RFC 1951 raw DEFLATE thuần Rust (0 `unsafe`, 0 crate ngoài).
fn inflate_raw(src: &[u8]) -> Result<Vec<u8>, ApiError> {
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let mut reader = BitReader::new(src);
    let mut out = Vec::with_capacity(src.len().saturating_mul(3).min(MAX_INFLATE_BYTES));

    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;
        match btype {
            0 => {
                reader.align_to_byte();
                let len = reader.read_aligned_u16()?;
                let nlen = reader.read_aligned_u16()?;
                if len != !nlen {
                    return Err(ApiError::internal());
                }
                if out.len().saturating_add(usize::from(len)) > MAX_INFLATE_BYTES {
                    return Err(ApiError::internal());
                }
                reader.read_aligned_bytes(usize::from(len), &mut out)?;
            }
            1 | 2 => {
                let (litlen_table, dist_table) = if btype == 1 {
                    let mut ll = [0u8; 288];
                    ll[..144].fill(8);
                    ll[144..256].fill(9);
                    ll[256..280].fill(7);
                    ll[280..288].fill(8);
                    let dl = [5u8; 32];
                    (
                        HuffmanTable::from_lengths(&ll)?,
                        HuffmanTable::from_lengths(&dl)?,
                    )
                } else {
                    let hlit = reader.read_bits(5)? as usize + 257;
                    let hdist = reader.read_bits(5)? as usize + 1;
                    let hclen = reader.read_bits(4)? as usize + 4;
                    let mut cl_lens = [0u8; 19];
                    for &idx in CL_ORDER.iter().take(hclen) {
                        cl_lens[idx] = reader.read_bits(3)? as u8;
                    }
                    let cl_table = HuffmanTable::from_lengths(&cl_lens)?;
                    let total_codes = hlit + hdist;
                    let mut lens = Vec::with_capacity(total_codes);
                    while lens.len() < total_codes {
                        let sym = cl_table.decode(&mut reader)?;
                        match sym {
                            0..=15 => lens.push(sym as u8),
                            16 => {
                                let prev = *lens.last().ok_or_else(ApiError::internal)?;
                                let rep = reader.read_bits(2)? as usize + 3;
                                for _ in 0..rep {
                                    lens.push(prev);
                                }
                            }
                            17 => {
                                let rep = reader.read_bits(3)? as usize + 3;
                                lens.resize(lens.len() + rep, 0);
                            }
                            18 => {
                                let rep = reader.read_bits(7)? as usize + 11;
                                lens.resize(lens.len() + rep, 0);
                            }
                            _ => return Err(ApiError::internal()),
                        }
                    }
                    if lens.len() != total_codes {
                        return Err(ApiError::internal());
                    }
                    (
                        HuffmanTable::from_lengths(&lens[..hlit])?,
                        HuffmanTable::from_lengths(&lens[hlit..])?,
                    )
                };

                loop {
                    let sym = litlen_table.decode(&mut reader)?;
                    if sym < 256 {
                        if out.len() >= MAX_INFLATE_BYTES {
                            return Err(ApiError::internal());
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let len_idx = usize::from(sym - 257);
                        let base_len = *LEN_BASE.get(len_idx).ok_or_else(ApiError::internal)?;
                        let extra_bits = *LEN_EXTRA.get(len_idx).ok_or_else(ApiError::internal)?;
                        let length = usize::from(base_len) + reader.read_bits(extra_bits)? as usize;

                        let dist_sym = usize::from(dist_table.decode(&mut reader)?);
                        let base_dist = *DIST_BASE.get(dist_sym).ok_or_else(ApiError::internal)?;
                        let dist_extra =
                            *DIST_EXTRA.get(dist_sym).ok_or_else(ApiError::internal)?;
                        let dist = usize::from(base_dist) + reader.read_bits(dist_extra)? as usize;

                        if dist == 0
                            || dist > out.len()
                            || out.len().saturating_add(length) > MAX_INFLATE_BYTES
                        {
                            return Err(ApiError::internal());
                        }
                        for _ in 0..length {
                            let b = out[out.len() - dist];
                            out.push(b);
                        }
                    }
                }
            }
            _ => return Err(ApiError::internal()),
        }
        if bfinal != 0 {
            break;
        }
    }
    Ok(out)
}

/// Kho lưu trữ toàn bộ entry giải nén từ tệp `.docx`/`.xlsx` mẫu gốc.
struct ZipTemplate {
    entries: Vec<(String, Vec<u8>)>,
}

impl ZipTemplate {
    fn from_bytes(bytes: &[u8]) -> Result<Self, ApiError> {
        if bytes.len() < 22 {
            return Err(ApiError::internal());
        }
        let min_eocd = bytes.len().saturating_sub(65_557);
        let mut eocd_pos = None;
        for pos in (min_eocd..=bytes.len() - 22).rev() {
            if &bytes[pos..pos + 4] == b"PK\x05\x06" {
                let comment_len = u16::from_le_bytes([bytes[pos + 20], bytes[pos + 21]]) as usize;
                if pos.checked_add(22).and_then(|v| v.checked_add(comment_len)) == Some(bytes.len())
                {
                    eocd_pos = Some(pos);
                    break;
                }
            }
        }
        let eocd = eocd_pos.ok_or_else(ApiError::internal)?;
        let entry_count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
        let cd_offset = u32::from_le_bytes([
            bytes[eocd + 16],
            bytes[eocd + 17],
            bytes[eocd + 18],
            bytes[eocd + 19],
        ]) as usize;

        let mut entries = Vec::with_capacity(entry_count);
        let mut pos = cd_offset;
        for _ in 0..entry_count {
            let cd_hdr_end = pos.checked_add(46).ok_or_else(ApiError::internal)?;
            if cd_hdr_end > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
                return Err(ApiError::internal());
            }
            let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
            let expected_crc = u32::from_le_bytes([
                bytes[pos + 16],
                bytes[pos + 17],
                bytes[pos + 18],
                bytes[pos + 19],
            ]);
            let comp_size = u32::from_le_bytes([
                bytes[pos + 20],
                bytes[pos + 21],
                bytes[pos + 22],
                bytes[pos + 23],
            ]) as usize;
            let uncomp_size = u32::from_le_bytes([
                bytes[pos + 24],
                bytes[pos + 25],
                bytes[pos + 26],
                bytes[pos + 27],
            ]) as usize;
            let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
            let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
            let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
            let local_offset = u32::from_le_bytes([
                bytes[pos + 42],
                bytes[pos + 43],
                bytes[pos + 44],
                bytes[pos + 45],
            ]) as usize;

            let name_start = cd_hdr_end;
            let name_end = name_start
                .checked_add(name_len)
                .ok_or_else(ApiError::internal)?;
            let name = std::str::from_utf8(
                bytes
                    .get(name_start..name_end)
                    .ok_or_else(ApiError::internal)?,
            )
            .map_err(|_| ApiError::internal())?
            .to_owned();

            let local_hdr_end = local_offset
                .checked_add(30)
                .ok_or_else(ApiError::internal)?;
            if local_hdr_end > bytes.len()
                || &bytes[local_offset..local_offset + 4] != b"PK\x03\x04"
            {
                return Err(ApiError::internal());
            }
            let local_name_len =
                u16::from_le_bytes([bytes[local_offset + 26], bytes[local_offset + 27]]) as usize;
            let local_extra_len =
                u16::from_le_bytes([bytes[local_offset + 28], bytes[local_offset + 29]]) as usize;
            let data_start = local_hdr_end
                .checked_add(local_name_len)
                .and_then(|v| v.checked_add(local_extra_len))
                .ok_or_else(ApiError::internal)?;
            let data_end = data_start
                .checked_add(comp_size)
                .ok_or_else(ApiError::internal)?;
            let raw = bytes
                .get(data_start..data_end)
                .ok_or_else(ApiError::internal)?;

            let data = match method {
                0 => raw.to_vec(),
                8 => inflate_raw(raw)?,
                _ => return Err(ApiError::internal()),
            };
            if data.len() != uncomp_size || crc32_ieee(&data) != expected_crc {
                return Err(ApiError::internal());
            }
            entries.push((name, data));
            pos = name_end
                .checked_add(extra_len)
                .and_then(|v| v.checked_add(comment_len))
                .ok_or_else(ApiError::internal)?;
        }
        let mut tpl = Self { entries };
        tpl.scrub_doc_props();
        Ok(tpl)
    }

    /// Xóa thông tin tác giả/người sửa cá nhân trong `docProps/core.xml` để đảm bảo Zero-PII & đa Lab SaaS.
    fn scrub_doc_props(&mut self) {
        if self.entries.iter().any(|(k, _)| k == "docProps/core.xml") {
            self.set_utf8(
                "docProps/core.xml",
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
                 <cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
                 xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
                 <dc:creator>VIETQORA</dc:creator>\
                 <cp:lastModifiedBy>VIETQORA</cp:lastModifiedBy>\
                 </cp:coreProperties>"
                    .to_owned(),
            );
        }
    }

    fn get_utf8(&self, name: &str) -> Result<String, ApiError> {
        let (_, data) = self
            .entries
            .iter()
            .find(|(k, _)| k == name)
            .ok_or_else(ApiError::internal)?;
        String::from_utf8(data.clone()).map_err(|_| ApiError::internal())
    }

    fn set_utf8(&mut self, name: &str, content: String) {
        if let Some((_, data)) = self.entries.iter_mut().find(|(k, _)| k == name) {
            *data = content.into_bytes();
        } else {
            self.entries.push((name.to_owned(), content.into_bytes()));
        }
    }

    fn into_zip_bytes(self) -> Result<Vec<u8>, ApiError> {
        let mut zip = ZipBuilder::new();
        for (name, data) in self.entries {
            zip.add_file(name, data);
        }
        zip.finish()
    }
}

// =============================================================================
// 4. Bộ nhân bản XML phẫu thuật (Direct Template Cloning — bảo toàn 100% style gốc)
// =============================================================================

#[derive(Clone, Copy)]
enum VerticalMerge {
    Restart,
    Continue,
}

fn docx_page_break() -> &'static str {
    "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"
}

/// Trích xuất văn bản hiển thị thuần túy (bỏ mọi thẻ XML, chuẩn hóa NBSP -> dấu cách) để so khớp đoạn văn an toàn.
fn xml_visible_text(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len() / 4);
    let mut in_tag = false;
    for ch in xml.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(if ch == '\u{00A0}' { ' ' } else { ch }),
            _ => {}
        }
    }
    out
}

/// Lấy `<w:rPr>` từ `<w:r>` đầu tiên (tránh nhầm `<w:pPr><w:rPr>` chứa thẻ `CT_ParaRPr`-only).
fn extract_first_run_rpr(p_xml: &str, open_end: usize, default_half_pt: u16) -> String {
    if let Some((rs, re)) = find_element_span(p_xml, "w:r", open_end) {
        if let Some((a, b)) = find_element_span(&p_xml[rs..re], "w:rPr", 0) {
            return p_xml[rs + a..rs + b].to_owned();
        }
    }
    default_tnr_rpr(default_half_pt, false)
}

/// Tìm vị trí kết thúc của thẻ mở `<tag ...>` (bỏ qua dấu `>` nằm trong ngoặc thuộc tính).
fn find_tag_open_end(xml: &str, open_start: usize) -> Option<(usize, bool)> {
    let bytes = xml.as_bytes();
    let mut i = open_start + 1;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            let self_closing = i > open_start && bytes[i - 1] == b'/';
            return Some((i + 1, self_closing));
        }
        i += 1;
    }
    None
}

/// Tìm span `(start, end)` của thẻ `<tag ...>...</tag>` (hoặc `<tag .../>`) đầu tiên từ `from`,
/// xử lý đúng thẻ lồng nhau cùng tên.
fn find_element_span(xml: &str, tag: &str, from: usize) -> Option<(usize, usize)> {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let bytes = xml.as_bytes();
    let mut search = from;

    let start = loop {
        let rel = xml[search..].find(&open_pat)?;
        let pos = search + rel;
        let next_b = bytes.get(pos + open_pat.len()).copied();
        if matches!(next_b, Some(b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n')) {
            break pos;
        }
        search = pos + open_pat.len();
    };

    let (mut cursor, self_closing) = find_tag_open_end(xml, start)?;
    if self_closing {
        return Some((start, cursor));
    }

    let mut depth = 1usize;
    while depth > 0 {
        let next_open = {
            let mut s = cursor;
            loop {
                match xml[s..].find(&open_pat) {
                    Some(rel) => {
                        let p = s + rel;
                        let nb = bytes.get(p + open_pat.len()).copied();
                        if matches!(nb, Some(b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n')) {
                            break Some(p);
                        }
                        s = p + open_pat.len();
                    }
                    None => break None,
                }
            }
        };
        let next_close = xml[cursor..].find(&close_pat).map(|rel| cursor + rel)?;
        if let Some(op) = next_open {
            if op < next_close {
                let (after_open, sc) = find_tag_open_end(xml, op)?;
                if !sc {
                    depth += 1;
                }
                cursor = after_open;
                continue;
            }
        }
        depth -= 1;
        cursor = next_close + close_pat.len();
    }
    Some((start, cursor))
}

fn find_nth_element_span(xml: &str, tag: &str, nth: usize) -> Option<(usize, usize)> {
    let mut pos = 0;
    for idx in 0..=nth {
        let (s, e) = find_element_span(xml, tag, pos)?;
        if idx == nth {
            return Some((s, e));
        }
        pos = e;
    }
    None
}

fn split_direct_children_spans(xml: &str, tag: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut pos = 0;
    while let Some((s, e)) = find_element_span(xml, tag, pos) {
        spans.push((s, e));
        pos = e;
    }
    spans
}

/// Tách `word/document.xml` thành `(prefix_with_body_open, body_inner_without_sectpr, sectpr_and_suffix)`.
fn extract_body_parts(doc_xml: &str) -> Result<(&str, &str, &str), ApiError> {
    let body_open_start = doc_xml.find("<w:body").ok_or_else(ApiError::internal)?;
    let (body_inner_start, _) =
        find_tag_open_end(doc_xml, body_open_start).ok_or_else(ApiError::internal)?;
    let body_close_start = doc_xml.rfind("</w:body>").ok_or_else(ApiError::internal)?;
    let body_inner = &doc_xml[body_inner_start..body_close_start];
    let sect_rel = body_inner
        .rfind("<w:sectPr")
        .ok_or_else(ApiError::internal)?;
    let sect_abs = body_inner_start + sect_rel;
    Ok((
        &doc_xml[..body_inner_start],
        &doc_xml[body_inner_start..sect_abs],
        &doc_xml[sect_abs..],
    ))
}

fn build_runs_with_rpr(rpr_xml: &str, text: &str) -> String {
    let mut out = String::new();
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    for (idx, line) in lines.iter().enumerate() {
        out.push_str("<w:r>");
        out.push_str(rpr_xml);
        if idx > 0 {
            out.push_str("<w:br/>");
        }
        out.push_str("<w:t xml:space=\"preserve\">");
        out.push_str(&xml_escape(line));
        out.push_str("</w:t></w:r>");
    }
    out
}

fn default_tnr_rpr(size_half_pt: u16, bold: bool) -> String {
    let b = if bold { "<w:b/>" } else { "" };
    format!(
        "<w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\"/>{b}<w:sz w:val=\"{size_half_pt}\"/><w:szCs w:val=\"{size_half_pt}\"/></w:rPr>"
    )
}

fn apply_bold_override_to_rpr(rpr: &str, bold_override: Option<bool>) -> String {
    let strip_bold = |src: &str| -> String {
        let mut s = src.replace("<w:b/>", "").replace("<w:bCs/>", "");
        while let Some((a, b)) = find_element_span(&s, "w:b", 0) {
            s.replace_range(a..b, "");
        }
        while let Some((a, b)) = find_element_span(&s, "w:bCs", 0) {
            s.replace_range(a..b, "");
        }
        s
    };
    match bold_override {
        None => rpr.to_owned(),
        Some(true) => {
            let mut s = strip_bold(rpr);
            if let Some((_, end)) = find_element_span(&s, "w:rFonts", 0) {
                s.insert_str(end, "<w:b/>");
            } else if let Some((_, end)) = find_element_span(&s, "w:rStyle", 0) {
                s.insert_str(end, "<w:b/>");
            } else if let Some(pos) = s.find("<w:rPr>") {
                s.insert_str(pos + "<w:rPr>".len(), "<w:b/>");
            }
            s
        }
        Some(false) => strip_bold(rpr),
    }
}

/// Nhân bản `<w:p>` gốc (giữ nguyên 100% `<w:pPr>`, `<w:rPr>` từ `<w:r>` đầu tiên và tùy chọn giữ nguyên `<w:drawing>`/`<mc:AlternateContent>`).
fn clone_paragraph_with_text(p_xml: &str, new_text: &str, preserve_drawings: bool) -> String {
    let (open_end, self_closing) = find_tag_open_end(p_xml, 0).unwrap_or((5, false));
    if self_closing {
        return format!(
            "<w:p>{}</w:p>",
            build_runs_with_rpr(&default_tnr_rpr(26, false), new_text)
        );
    }
    let open_tag = &p_xml[..open_end];
    let ppr = find_element_span(p_xml, "w:pPr", open_end)
        .map(|(a, b)| &p_xml[a..b])
        .unwrap_or("");
    let rpr = extract_first_run_rpr(p_xml, open_end, 26);

    let mut preserved = String::new();
    if preserve_drawings {
        for (rs, re) in split_direct_children_spans(&p_xml[open_end..], "w:r") {
            let run = &p_xml[open_end + rs..open_end + re];
            if (run.contains("<w:drawing")
                || run.contains("<w:pict")
                || run.contains("<mc:AlternateContent"))
                && !run.contains("<w:t")
            {
                preserved.push_str(run);
            }
        }
    }

    format!(
        "{open_tag}{ppr}{preserved}{}</w:p>",
        build_runs_with_rpr(&rpr, new_text)
    )
}

/// Nhân bản `<w:tc>` gốc (giữ nguyên `<w:tcPr>`, `<w:pPr>`, `<w:rPr>`), cập nhật nội dung,
/// độ rộng ô (`w:tcW`), in đậm và gộp dọc (`w:vMerge`) đúng thứ tự XSD.
fn clone_cell_with_text(
    tc_xml: &str,
    new_text: &str,
    bold_override: Option<bool>,
    width_twips: Option<u32>,
    v_merge: Option<VerticalMerge>,
) -> String {
    let mut tcpr = find_element_span(tc_xml, "w:tcPr", 0)
        .map(|(a, b)| tc_xml[a..b].to_owned())
        .unwrap_or_else(|| "<w:tcPr></w:tcPr>".to_owned());
    // Chuẩn hóa `<w:tcPr/>` self-closing thành `<w:tcPr></w:tcPr>` trước khi chèn con
    if tcpr.ends_with("/>") {
        tcpr = "<w:tcPr></w:tcPr>".to_owned();
    }

    if let Some(w) = width_twips {
        // Khi nhân bản ô sang cột động, xóa gridSpan cũ để khớp chính xác tblGrid
        if let Some((a, b)) = find_element_span(&tcpr, "w:gridSpan", 0) {
            tcpr.replace_range(a..b, "");
        }
        let new_tcw = format!("<w:tcW w:w=\"{w}\" w:type=\"dxa\"/>");
        if let Some((a, b)) = find_element_span(&tcpr, "w:tcW", 0) {
            tcpr.replace_range(a..b, &new_tcw);
        } else if let Some((ins, false)) = find_tag_open_end(&tcpr, 0) {
            tcpr.insert_str(ins, &new_tcw);
        }
    }

    // Luôn xóa vMerge cũ trước khi gắn vMerge mới đúng thứ tự XSD (sau gridSpan / tcW)
    if let Some((a, b)) = find_element_span(&tcpr, "w:vMerge", 0) {
        tcpr.replace_range(a..b, "");
    }
    if let Some(vm) = v_merge {
        let tag = match vm {
            VerticalMerge::Restart => "<w:vMerge w:val=\"restart\"/>",
            VerticalMerge::Continue => "<w:vMerge/>",
        };
        if let Some((_, b)) = find_element_span(&tcpr, "w:gridSpan", 0) {
            tcpr.insert_str(b, tag);
        } else if let Some((_, b)) = find_element_span(&tcpr, "w:tcW", 0) {
            tcpr.insert_str(b, tag);
        } else if let Some((ins, false)) = find_tag_open_end(&tcpr, 0) {
            tcpr.insert_str(ins, tag);
        }
    }

    let first_p = find_element_span(tc_xml, "w:p", 0)
        .map(|(a, b)| &tc_xml[a..b])
        .unwrap_or("<w:p/>");
    let (p_open_end, p_self_closing) = find_tag_open_end(first_p, 0).unwrap_or((5, true));
    let p_open = if p_self_closing {
        "<w:p>"
    } else {
        &first_p[..p_open_end]
    };
    let ppr = if p_self_closing {
        ""
    } else {
        find_element_span(first_p, "w:pPr", p_open_end)
            .map(|(a, b)| &first_p[a..b])
            .unwrap_or("")
    };
    let base_rpr = if p_self_closing {
        default_tnr_rpr(20, false)
    } else {
        extract_first_run_rpr(first_p, p_open_end, 20)
    };
    let final_rpr = apply_bold_override_to_rpr(&base_rpr, bold_override);

    format!(
        "<w:tc>{tcpr}{p_open}{ppr}{}</w:p></w:tc>",
        build_runs_with_rpr(&final_rpr, new_text)
    )
}

fn clone_row_with_cells(tr_xml: &str, cells: &[String]) -> String {
    let (open_end, _) = find_tag_open_end(tr_xml, 0).unwrap_or((5, false));
    let open_tag = &tr_xml[..open_end];
    let trpr = find_element_span(tr_xml, "w:trPr", open_end)
        .map(|(a, b)| &tr_xml[a..b])
        .unwrap_or("");
    let mut out = String::with_capacity(open_tag.len() + trpr.len() + cells.len() * 256);
    out.push_str(open_tag);
    out.push_str(trpr);
    for c in cells {
        out.push_str(c);
    }
    out.push_str("</w:tr>");
    out
}

fn read_tbl_grid_total_width(tbl_xml: &str) -> u32 {
    let Some((gs, ge)) = find_element_span(tbl_xml, "w:tblGrid", 0) else {
        return 13_560;
    };
    let grid = &tbl_xml[gs..ge];
    let mut sum = 0u32;
    let mut pos = 0;
    while let Some(rel) = grid[pos..].find("w:w=\"") {
        let start = pos + rel + 5;
        if let Some(end_rel) = grid[start..].find('"') {
            if let Ok(v) = grid[start..start + end_rel].parse::<u32>() {
                sum = sum.saturating_add(v);
            }
            pos = start + end_rel + 1;
        } else {
            break;
        }
    }
    if sum == 0 { 13_560 } else { sum }
}

fn rebuild_table_from_template(
    tbl_xml: &str,
    new_col_widths: Option<&[u32]>,
    new_rows: &[String],
) -> Result<String, ApiError> {
    let (open_end, _) = find_tag_open_end(tbl_xml, 0).ok_or_else(ApiError::internal)?;
    let (grid_s, grid_e) =
        find_element_span(tbl_xml, "w:tblGrid", open_end).ok_or_else(ApiError::internal)?;
    let mut prefix = tbl_xml[..grid_s].to_owned();
    let grid_xml = if let Some(widths) = new_col_widths {
        let sum_w: u32 = widths.iter().sum();
        if let Some((a, b)) = find_element_span(&prefix, "w:tblW", 0) {
            prefix.replace_range(a..b, &format!("<w:tblW w:w=\"{sum_w}\" w:type=\"dxa\"/>"));
        }
        let mut g = String::from("<w:tblGrid>");
        for &w in widths {
            let _ = write!(g, "<w:gridCol w:w=\"{w}\"/>");
        }
        g.push_str("</w:tblGrid>");
        g
    } else {
        tbl_xml[grid_s..grid_e].to_owned()
    };

    let mut out = String::with_capacity(prefix.len() + grid_xml.len() + new_rows.len() * 512);
    out.push_str(&prefix);
    out.push_str(&grid_xml);
    for r in new_rows {
        out.push_str(r);
    }
    out.push_str("</w:tbl>");
    Ok(out)
}

// =============================================================================
// 5. Phôi 2 — Direct Template Cloning cho `BANG GHI NHAN NỘI KIỂM KHÔNG ĐẠT.xlsx`
// =============================================================================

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

fn classify_error_type(status: &str, rules: &[String]) -> &'static str {
    if status == "FAIL" {
        return "Định tính không đạt";
    }
    let mut has_random = false;
    let mut has_systematic = false;
    let mut has_warning = false;
    for r in rules {
        let lower = r.trim().to_ascii_lowercase();
        match lower.as_str() {
            "1-3s" | "r-4s" | "1_3s" | "r_4s" => has_random = true,
            "2-2s" | "2_2s" | "4-1s" | "4_1s" | "3-1s" | "3_1s" | "10x" | "8x" | "9x" | "12x"
            | "6x" | "7t" => has_systematic = true,
            "1-2s" | "1_2s" => has_warning = true,
            _ => {}
        }
    }
    match (has_random, has_systematic, has_warning) {
        (true, true, _) => "Sai số ngẫu nhiên & hệ thống",
        (true, false, _) => "Sai số ngẫu nhiên",
        (false, true, _) => "Sai số hệ thống",
        (false, false, true) => "Cảnh báo (1-2s)",
        (false, false, false) if status == "WARNING" => "Cảnh báo",
        _ => "Sai số ngẫu nhiên",
    }
}

fn package_nonconforming_xlsx(
    tenant: &TenantMeta,
    from: NaiveDate,
    to: NaiveDate,
    equipment_label: Option<&str>,
    table_rows: &[NonconformingRow],
) -> Result<Vec<u8>, ApiError> {
    let mut tpl = ZipTemplate::from_bytes(TPL_P2_NONCONFORMING)?;

    // 1. Làm sạch toàn bộ khối absPath cục bộ khỏi xl/workbook.xml để tránh lộ đường dẫn máy phát triển
    let mut wb_xml = tpl.get_utf8("xl/workbook.xml")?;
    let mut search_pos = 0;
    while let Some((a, b)) = find_element_span(&wb_xml, "mc:AlternateContent", search_pos) {
        if wb_xml[a..b].contains("absPath") {
            wb_xml.replace_range(a..b, "");
            search_pos = a;
        } else {
            search_pos = b;
        }
    }
    tpl.set_utf8("xl/workbook.xml", wb_xml);

    // 2. Cập nhật tên cơ sở & khoa động vào xl/sharedStrings.xml theo từng thẻ <si> độc lập (tránh ghi đè chéo)
    let ss_xml = tpl.get_utf8("xl/sharedStrings.xml")?;
    let org_clean = xml_escape(&sanitize_excel_cell(&tenant.organization_name));
    let lab_clean = xml_escape(&sanitize_excel_cell(&tenant.lab_name));
    let si_spans = split_direct_children_spans(&ss_xml, "si");
    let mut new_ss = String::with_capacity(ss_xml.len() + 128);
    let mut cursor = 0usize;
    for (a, b) in si_spans {
        new_ss.push_str(&ss_xml[cursor..a]);
        let item = &ss_xml[a..b];
        if item == "<si><t>Trung tâm Y tế KV Cần Đước</t></si>" {
            let _ = write!(new_ss, "<si><t xml:space=\"preserve\">{org_clean}</t></si>");
        } else if item == "<si><t>Khoa Xét nghiệm</t></si>" {
            let _ = write!(new_ss, "<si><t xml:space=\"preserve\">{lab_clean}</t></si>");
        } else {
            new_ss.push_str(item);
        }
        cursor = b;
    }
    new_ss.push_str(&ss_xml[cursor..]);
    tpl.set_utf8("xl/sharedStrings.xml", new_ss);

    // 3. Nhân bản trực tiếp trên xl/worksheets/sheet2.xml (Sheet1 hiển thị chính của phôi gốc)
    let sheet_xml = tpl.get_utf8("xl/worksheets/sheet2.xml")?;
    let (sd_s, sd_e) =
        find_element_span(&sheet_xml, "sheetData", 0).ok_or_else(ApiError::internal)?;
    let sd_inner_start = find_tag_open_end(&sheet_xml, sd_s)
        .ok_or_else(ApiError::internal)?
        .0;
    let sd_inner = &sheet_xml[sd_inner_start..sd_e - "</sheetData>".len()];
    let orig_rows = split_direct_children_spans(sd_inner, "row");
    if orig_rows.len() < 5 {
        return Err(ApiError::internal());
    }

    // Giữ nguyên 100% 5 dòng tiêu đề gốc (Row 1..Row 5); điền phụ đề phạm vi ngày vào Row 4 (r="4")
    let mut new_sd = String::from("<sheetData>");
    for &(rs, re) in orig_rows.iter().take(5) {
        let row_str = &sd_inner[rs..re];
        if row_str.starts_with("<row r=\"4\"") {
            let scope = match equipment_label {
                Some(eq) => format!(
                    "Từ ngày {} đến ngày {} · Thiết bị: {eq}",
                    format_vn_date(from),
                    format_vn_date(to)
                ),
                None => format!(
                    "Từ ngày {} đến ngày {}",
                    format_vn_date(from),
                    format_vn_date(to)
                ),
            };
            let safe_scope = xml_escape(&sanitize_excel_cell(&scope));
            let row4 = format!(
                "<row r=\"4\" spans=\"1:13\" x14ac:dyDescent=\"0.3\">\
                 <c r=\"A4\" s=\"1\"/><c r=\"B4\" s=\"6\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{safe_scope}</t></is></c>\
                 <c r=\"C4\" s=\"6\"/><c r=\"D4\" s=\"6\"/><c r=\"E4\" s=\"6\"/>\
                 <c r=\"F4\" s=\"6\"/><c r=\"G4\" s=\"6\"/><c r=\"H4\" s=\"6\"/>\
                 <c r=\"I4\" s=\"6\"/><c r=\"J4\" s=\"1\"/><c r=\"K4\" s=\"1\"/>\
                 <c r=\"L4\" s=\"1\"/><c r=\"M4\" s=\"1\"/></row>"
            );
            new_sd.push_str(&row4);
        } else {
            new_sd.push_str(row_str);
        }
    }

    let mut cur_row: usize = 6;
    let mut merges = vec!["B3:I3".to_owned(), "A2:B2".to_owned(), "B4:I4".to_owned()];

    if table_rows.is_empty() {
        let notice = xml_escape(&sanitize_excel_cell(
            "Không có kết quả nội kiểm không đạt trong khoảng thời gian đã chọn.",
        ));
        let _ = write!(
            new_sd,
            "<row r=\"{cur_row}\" spans=\"1:13\" ht=\"30\" customHeight=\"1\" x14ac:dyDescent=\"0.3\">\
             <c r=\"A{cur_row}\" s=\"2\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{notice}</t></is></c>"
        );
        for c in 1..10 {
            let col = xlsx_col_letter(c);
            let _ = write!(new_sd, "<c r=\"{col}{cur_row}\" s=\"2\"/>");
        }
        new_sd.push_str("</row>");
        merges.push(format!("A{cur_row}:J{cur_row}"));
        cur_row += 1;
    } else {
        for r in table_rows {
            let test_col = if r.equipment_display.is_empty() {
                r.test_display.clone()
            } else {
                format!("{} ({})", r.test_display, r.equipment_display)
            };
            let level_col = if r.lot_display.is_empty() {
                r.level_display.clone()
            } else {
                format!("{} / Lô {}", r.level_display, r.lot_display)
            };
            let cause_col = r.root_cause_action.as_str();
            let capa_prefix = if r.capa_code.is_empty() {
                String::new()
            } else {
                format!("[{}] ", r.capa_code)
            };
            let note_col = match r.z_score {
                Some(z) if z.is_finite() => {
                    format!(
                        "{capa_prefix}{} · KQ: {} (Z={z:+.2})",
                        r.status, r.value_display
                    )
                }
                _ => format!("{capa_prefix}{} · KQ: {}", r.status, r.value_display),
            };
            let vals = [
                r.run_date_display.as_str(),
                test_col.as_str(),
                level_col.as_str(),
                r.rules_display.as_str(),
                r.error_type_display.as_str(),
                cause_col,
                r.rerun_display.as_str(),
                r.performer.as_str(),
                r.approver.as_str(),
                note_col.as_str(),
            ];
            let _ = write!(
                new_sd,
                "<row r=\"{cur_row}\" spans=\"1:13\" ht=\"49.95\" customHeight=\"1\" x14ac:dyDescent=\"0.3\">"
            );
            for (ci, val) in vals.iter().enumerate() {
                let col = xlsx_col_letter(ci);
                let safe = xml_escape(&sanitize_excel_cell(val));
                let _ = write!(
                    new_sd,
                    "<c r=\"{col}{cur_row}\" s=\"2\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{safe}</t></is></c>"
                );
            }
            new_sd.push_str("</row>");
            cur_row += 1;
        }
    }

    // Đệm đủ tối thiểu 8 dòng kẻ ô trống (Row 6..13) khớp y hệt phôi gốc
    while cur_row <= 13 {
        let _ = write!(
            new_sd,
            "<row r=\"{cur_row}\" spans=\"1:13\" ht=\"49.95\" customHeight=\"1\" x14ac:dyDescent=\"0.3\">"
        );
        for ci in 0..10 {
            let col = xlsx_col_letter(ci);
            let _ = write!(new_sd, "<c r=\"{col}{cur_row}\" s=\"2\"/>");
        }
        new_sd.push_str("</row>");
        cur_row += 1;
    }

    // Khối chữ ký động bên dưới bảng (cập nhật động chỉ số hàng & mergeCells)
    let sig_row_1 = cur_row + 1;
    let sig_row_2 = cur_row + 2;
    let _ = write!(
        new_sd,
        "<row r=\"{sig_row_1}\" spans=\"1:13\" ht=\"20\" customHeight=\"1\">\
         <c r=\"A{sig_row_1}\" s=\"6\" t=\"inlineStr\"><is><t>NGƯỜI LẬP BẢNG</t></is></c>\
         <c r=\"G{sig_row_1}\" s=\"6\" t=\"inlineStr\"><is><t>TRƯỞNG KHOA XÉT NGHIỆM</t></is></c>\
         </row>\
         <row r=\"{sig_row_2}\" spans=\"1:13\" ht=\"18\" customHeight=\"1\">\
         <c r=\"A{sig_row_2}\" s=\"6\" t=\"inlineStr\"><is><t>(Ký, ghi rõ họ tên)</t></is></c>\
         <c r=\"G{sig_row_2}\" s=\"6\" t=\"inlineStr\"><is><t>(Ký, ghi rõ họ tên)</t></is></c>\
         </row></sheetData>"
    );
    merges.push(format!("A{sig_row_1}:D{sig_row_1}"));
    merges.push(format!("G{sig_row_1}:J{sig_row_1}"));
    merges.push(format!("A{sig_row_2}:D{sig_row_2}"));
    merges.push(format!("G{sig_row_2}:J{sig_row_2}"));

    let mut updated_sheet = String::with_capacity(sheet_xml.len() + new_sd.len());
    updated_sheet.push_str(&sheet_xml[..sd_s]);
    updated_sheet.push_str(&new_sd);
    updated_sheet.push_str(&sheet_xml[sd_e..]);

    // Cập nhật <dimension>, đóng băng dòng 5 (<pane> + <selection pane="bottomLeft"/> chuẩn SpreadsheetML) và <mergeCells>
    if let Some((a, b)) = find_element_span(&updated_sheet, "dimension", 0) {
        updated_sheet.replace_range(a..b, &format!("<dimension ref=\"A1:M{sig_row_2}\"/>"));
    }
    if let Some((sv_s, sv_e)) = find_element_span(&updated_sheet, "sheetView", 0) {
        if let Some((open_end, false)) = find_tag_open_end(&updated_sheet, sv_s) {
            let open_tag = updated_sheet[sv_s..open_end].to_owned();
            let clean_sv = format!(
                "{open_tag}<pane ySplit=\"5\" topLeftCell=\"A6\" activePane=\"bottomLeft\" state=\"frozen\"/><selection pane=\"bottomLeft\" activeCell=\"A6\" sqref=\"A6\"/></sheetView>"
            );
            updated_sheet.replace_range(sv_s..sv_e, &clean_sv);
        }
    }
    let mut merge_xml = format!("<mergeCells count=\"{}\">", merges.len());
    for m in &merges {
        let _ = write!(merge_xml, "<mergeCell ref=\"{m}\"/>");
    }
    merge_xml.push_str("</mergeCells>");
    if let Some((a, b)) = find_element_span(&updated_sheet, "mergeCells", 0) {
        updated_sheet.replace_range(a..b, &merge_xml);
    }

    tpl.set_utf8("xl/worksheets/sheet2.xml", updated_sheet);
    tpl.into_zip_bytes()
}

fn select_daily_ledger_template(department: Option<&str>) -> &'static [u8] {
    let Some(dept) = department else {
        return TPL_P1_SINH_HOA;
    };
    let upper = dept.to_uppercase();
    let has_alcohol_token = upper
        .split(|c: char| !c.is_alphanumeric())
        .any(|tok| tok == "CON" || tok == "CỒN" || tok == "ETH");
    if upper.contains("HUYET") || upper.contains("HUYẾT") || upper.contains("HEMA") {
        TPL_P1_HUYET_HOC
    } else if upper.contains("ETHANOL") || upper.contains("CỒN") || has_alcohol_token {
        TPL_P1_CON
    } else if upper.contains("ION") || upper.contains("DIEN GIAI") || upper.contains("ĐIỆN GIẢI")
    {
        TPL_P1_ION
    } else if upper.contains("MIEN DICH") || upper.contains("MIỄN DỊCH") || upper.contains("IMMUNO")
    {
        TPL_P1_MIEN_DICH
    } else if upper.contains("HBA1C") {
        TPL_P1_HBA1C
    } else {
        TPL_P1_SINH_HOA
    }
}
// =============================================================================
// 6. Phôi 1 — Sổ theo dõi kết quả nội kiểm hàng ngày (.docx, A4 ngang, tự tách tờ >14 cột)
// =============================================================================

#[cfg(test)]
fn daily_ledger_doc_code(department: Option<&str>) -> &'static str {
    let Some(dept) = department else {
        return "XN.QTQL.029-BM.01";
    };
    let upper = dept.to_uppercase();
    let has_alcohol_token = upper
        .split(|c: char| !c.is_alphanumeric())
        .any(|tok| tok == "CON" || tok == "CỒN" || tok == "ETH");
    if upper.contains("HUYET") || upper.contains("HUYẾT") || upper.contains("HEMA") {
        "XN.QTQL.029-BM.02"
    } else if upper.contains("ION")
        || upper.contains("DIEN GIAI")
        || upper.contains("ĐIỆN GIẢI")
        || upper.contains("ETHANOL")
        || upper.contains("CỒN")
        || has_alcohol_token
    {
        "XN.QTQL.029-BM.03"
    } else if upper.contains("HBA1C") {
        "XN.QTQL.029-BM.05"
    } else {
        "XN.QTQL.029-BM.01"
    }
}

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

#[allow(dead_code)]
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
    let inferred_dept = if department.is_some() {
        department.as_deref()
    } else {
        let mut unique_depts = chains
            .iter()
            .filter_map(|c| non_empty_trimmed(&c.department))
            .collect::<BTreeSet<_>>();
        if unique_depts.len() == 1 {
            unique_depts.pop_first()
        } else {
            None
        }
    };
    let raw_tpl_bytes = select_daily_ledger_template(inferred_dept);
    let mut tpl = ZipTemplate::from_bytes(raw_tpl_bytes)?;
    let orig_doc_xml = tpl.get_utf8("word/document.xml")?;
    let (doc_prefix, orig_body, doc_suffix) = extract_body_parts(&orig_doc_xml)?;

    // Bóc tách các phần tử mẫu trực tiếp từ phôi gốc (tiêu đề, bảng thông tin THÁNG/NĂM/LOT/HSD, bảng dữ liệu chính)
    let orig_ps = split_direct_children_spans(orig_body, "w:p");
    let tpl_title_p = orig_ps
        .iter()
        .map(|&(a, b)| &orig_body[a..b])
        .find(|p| p.contains("<w:t"))
        .unwrap_or("<w:p><w:r><w:t>SỔ THEO DÕI KẾT QUẢ NỘI KIỂM HÀNG NGÀY</w:t></w:r></w:p>");
    let (meta_s, meta_e) =
        find_nth_element_span(orig_body, "w:tbl", 0).ok_or_else(ApiError::internal)?;
    let tpl_meta_tbl = &orig_body[meta_s..meta_e];
    let (data_s, data_e) =
        find_nth_element_span(orig_body, "w:tbl", 1).ok_or_else(ApiError::internal)?;
    let tpl_data_tbl = &orig_body[data_s..data_e];

    let meta_rows = split_direct_children_spans(tpl_meta_tbl, "w:tr");
    let tpl_meta_row = meta_rows
        .first()
        .map(|&(a, b)| &tpl_meta_tbl[a..b])
        .ok_or_else(ApiError::internal)?;
    let tpl_meta_cells = split_direct_children_spans(tpl_meta_row, "w:tc");

    let data_rows = split_direct_children_spans(tpl_data_tbl, "w:tr");
    let tpl_hdr_row = data_rows
        .first()
        .map(|&(a, b)| &tpl_data_tbl[a..b])
        .ok_or_else(ApiError::internal)?;
    let tpl_dat_row = data_rows
        .get(1)
        .or_else(|| data_rows.first())
        .map(|&(a, b)| &tpl_data_tbl[a..b])
        .ok_or_else(ApiError::internal)?;
    let hdr_cells_spans = split_direct_children_spans(tpl_hdr_row, "w:tc");
    let dat_cells_spans = split_direct_children_spans(tpl_dat_row, "w:tc");
    let hdr_date_tc = hdr_cells_spans
        .first()
        .map(|&(a, b)| &tpl_hdr_row[a..b])
        .ok_or_else(ApiError::internal)?;
    let hdr_test_tc = hdr_cells_spans
        .get(1)
        .or_else(|| hdr_cells_spans.first())
        .map(|&(a, b)| &tpl_hdr_row[a..b])
        .ok_or_else(ApiError::internal)?;
    let hdr_actor_tc = hdr_cells_spans
        .get(hdr_cells_spans.len().saturating_sub(2))
        .unwrap_or(&hdr_cells_spans[0]);
    let hdr_actor_tc = &tpl_hdr_row[hdr_actor_tc.0..hdr_actor_tc.1];
    let hdr_note_tc = hdr_cells_spans
        .last()
        .map(|&(a, b)| &tpl_hdr_row[a..b])
        .ok_or_else(ApiError::internal)?;

    let dat_date_tc = dat_cells_spans
        .first()
        .map(|&(a, b)| &tpl_dat_row[a..b])
        .ok_or_else(ApiError::internal)?;
    let dat_test_tc = dat_cells_spans
        .get(1)
        .or_else(|| dat_cells_spans.first())
        .map(|&(a, b)| &tpl_dat_row[a..b])
        .ok_or_else(ApiError::internal)?;
    let dat_actor_tc = dat_cells_spans
        .get(dat_cells_spans.len().saturating_sub(2))
        .unwrap_or(&dat_cells_spans[0]);
    let dat_actor_tc = &tpl_dat_row[dat_actor_tc.0..dat_actor_tc.1];
    let dat_note_tc = dat_cells_spans
        .last()
        .map(|&(a, b)| &tpl_dat_row[a..b])
        .ok_or_else(ApiError::internal)?;

    let total_tbl_w = read_tbl_grid_total_width(tpl_data_tbl);
    let mut new_body = String::new();

    for (sheet_idx, chunk) in chunks.iter().enumerate() {
        if sheet_idx > 0 {
            new_body.push_str(docx_page_break());
        }
        let sheet_no = sheet_idx + 1;

        let depts: BTreeSet<&str> = chunk.iter().map(|c| c.department.as_str()).collect();
        let equips: BTreeSet<&str> = chunk.iter().map(|c| c.equipment_name.as_str()).collect();
        let lots: BTreeSet<&str> = chunk.iter().map(|c| c.lot_number.as_str()).collect();
        let exps: BTreeSet<String> = chunk
            .iter()
            .filter_map(|c| c.expiry_date.map(format_vn_date))
            .collect();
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
        let lot_label = if lots.is_empty() {
            "—".to_owned()
        } else {
            lots.into_iter().collect::<Vec<_>>().join("; ")
        };
        let exp_label = if exps.is_empty() {
            "—".to_owned()
        } else {
            exps.into_iter().collect::<Vec<_>>().join("; ")
        };
        let level_label = match req.level_no {
            Some(lv) => format!("Mức nồng độ: Level {lv}"),
            None => "Mức nồng độ: Tất cả".to_owned(),
        };

        // Tiêu đề chính nhân bản trực tiếp từ `<w:p>` mẫu gốc
        new_body.push_str(&clone_paragraph_with_text(
            tpl_title_p,
            &format!(
                "SỔ THEO DÕI KẾT QUẢ NỘI KIỂM HÀNG NGÀY — {} (Tờ {sheet_no}/{total_sheets})",
                tenant.lab_name.to_uppercase()
            ),
            false,
        ));
        new_body.push_str(&format!(
            "<w:p><w:pPr><w:spacing w:before=\"20\" w:after=\"60\"/><w:jc w:val=\"center\"/></w:pPr>{}</w:p>",
            build_runs_with_rpr(
                &default_tnr_rpr(18, false),
                &format!(
                    "{} · Bộ phận: {dept_label} · Thiết bị: {equip_label} · {level_label} · {lock_banner}",
                    tenant.organization_name
                )
            )
        ));

        // Bảng thông tin đầu tờ [TBL #1] (THÁNG / NĂM / LOT / HSD) giữ nguyên 100% style gốc
        if tpl_meta_cells.len() >= 4 {
            let meta_row_cells = vec![
                clone_cell_with_text(
                    &tpl_meta_row[tpl_meta_cells[0].0..tpl_meta_cells[0].1],
                    &format!("THÁNG: {:02}", period_start.month()),
                    None,
                    None,
                    None,
                ),
                clone_cell_with_text(
                    &tpl_meta_row[tpl_meta_cells[1].0..tpl_meta_cells[1].1],
                    &format!("NĂM: {:04}", period_start.year()),
                    None,
                    None,
                    None,
                ),
                clone_cell_with_text(
                    &tpl_meta_row[tpl_meta_cells[2].0..tpl_meta_cells[2].1],
                    &format!("LOT: {lot_label}"),
                    None,
                    None,
                    None,
                ),
                clone_cell_with_text(
                    &tpl_meta_row[tpl_meta_cells[3].0..tpl_meta_cells[3].1],
                    &format!("HSD: {exp_label}"),
                    None,
                    None,
                    None,
                ),
            ];
            let cloned_meta_row = clone_row_with_cells(tpl_meta_row, &meta_row_cells);
            new_body.push_str(&rebuild_table_from_template(
                tpl_meta_tbl,
                None,
                &[cloned_meta_row],
            )?);
        }

        // Bảng dữ liệu chính [TBL #2]: nhân bản cột động (<w:gridCol> + <w:tc>) và dòng ngày 01..31
        let n_tests = chunk.len().max(1);
        let date_w = 720u32;
        let actor_w = 1_320u32;
        let note_w = 1_680u32;
        let rem_w = total_tbl_w.saturating_sub(date_w + actor_w + note_w);
        let test_w = (rem_w / n_tests as u32).max(520);
        let mut col_widths = Vec::with_capacity(n_tests + 3);
        col_widths.push(date_w);
        for _ in 0..n_tests {
            col_widths.push(test_w);
        }
        col_widths.push(actor_w);
        col_widths.push(note_w);

        let mut built_rows: Vec<String> = Vec::with_capacity(days_in_month as usize + 6);

        // Dòng tiêu đề cột
        let mut hdr_cells = Vec::with_capacity(col_widths.len());
        hdr_cells.push(clone_cell_with_text(
            hdr_date_tc,
            "NGÀY",
            Some(true),
            Some(date_w),
            None,
        ));
        if chunk.is_empty() {
            hdr_cells.push(clone_cell_with_text(
                hdr_test_tc,
                "Chưa có chỉ tiêu IQC",
                Some(true),
                Some(test_w),
                None,
            ));
        } else {
            for col in *chunk {
                let target_line = match (col.target_mean, col.target_sd) {
                    (Some(m), Some(s)) => {
                        format!("\nM:{} SD:{}", format_compact_num(m), format_compact_num(s))
                    }
                    _ => String::new(),
                };
                let label = format!("{}\nL{}{target_line}", col.test_code, col.level_no);
                hdr_cells.push(clone_cell_with_text(
                    hdr_test_tc,
                    &label,
                    Some(true),
                    Some(test_w),
                    None,
                ));
            }
        }
        hdr_cells.push(clone_cell_with_text(
            hdr_actor_tc,
            "Người thực hiện",
            Some(true),
            Some(actor_w),
            None,
        ));
        hdr_cells.push(clone_cell_with_text(
            hdr_note_tc,
            "Ghi chú",
            Some(true),
            Some(note_w),
            None,
        ));
        built_rows.push(clone_row_with_cells(tpl_hdr_row, &hdr_cells));

        // 28..31 dòng ngày trong tháng
        for day in 1..=days_in_month {
            let mut row_cells = Vec::with_capacity(col_widths.len());
            row_cells.push(clone_cell_with_text(
                dat_date_tc,
                &format!("{day:02}"),
                None,
                Some(date_w),
                None,
            ));

            let mut day_actors: BTreeSet<String> = BTreeSet::new();
            let mut day_notes: Vec<String> = Vec::new();

            if chunk.is_empty() {
                row_cells.push(clone_cell_with_text(
                    dat_test_tc,
                    "",
                    None,
                    Some(test_w),
                    None,
                ));
            } else {
                for col in *chunk {
                    if let Some(day_runs) = runs_by_chain_day.get(&(col.chain_id, day)) {
                        let mut cell_lines: Vec<String> = Vec::with_capacity(day_runs.len());
                        for cell_run in day_runs {
                            if !cell_run.actor_display.is_empty() {
                                day_actors.insert(cell_run.actor_display.clone());
                            }
                            let base_val = match (cell_run.value, cell_run.qual_value.as_deref()) {
                                (Some(v), _) => format_num(v, 2),
                                (None, Some(q)) => q.to_owned(),
                                (None, None) => String::new(),
                            };
                            let mut marker = String::new();
                            if cell_run.is_excluded {
                                marker.push_str(" [LT]");
                                day_notes.push(format!("{}: Loại trừ", col.test_code));
                            } else if cell_run.status == "REJECT" {
                                marker.push_str(" [LỖI]");
                                let rules = cell_run.westgard_rules.join(",");
                                if rules.is_empty() {
                                    day_notes.push(format!("{}: Không đạt", col.test_code));
                                } else {
                                    day_notes.push(format!("{}: {rules}", col.test_code));
                                }
                            } else if cell_run.status == "WARNING" {
                                marker.push_str(" [W]");
                                let rules = cell_run.westgard_rules.join(",");
                                if !rules.is_empty() {
                                    day_notes.push(format!("{}: {rules}", col.test_code));
                                }
                            }
                            cell_lines.push(format!("{base_val}{marker}"));
                        }
                        let txt = cell_lines.join("\n");
                        row_cells.push(clone_cell_with_text(
                            dat_test_tc,
                            &txt,
                            None,
                            Some(test_w),
                            None,
                        ));
                    } else {
                        row_cells.push(clone_cell_with_text(
                            dat_test_tc,
                            "",
                            None,
                            Some(test_w),
                            None,
                        ));
                    }
                }
            }

            let actor_str = day_actors.into_iter().collect::<Vec<_>>().join(", ");
            let note_str = day_notes.join("; ");
            row_cells.push(clone_cell_with_text(
                dat_actor_tc,
                &actor_str,
                None,
                Some(actor_w),
                None,
            ));
            row_cells.push(clone_cell_with_text(
                dat_note_tc,
                &note_str,
                None,
                Some(note_w),
                None,
            ));
            built_rows.push(clone_row_with_cells(tpl_dat_row, &row_cells));
        }

        // 4 dòng thống kê cuối tháng (n, Mean, SD, CV%)
        if !chunk.is_empty() {
            type StatFmtFn = fn(&SigmaMonthStat) -> String;
            let stat_defs: [(&str, StatFmtFn); 4] = [
                ("n", |s| s.n_points.to_string()),
                ("Mean", |s| {
                    s.mean_val.map(|v| format_num(v, 2)).unwrap_or_default()
                }),
                ("SD", |s| {
                    s.sd_val.map(|v| format_num(v, 3)).unwrap_or_default()
                }),
                ("CV%", |s| {
                    s.cv_pct.map(|v| format_num(v, 2)).unwrap_or_default()
                }),
            ];
            for (stat_label, fmt_fn) in stat_defs {
                let mut scells = Vec::with_capacity(col_widths.len());
                scells.push(clone_cell_with_text(
                    dat_date_tc,
                    stat_label,
                    Some(true),
                    Some(date_w),
                    None,
                ));
                for col in *chunk {
                    let val = stats_by_chain
                        .get(&col.chain_id)
                        .map(fmt_fn)
                        .unwrap_or_default();
                    scells.push(clone_cell_with_text(
                        dat_test_tc,
                        &val,
                        Some(true),
                        Some(test_w),
                        None,
                    ));
                }
                scells.push(clone_cell_with_text(
                    dat_actor_tc,
                    "",
                    None,
                    Some(actor_w),
                    None,
                ));
                scells.push(clone_cell_with_text(
                    dat_note_tc,
                    "",
                    None,
                    Some(note_w),
                    None,
                ));
                built_rows.push(clone_row_with_cells(tpl_dat_row, &scells));
            }
        }

        new_body.push_str(&rebuild_table_from_template(
            tpl_data_tbl,
            Some(&col_widths),
            &built_rows,
        )?);

        // Chú thích ký hiệu & khối chữ ký cuối tờ
        new_body.push_str(&format!(
            "<w:p><w:pPr><w:spacing w:before=\"40\" w:after=\"40\"/><w:jc w:val=\"left\"/></w:pPr>{}</w:p>",
            build_runs_with_rpr(
                &default_tnr_rpr(16, false),
                "Ký hiệu: [W] Cảnh báo · [LỖI] Không đạt Westgard · [LT] Loại trừ thống kê"
            )
        ));
        new_body.push_str(&format!(
            "<w:p><w:pPr><w:spacing w:before=\"60\" w:after=\"20\"/><w:jc w:val=\"center\"/></w:pPr>{}</w:p>",
            build_runs_with_rpr(
                &default_tnr_rpr(20, true),
                "NGƯỜI THỰC HIỆN                                                      NGƯỜI XEM XÉT / QA                                                      TRƯỞNG KHOA XÉT NGHIỆM"
            )
        ));
    }

    let final_doc = format!("{doc_prefix}{new_body}{doc_suffix}");
    tpl.set_utf8("word/document.xml", final_doc);
    let bytes = tpl.into_zip_bytes()?;

    let filename = format!("so-theo-doi-noi-kiem-{period}.docx");
    build_attachment_response(DOCX_CONTENT_TYPE, &filename, bytes)
}

// =============================================================================
// 7. Phôi 2 — Bảng ghi nhận nội kiểm không đạt (.xlsx)
// =============================================================================

#[allow(dead_code)]
struct NonconformingRow {
    sort_ts: DateTime<Utc>,
    run_date_display: String,
    equipment_display: String,
    test_display: String,
    lot_display: String,
    level_display: String,
    status: String,
    value_display: String,
    mean_sd_display: String,
    z_score: Option<f64>,
    rules_display: String,
    error_type_display: String,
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

        let status: String = row.try_get("status").map_err(database_error)?;
        let error_type_display = classify_error_type(&status, &rules).to_owned();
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
            status,
            value_display: value
                .map(|v| format_num(v, decimal_places))
                .or(qual_value)
                .unwrap_or_default(),
            mean_sd_display,
            z_score: row.try_get("z_score").map_err(database_error)?,
            rules_display: rules.join(", "),
            error_type_display,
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
            value_display: format!("Không đạt ({record_code})"),
            mean_sd_display: "Vạch C/T".to_owned(),
            z_score: None,
            rules_display: "Định tính FAIL".to_owned(),
            error_type_display: "Định tính không đạt".to_owned(),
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

#[allow(dead_code)]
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

    let mut tpl = ZipTemplate::from_bytes(TPL_P3_ANNUAL_PLAN)?;
    let orig_doc_xml = tpl.get_utf8("word/document.xml")?;
    let (doc_prefix, orig_body, doc_suffix) = extract_body_parts(&orig_doc_xml)?;

    // Tách đúng thứ tự thẻ con trực tiếp trong <w:body> của phôi gốc `kê hoạch triển khai thực hiện nội kiểm.docx`
    let p_spans = split_direct_children_spans(orig_body, "w:p");
    let (tbl_s, tbl_e) =
        find_nth_element_span(orig_body, "w:tbl", 0).ok_or_else(ApiError::internal)?;
    let tpl_tbl = &orig_body[tbl_s..tbl_e];

    let today_vn = vietnam_today();
    let org_upper = tenant.organization_name.to_uppercase();
    let lab_upper = tenant.lab_name.to_uppercase();

    // Nhận diện các đoạn văn gốc theo nội dung (không phụ thuộc cứng chỉ số rỗng)
    let mut new_body = String::new();
    let mut dept_sample_p: Option<&str> = None;
    let mut inserted_depts = false;
    let mut inserted_table = false;

    for &(ps, pe) in &p_spans {
        // Nếu đi qua vị trí bảng gốc mà chưa chèn bảng kế hoạch -> chèn bảng đã nhân bản
        if !inserted_table && ps > tbl_s {
            let tpl_rows = split_direct_children_spans(tpl_tbl, "w:tr");
            let hdr_row_xml = tpl_rows
                .first()
                .map(|&(a, b)| &tpl_tbl[a..b])
                .ok_or_else(ApiError::internal)?;
            let sample_row_xml = tpl_rows
                .get(1)
                .map(|&(a, b)| &tpl_tbl[a..b])
                .ok_or_else(ApiError::internal)?;
            let total_row_xml = tpl_rows
                .last()
                .map(|&(a, b)| &tpl_tbl[a..b])
                .ok_or_else(ApiError::internal)?;

            // Sửa lỗi chính tả "Gía" -> "Giá" trong dòng tiêu đề gốc mà giữ nguyên 100% style ô
            let fixed_hdr_row = hdr_row_xml.replace("Gía", "Giá");
            let sample_cells = split_direct_children_spans(sample_row_xml, "w:tc");
            if sample_cells.len() < 6 {
                return Err(ApiError::internal());
            }

            let mut rows_out = vec![fixed_hdr_row];
            let mut stt = 0usize;
            for (dept_name, equips) in &tree {
                for (eq_name, tests) in equips {
                    stt += 1;
                    let mut freq_set: BTreeSet<&str> = BTreeSet::new();
                    let mut summary_parts: Vec<String> = Vec::new();
                    for agg in tests.values() {
                        for f in &agg.frequencies {
                            freq_set.insert(f);
                        }
                        let tea_str = agg
                            .tea_percent
                            .map(|t| format!(" (TEa: {}%)", format_compact_num(t)))
                            .unwrap_or_default();
                        summary_parts.push(format!("{}{tea_str}", agg.test_name));
                    }
                    let item_desc =
                        format!("{dept_name} — {eq_name}\n{}", summary_parts.join("; "));
                    let freq_str = if freq_set.is_empty() {
                        "Hằng ngày".to_owned()
                    } else {
                        freq_set.into_iter().collect::<Vec<_>>().join(", ")
                    };
                    // Khóa tài chính 2 lớp (VIEW_INVENTORY_FINANCIAL): luôn để trống cột Giá dự kiến & Thành tiền dự kiến
                    let row_cells = vec![
                        clone_cell_with_text(
                            &sample_row_xml[sample_cells[0].0..sample_cells[0].1],
                            &stt.to_string(),
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &sample_row_xml[sample_cells[1].0..sample_cells[1].1],
                            &item_desc,
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &sample_row_xml[sample_cells[2].0..sample_cells[2].1],
                            &freq_str,
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &sample_row_xml[sample_cells[3].0..sample_cells[3].1],
                            "",
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &sample_row_xml[sample_cells[4].0..sample_cells[4].1],
                            "",
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &sample_row_xml[sample_cells[5].0..sample_cells[5].1],
                            "",
                            None,
                            None,
                            None,
                        ),
                    ];
                    rows_out.push(clone_row_with_cells(sample_row_xml, &row_cells));
                }
            }
            if stt == 0 {
                let row_cells = vec![
                    clone_cell_with_text(
                        &sample_row_xml[sample_cells[0].0..sample_cells[0].1],
                        "1",
                        None,
                        None,
                        None,
                    ),
                    clone_cell_with_text(
                        &sample_row_xml[sample_cells[1].0..sample_cells[1].1],
                        "Chưa có chỉ tiêu nội kiểm đang hoạt động",
                        None,
                        None,
                        None,
                    ),
                    clone_cell_with_text(
                        &sample_row_xml[sample_cells[2].0..sample_cells[2].1],
                        "—",
                        None,
                        None,
                        None,
                    ),
                    clone_cell_with_text(
                        &sample_row_xml[sample_cells[3].0..sample_cells[3].1],
                        "",
                        None,
                        None,
                        None,
                    ),
                    clone_cell_with_text(
                        &sample_row_xml[sample_cells[4].0..sample_cells[4].1],
                        "",
                        None,
                        None,
                        None,
                    ),
                    clone_cell_with_text(
                        &sample_row_xml[sample_cells[5].0..sample_cells[5].1],
                        "",
                        None,
                        None,
                        None,
                    ),
                ];
                rows_out.push(clone_row_with_cells(sample_row_xml, &row_cells));
            }
            // Xóa trắng toàn bộ ô giá trị trên dòng Tổng gốc để đảm bảo fail-closed khóa tài chính 2 lớp
            let total_cells_spans = split_direct_children_spans(total_row_xml, "w:tc");
            if !total_cells_spans.is_empty() {
                let mut clean_total_cells = Vec::with_capacity(total_cells_spans.len());
                for (ci, &(cs, ce)) in total_cells_spans.iter().enumerate() {
                    let lbl = if ci == 0 { "Tổng" } else { "" };
                    clean_total_cells.push(clone_cell_with_text(
                        &total_row_xml[cs..ce],
                        lbl,
                        Some(ci == 0),
                        None,
                        None,
                    ));
                }
                rows_out.push(clone_row_with_cells(total_row_xml, &clean_total_cells));
            } else {
                rows_out.push(total_row_xml.to_owned());
            }
            new_body.push_str(&rebuild_table_from_template(tpl_tbl, None, &rows_out)?);
            inserted_table = true;
        }

        let p_xml = &orig_body[ps..pe];
        // Bỏ qua các đoạn nằm bên trong bảng gốc
        if ps >= tbl_s && pe <= tbl_e {
            continue;
        }

        let p_vis = xml_visible_text(p_xml);
        if p_vis.contains("CẦN ĐƯỚC") && p_vis.contains("CỘNG HÒA") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("{org_upper}        CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM"),
                false,
            ));
        } else if p_vis.contains("CĐHA") && p_vis.contains("Độc lập") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("  {lab_upper}                Độc lập – Tự do – Hạnh phúc"),
                false,
            ));
        } else if p_vis.contains("KH.XN") {
            // Giữ nguyên các đường kẻ <w:drawing>/<mc:AlternateContent> gốc của phôi!
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!(
                    "Số: ....../KH.XN            Ngày {:02} tháng {:02} năm {:04}",
                    today_vn.day(),
                    today_vn.month(),
                    today_vn.year()
                ),
                true,
            ));
        } else if p_vis.contains("Thực hiện nội kiểm tra") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("Thực hiện nội kiểm tra năm {}", req.year),
                false,
            ));
        } else if p_vis.contains("huyết học")
            || p_vis.contains("sinh hóa")
            || p_vis.contains("Điện giải đồ")
        {
            if dept_sample_p.is_none() {
                dept_sample_p = Some(p_xml);
            }
            if !inserted_depts {
                let sample = dept_sample_p.unwrap_or(p_xml);
                if tree.is_empty() {
                    new_body.push_str(&clone_paragraph_with_text(
                        sample,
                        "Chưa có chuỗi nội kiểm hoạt động trong danh mục để lập kế hoạch.",
                        false,
                    ));
                } else {
                    for (dept_name, equips) in &tree {
                        let mut test_labels: BTreeSet<String> = BTreeSet::new();
                        for tests in equips.values() {
                            for agg in tests.values() {
                                test_labels.insert(agg.test_name.clone());
                            }
                        }
                        let labels_vec: Vec<&str> =
                            test_labels.iter().map(String::as_str).collect();
                        let line = format!(
                            "Xét nghiệm {} ({} thông số): {}.",
                            dept_name,
                            labels_vec.len(),
                            labels_vec.join(", ")
                        );
                        new_body.push_str(&clone_paragraph_with_text(sample, &line, false));
                    }
                }
                inserted_depts = true;
            }
        } else if p_vis.contains("Thời gian thực hiện") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("4. Thời gian thực hiện: năm {}", req.year),
                false,
            ));
        } else if p_vis.contains("DUYỆT LÃNH ĐẠO") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!(
                    "            DUYỆT LÃNH ĐẠO                                       {lab_upper}"
                ),
                false,
            ));
        } else {
            // Giữ nguyên 100% nguyên bản (gồm `KẾ HOẠCH` kèm drawing line, `1. Thực hiện...`, `2. Kinh phí...`, `3. Người thực hiện...`)
            new_body.push_str(p_xml);
        }
    }
    if !inserted_table {
        new_body.push_str(tpl_tbl);
    }

    let final_doc = format!("{doc_prefix}{new_body}{doc_suffix}");
    tpl.set_utf8("word/document.xml", final_doc);
    let bytes = tpl.into_zip_bytes()?;

    let filename = format!("ke-hoach-noi-kiem-nam-{}.docx", req.year);
    build_attachment_response(DOCX_CONTENT_TYPE, &filename, bytes)
}

// =============================================================================
// 9. Phôi 4A — Phiếu / Sổ Đánh giá IQC Định tính (Vạch C/T) (.docx)
// =============================================================================

#[allow(dead_code)]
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

#[allow(dead_code)]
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

    let (records, _range_label, filename) = if let Some(record_id) = req.record_id {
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

    let mut tpl = ZipTemplate::from_bytes(TPL_P4A_QUALITATIVE)?;
    let orig_doc_xml = tpl.get_utf8("word/document.xml")?;
    let (doc_prefix, orig_body, doc_suffix) = extract_body_parts(&orig_doc_xml)?;

    let orig_ps = split_direct_children_spans(orig_body, "w:p");
    let (tbl_s, tbl_e) =
        find_nth_element_span(orig_body, "w:tbl", 0).ok_or_else(ApiError::internal)?;
    let tpl_tbl = &orig_body[tbl_s..tbl_e];
    let tpl_tbl_rows = split_direct_children_spans(tpl_tbl, "w:tr");
    let tpl_hdr_row = tpl_tbl_rows
        .first()
        .map(|&(a, b)| &tpl_tbl[a..b])
        .ok_or_else(ApiError::internal)?;
    let tpl_dat_row = tpl_tbl_rows
        .get(1)
        .map(|&(a, b)| &tpl_tbl[a..b])
        .ok_or_else(ApiError::internal)?;
    let tpl_dat_cells = split_direct_children_spans(tpl_dat_row, "w:tc");
    if tpl_dat_cells.len() < 4 {
        return Err(ApiError::internal());
    }

    let find_p = |needle: &str| -> &str {
        orig_ps
            .iter()
            .filter(|&&(a, b)| !(a >= tbl_s && b <= tbl_e))
            .map(|&(a, b)| &orig_body[a..b])
            .find(|p| xml_visible_text(p).contains(needle))
            .unwrap_or("<w:p/>")
    };
    let p_title = find_p("PHIẾU ĐÁNH GIÁ");
    let p_date = find_p("Ngày thực hiện");
    let p_reagent = find_p("Tên sinh phẩm");
    let p_lot = find_p("Lot:");
    let p_hsd = find_p("HSD:");
    let p_source = find_p("nguồn gốc");
    let p_codes = find_p("Mã số mẫu chứng");
    let p_res_lbl = find_p("Kết quả:");
    let p_concl = find_p("Kết luận:");
    let p_sign = find_p("Người xem xét");

    let mut new_body = String::new();
    if records.is_empty() {
        new_body.push_str(&clone_paragraph_with_text(
            p_title,
            "PHIẾU ĐÁNH GIÁ KẾT QUẢ NỘI KIỂM ĐỊNH TÍNH",
            false,
        ));
        new_body.push_str(&clone_paragraph_with_text(
            p_date,
            &format!("Đơn vị: {} — {}", tenant.organization_name, tenant.lab_name),
            false,
        ));
        new_body.push_str(&clone_paragraph_with_text(
            p_reagent,
            "Không có phiếu đánh giá nội kiểm định tính trong khoảng thời gian đã chọn.",
            false,
        ));
    } else {
        for (rec_idx, rec) in records.iter().enumerate() {
            if rec_idx > 0 {
                new_body.push_str(docx_page_break());
            }
            let readings = readings_by_rec
                .get(&rec.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let neg_codes: Vec<&str> = readings
                .iter()
                .filter(|r| r.control_type == "NEGATIVE" && !r.control_code.trim().is_empty())
                .map(|r| r.control_code.as_str())
                .collect();
            let pos_codes: Vec<&str> = readings
                .iter()
                .filter(|r| r.control_type == "POSITIVE" && !r.control_code.trim().is_empty())
                .map(|r| r.control_code.as_str())
                .collect();
            let neg_code_str = if neg_codes.is_empty() {
                rec.negative_control_code
                    .as_deref()
                    .and_then(non_empty_trimmed)
                    .unwrap_or("—")
                    .to_owned()
            } else {
                neg_codes.join(", ")
            };
            let pos_code_str = if pos_codes.is_empty() {
                rec.positive_control_code
                    .as_deref()
                    .and_then(non_empty_trimmed)
                    .unwrap_or("—")
                    .to_owned()
            } else {
                pos_codes.join(", ")
            };
            let title_suffix = rec
                .test_display
                .as_deref()
                .and_then(non_empty_trimmed)
                .unwrap_or(&rec.record_code);
            let hsd_str = format_vn_date(rec.reagent_expiry_date);
            let source_txt = non_empty_trimmed(&rec.control_source)
                .unwrap_or("mẫu chuẩn kiểm tra chất lượng đã được xác nhận");

            new_body.push_str(&clone_paragraph_with_text(
                p_title,
                &format!("PHIẾU ĐÁNH GIÁ KẾT QUẢ NỘI KIỂM ĐỊNH TÍNH {title_suffix}"),
                false,
            ));
            new_body.push_str(&clone_paragraph_with_text(
                p_date,
                &format!("Ngày thực hiện: {}", format_vn_date(rec.performed_date)),
                false,
            ));
            new_body.push_str(&clone_paragraph_with_text(
                p_reagent,
                &format!("Tên sinh phẩm: {}", rec.reagent_name),
                false,
            ));
            new_body.push_str(&clone_paragraph_with_text(
                p_lot,
                &format!("Lot: {}", rec.reagent_lot),
                false,
            ));
            new_body.push_str(&clone_paragraph_with_text(
                p_hsd,
                &format!("HSD: {hsd_str}"),
                false,
            ));
            // Zero-PII tuyệt đối: thay câu mẫu gốc bằng nguồn mẫu chuẩn / ngoại kiểm không PII
            new_body.push_str(&clone_paragraph_with_text(
                p_source,
                &format!(
                    "Mẫu sử dụng để làm nội kiểm là mẫu chuẩn kiểm soát chất lượng ({source_txt}). Gồm 2 mẫu chứng Âm và chứng Dương."
                ),
                false,
            ));
            new_body.push_str(&clone_paragraph_with_text(
                p_codes,
                &format!(
                    "Mã số mẫu chứng Âm: {neg_code_str}          Mã số mẫu chứng Dương: {pos_code_str}"
                ),
                false,
            ));
            new_body.push_str(&clone_paragraph_with_text(p_res_lbl, "Kết quả:", false));

            let mut tbl_rows = vec![tpl_hdr_row.to_owned()];
            if readings.is_empty() {
                for fallback_lbl in ["Chứng Âm", "Chứng Dương"] {
                    let cells = vec![
                        clone_cell_with_text(
                            &tpl_dat_row[tpl_dat_cells[0].0..tpl_dat_cells[0].1],
                            fallback_lbl,
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &tpl_dat_row[tpl_dat_cells[1].0..tpl_dat_cells[1].1],
                            "—",
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &tpl_dat_row[tpl_dat_cells[2].0..tpl_dat_cells[2].1],
                            "—",
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &tpl_dat_row[tpl_dat_cells[3].0..tpl_dat_cells[3].1],
                            "—",
                            None,
                            None,
                            None,
                        ),
                    ];
                    tbl_rows.push(clone_row_with_cells(tpl_dat_row, &cells));
                }
            } else {
                for rd in readings {
                    let ctrl_lbl = if rd.control_code.trim().is_empty() {
                        translate_control_type(&rd.control_type).to_owned()
                    } else {
                        format!(
                            "{} ({})",
                            translate_control_type(&rd.control_type),
                            rd.control_code
                        )
                    };
                    let res_str = if rd.is_pass {
                        format!("{} — Đạt", rd.observed_result)
                    } else {
                        format!("{} — Không đạt", rd.observed_result)
                    };
                    let cells = vec![
                        clone_cell_with_text(
                            &tpl_dat_row[tpl_dat_cells[0].0..tpl_dat_cells[0].1],
                            &ctrl_lbl,
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &tpl_dat_row[tpl_dat_cells[1].0..tpl_dat_cells[1].1],
                            &rd.control_line_c,
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &tpl_dat_row[tpl_dat_cells[2].0..tpl_dat_cells[2].1],
                            &rd.test_line_t,
                            None,
                            None,
                            None,
                        ),
                        clone_cell_with_text(
                            &tpl_dat_row[tpl_dat_cells[3].0..tpl_dat_cells[3].1],
                            &res_str,
                            None,
                            None,
                            None,
                        ),
                    ];
                    tbl_rows.push(clone_row_with_cells(tpl_dat_row, &cells));
                }
            }
            new_body.push_str(&rebuild_table_from_template(tpl_tbl, None, &tbl_rows)?);

            let extra_note = rec
                .review_note
                .as_deref()
                .and_then(non_empty_trimmed)
                .or_else(|| rec.notes.as_deref().and_then(non_empty_trimmed));
            let conclusion_text = match extra_note {
                Some(note) => format!(
                    "Kết luận: {} ({}) — {note}",
                    translate_conclusion(&rec.conclusion),
                    translate_approval(&rec.approval_status)
                ),
                None => format!(
                    "Kết luận: {} ({})",
                    translate_conclusion(&rec.conclusion),
                    translate_approval(&rec.approval_status)
                ),
            };
            new_body.push_str(&clone_paragraph_with_text(p_concl, &conclusion_text, false));
            new_body.push_str(p_sign);
            let reviewer_name = if rec.reviewer.is_empty() {
                "—"
            } else {
                rec.reviewer.as_str()
            };
            let performer_name = if rec.performer.is_empty() {
                "—"
            } else {
                rec.performer.as_str()
            };
            new_body.push_str(&clone_paragraph_with_text(
                p_concl,
                &format!(
                    "          {reviewer_name}                                              {performer_name}"
                ),
                false,
            ));
        }
    }

    let final_doc = format!("{doc_prefix}{new_body}{doc_suffix}");
    tpl.set_utf8("word/document.xml", final_doc);
    let bytes = tpl.into_zip_bytes()?;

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
    let Some(raw_id) = id_docx.strip_suffix(".docx") else {
        return Err(ApiError::not_found(
            "Đường dẫn phiếu tách chiết phải kết thúc bằng .docx.",
        ));
    };
    let batch_id = Uuid::parse_str(raw_id)
        .map_err(|_| ApiError::validation("Mã đợt tách chiết không phải UUID hợp lệ."))?;
    let mut tx = begin_read(&state, &ctx).await?;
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

    let mut tpl = ZipTemplate::from_bytes(TPL_P4B_ALIQUOT)?;
    let orig_doc_xml = tpl.get_utf8("word/document.xml")?;
    let (doc_prefix, orig_body, doc_suffix) = extract_body_parts(&orig_doc_xml)?;

    let orig_ps = split_direct_children_spans(orig_body, "w:p");
    let (tbl1_s, tbl1_e) =
        find_nth_element_span(orig_body, "w:tbl", 0).ok_or_else(ApiError::internal)?;
    let (tbl2_s, tbl2_e) =
        find_nth_element_span(orig_body, "w:tbl", 1).ok_or_else(ApiError::internal)?;
    let tpl_tbl1 = &orig_body[tbl1_s..tbl1_e];
    let tpl_tbl2 = &orig_body[tbl2_s..tbl2_e];

    struct CompItem {
        eqa_sample_code: String,
        provider_result: String,
        retest_result: String,
        is_concordant: bool,
    }
    let mut comp_items = Vec::with_capacity(comp_rows.len());
    for row in comp_rows {
        comp_items.push(CompItem {
            eqa_sample_code: row.try_get("eqa_sample_code").map_err(database_error)?,
            provider_result: row.try_get("provider_result").map_err(database_error)?,
            retest_result: row.try_get("retest_result").map_err(database_error)?,
            is_concordant: row.try_get("is_concordant").map_err(database_error)?,
        });
    }
    let mut pos_tubes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut neg_tubes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in tube_rows {
        let sample_code: String = row.try_get("eqa_sample_code").map_err(database_error)?;
        let ctrl_type: String = row.try_get("control_type").map_err(database_error)?;
        let tube_code: String = row.try_get("tube_code").map_err(database_error)?;
        if ctrl_type == "POSITIVE" {
            pos_tubes.entry(sample_code).or_default().push(tube_code);
        } else {
            neg_tubes.entry(sample_code).or_default().push(tube_code);
        }
    }

    let round_display = if eqa_round_code == "—" {
        batch_code.as_str()
    } else {
        eqa_round_code.as_str()
    };
    let result_date_display = eqa_result_date
        .map(format_vn_date)
        .unwrap_or_else(|| "—".to_owned());
    let rpm_str = centrifuge_rpm
        .map(|v| v.to_string())
        .unwrap_or_else(|| "3000".to_owned());
    let min_str = centrifuge_minutes
        .map(format_compact_num)
        .unwrap_or_else(|| "10".to_owned());
    let vol_str = aliquot_volume_ul
        .map(format_compact_num)
        .unwrap_or_else(|| "150".to_owned());
    let temp_str = storage_temp_c
        .map(format_compact_num)
        .unwrap_or_else(|| "-20".to_owned());

    // Xây dựng [TBL #1]: đối chiếu kết quả nhà cung cấp EQA & thử lại bằng sinh phẩm tại khoa
    let build_tbl1 = || -> Result<String, ApiError> {
        let rows = split_direct_children_spans(tpl_tbl1, "w:tr");
        let hdr_row = rows
            .first()
            .map(|&(a, b)| &tpl_tbl1[a..b])
            .ok_or_else(ApiError::internal)?;
        let dat_row = rows
            .get(1)
            .map(|&(a, b)| &tpl_tbl1[a..b])
            .ok_or_else(ApiError::internal)?;
        let hdr_cells = split_direct_children_spans(hdr_row, "w:tc");
        let dat_cells = split_direct_children_spans(dat_row, "w:tc");
        if hdr_cells.len() < 3 || dat_cells.len() < 3 {
            return Err(ApiError::internal());
        }
        let lot_suffix = match (
            retest_reagent_lot.as_deref().and_then(non_empty_trimmed),
            retest_reagent_expiry,
        ) {
            (Some(l), Some(e)) => format!(" (Lot: {l}, HSD: {})", format_vn_date(e)),
            (Some(l), None) => format!(" (Lot: {l})"),
            _ => String::new(),
        };
        let new_hdr_cells = vec![
            clone_cell_with_text(
                &hdr_row[hdr_cells[0].0..hdr_cells[0].1],
                "Mã số",
                Some(true),
                None,
                None,
            ),
            clone_cell_with_text(
                &hdr_row[hdr_cells[1].0..hdr_cells[1].1],
                &format!("KẾT QUẢ {}", eqa_provider.to_uppercase()),
                Some(true),
                None,
                None,
            ),
            clone_cell_with_text(
                &hdr_row[hdr_cells[2].0..hdr_cells[2].1],
                &format!("THỬ LẠI / Sinh phẩm: {retest_reagent_name}{lot_suffix}"),
                Some(true),
                None,
                None,
            ),
        ];
        let mut out_rows = vec![clone_row_with_cells(hdr_row, &new_hdr_cells)];
        if comp_items.is_empty() {
            let empty_cells = vec![
                clone_cell_with_text(
                    &dat_row[dat_cells[0].0..dat_cells[0].1],
                    "—",
                    None,
                    None,
                    None,
                ),
                clone_cell_with_text(
                    &dat_row[dat_cells[1].0..dat_cells[1].1],
                    "Chưa có mẫu nguồn",
                    None,
                    None,
                    None,
                ),
                clone_cell_with_text(
                    &dat_row[dat_cells[2].0..dat_cells[2].1],
                    "—",
                    None,
                    None,
                    None,
                ),
            ];
            out_rows.push(clone_row_with_cells(dat_row, &empty_cells));
        } else {
            for s in &comp_items {
                let retest_txt = if s.is_concordant {
                    format!("{} (Tương đồng)", s.retest_result)
                } else {
                    format!("{} (Không tương đồng)", s.retest_result)
                };
                let cells = vec![
                    clone_cell_with_text(
                        &dat_row[dat_cells[0].0..dat_cells[0].1],
                        &s.eqa_sample_code,
                        None,
                        None,
                        None,
                    ),
                    clone_cell_with_text(
                        &dat_row[dat_cells[1].0..dat_cells[1].1],
                        &s.provider_result,
                        None,
                        None,
                        None,
                    ),
                    clone_cell_with_text(
                        &dat_row[dat_cells[2].0..dat_cells[2].1],
                        &retest_txt,
                        None,
                        None,
                        None,
                    ),
                ];
                out_rows.push(clone_row_with_cells(dat_row, &cells));
            }
        }
        rebuild_table_from_template(tpl_tbl1, None, &out_rows)
    };

    // Xây dựng [TBL #2]: danh sách ống tách chiết gộp dọc `<w:vMerge>` theo Chứng dương / Chứng âm
    let build_tbl2 = || -> Result<String, ApiError> {
        let rows = split_direct_children_spans(tpl_tbl2, "w:tr");
        let hdr_row = rows
            .first()
            .map(|&(a, b)| &tpl_tbl2[a..b])
            .ok_or_else(ApiError::internal)?;
        let dat_row = rows
            .get(1)
            .map(|&(a, b)| &tpl_tbl2[a..b])
            .ok_or_else(ApiError::internal)?;
        let dat_cells = split_direct_children_spans(dat_row, "w:tc");
        if dat_cells.len() < 3 {
            return Err(ApiError::internal());
        }
        let mut out_rows = vec![hdr_row.to_owned()];

        let mut push_group = |role_label: &str, group: &BTreeMap<String, Vec<String>>| {
            for (idx, (sample_code, tubes)) in group.iter().enumerate() {
                let vm = if idx == 0 {
                    VerticalMerge::Restart
                } else {
                    VerticalMerge::Continue
                };
                let lbl = if idx == 0 { role_label } else { "" };
                let tubes_list = tubes.join("   ");
                let cells = vec![
                    clone_cell_with_text(
                        &dat_row[dat_cells[0].0..dat_cells[0].1],
                        lbl,
                        Some(idx == 0),
                        None,
                        Some(vm),
                    ),
                    clone_cell_with_text(
                        &dat_row[dat_cells[1].0..dat_cells[1].1],
                        sample_code,
                        None,
                        None,
                        None,
                    ),
                    clone_cell_with_text(
                        &dat_row[dat_cells[2].0..dat_cells[2].1],
                        &tubes_list,
                        None,
                        None,
                        None,
                    ),
                ];
                out_rows.push(clone_row_with_cells(dat_row, &cells));
            }
        };

        if pos_tubes.is_empty() && neg_tubes.is_empty() {
            let empty_cells = vec![
                clone_cell_with_text(
                    &dat_row[dat_cells[0].0..dat_cells[0].1],
                    "—",
                    None,
                    None,
                    None,
                ),
                clone_cell_with_text(
                    &dat_row[dat_cells[1].0..dat_cells[1].1],
                    "—",
                    None,
                    None,
                    None,
                ),
                clone_cell_with_text(
                    &dat_row[dat_cells[2].0..dat_cells[2].1],
                    "Chưa có ống tách chiết",
                    None,
                    None,
                    None,
                ),
            ];
            out_rows.push(clone_row_with_cells(dat_row, &empty_cells));
        } else {
            push_group("Chứng dương", &pos_tubes);
            push_group("Chứng âm", &neg_tubes);
        }

        rebuild_table_from_template(tpl_tbl2, None, &out_rows)
    };

    let mut new_body = String::new();
    let mut inserted_tbl1 = false;
    let mut inserted_tbl2 = false;

    for &(ps, pe) in &orig_ps {
        if !inserted_tbl1 && ps > tbl1_s {
            new_body.push_str(&build_tbl1()?);
            inserted_tbl1 = true;
        }
        if !inserted_tbl2 && ps > tbl2_s {
            new_body.push_str(&build_tbl2()?);
            inserted_tbl2 = true;
        }
        if (ps >= tbl1_s && pe <= tbl1_e) || (ps >= tbl2_s && pe <= tbl2_e) {
            continue;
        }

        let p_xml = &orig_body[ps..pe];
        let p_vis = xml_visible_text(p_xml);
        if p_vis.contains("Mã ngoại kiểm:") {
            let extra = match (equipment_name.as_deref(), test_display.as_deref()) {
                (Some(eq), Some(td)) => format!(" ({department} · {eq} · {td})"),
                _ => format!(" ({department})"),
            };
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!(
                    "Mã ngoại kiểm / đợt: {round_display} · Nguồn: {} ({eqa_provider}){extra}",
                    translate_source_type(&source_type)
                ),
                false,
            ));
        } else if p_vis.contains("Ngày trả kết quả") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("Ngày trả kết quả: {result_date_display}"),
                false,
            ));
        } else if p_vis.contains("Ngày tách chiết:") {
            let exp_txt = expiry_date
                .map(|d| format!(" · HSD lưu mẫu: {}", format_vn_date(d)))
                .unwrap_or_default();
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("Ngày tách chiết: {}{exp_txt}", format_vn_date(aliquot_date)),
                false,
            ));
        } else if p_vis.contains("Người thực hiện:") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("Người thực hiện: {performer}"),
                false,
            ));
        } else if p_vis.contains("Ly tâm mẫu ngoại kiểm") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("Ly tâm mẫu ngoại kiểm {rpm_str} vòng/phút trong {min_str} phút."),
                false,
            ));
        } else if p_vis.contains("Chiết") && p_vis.contains("huyết thanh") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("Chiết {vol_str} µL huyết thanh ngoại kiểm vào eppendorf tương ứng."),
                false,
            ));
        } else if p_vis.contains("nhiệt độ thấp hơn") {
            let note_suffix = process_notes
                .as_deref()
                .and_then(non_empty_trimmed)
                .map(|n| format!(" ({n})"))
                .unwrap_or_default();
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!("Lưu mẫu nội kiểm ở nhiệt độ thấp hơn {temp_str} °C.{note_suffix}"),
                false,
            ));
        } else if p_vis.contains("tháng") && p_vis.contains("năm") {
            new_body.push_str(&clone_paragraph_with_text(
                p_xml,
                &format!(
                    "Ngày {:02} tháng {:02} năm {:04} ({})",
                    aliquot_date.day(),
                    aliquot_date.month(),
                    aliquot_date.year(),
                    tenant.lab_name
                ),
                false,
            ));
        } else {
            // Giữ nguyên 100% các dòng hướng dẫn, tiêu đề, chữ ký gốc của phôi `phiêu tách chiêt.docx`
            new_body.push_str(p_xml);
        }
    }
    if !inserted_tbl1 {
        new_body.push_str(&build_tbl1()?);
    }
    if !inserted_tbl2 {
        new_body.push_str(&build_tbl2()?);
    }

    let final_doc = format!("{doc_prefix}{new_body}{doc_suffix}");
    tpl.set_utf8("word/document.xml", final_doc);
    let bytes = tpl.into_zip_bytes()?;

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

    #[test]
    fn classify_error_type_maps_westgard_rules_correctly() {
        assert_eq!(
            classify_error_type("REJECT", &["1-3s".to_owned()]),
            "Sai số ngẫu nhiên"
        );
        assert_eq!(
            classify_error_type("REJECT", &["2-2s".to_owned()]),
            "Sai số hệ thống"
        );
        assert_eq!(
            classify_error_type("REJECT", &["1-3s".to_owned(), "4-1s".to_owned()]),
            "Sai số ngẫu nhiên & hệ thống"
        );
        assert_eq!(
            classify_error_type("WARNING", &["1-2s".to_owned()]),
            "Cảnh báo (1-2s)"
        );
        assert_eq!(classify_error_type("FAIL", &[]), "Định tính không đạt");
    }

    #[test]
    fn daily_ledger_doc_code_matches_raw_templates() {
        assert_eq!(daily_ledger_doc_code(None), "XN.QTQL.029-BM.01");
        assert_eq!(
            daily_ledger_doc_code(Some("Huyết học")),
            "XN.QTQL.029-BM.02"
        );
        assert_eq!(
            daily_ledger_doc_code(Some("Điện giải Ion")),
            "XN.QTQL.029-BM.03"
        );
        assert_eq!(daily_ledger_doc_code(Some("HbA1c")), "XN.QTQL.029-BM.05");
    }

    #[test]
    fn select_daily_ledger_template_covers_all_six_departments() {
        assert_eq!(
            select_daily_ledger_template(None).len(),
            TPL_P1_SINH_HOA.len()
        );
        assert_eq!(
            select_daily_ledger_template(Some("Huyết học")).len(),
            TPL_P1_HUYET_HOC.len()
        );
        assert_eq!(
            select_daily_ledger_template(Some("Điện giải Ion")).len(),
            TPL_P1_ION.len()
        );
        assert_eq!(
            select_daily_ledger_template(Some("Miễn dịch")).len(),
            TPL_P1_MIEN_DICH.len()
        );
        assert_eq!(
            select_daily_ledger_template(Some("Cồn / Ethanol")).len(),
            TPL_P1_CON.len()
        );
        assert_eq!(
            select_daily_ledger_template(Some("HbA1c")).len(),
            TPL_P1_HBA1C.len()
        );
        assert_eq!(
            select_daily_ledger_template(Some("Control Panel")).len(),
            TPL_P1_SINH_HOA.len()
        );
    }

    #[test]
    fn package_nonconforming_xlsx_handles_zero_and_over_eight_rows_merges() {
        let tenant = TenantMeta {
            organization_name: "Khoa Xét nghiệm".to_owned(),
            lab_name: "Phòng XN Trung tâm".to_owned(),
        };
        let d = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();

        // 0 dòng -> gộp A6:J6 thông báo trống, chữ ký ở hàng 15..16, dimension A1:M16
        let bytes_empty = package_nonconforming_xlsx(&tenant, d, d, None, &[]).unwrap();
        let tpl_empty = ZipTemplate::from_bytes(&bytes_empty).unwrap();
        let s_empty = tpl_empty.get_utf8("xl/worksheets/sheet2.xml").unwrap();
        let ss_empty = tpl_empty.get_utf8("xl/sharedStrings.xml").unwrap();
        assert!(ss_empty.contains("Khoa Xét nghiệm"));
        assert!(ss_empty.contains("Phòng XN Trung tâm"));
        assert!(s_empty.contains("<dimension ref=\"A1:M16\"/>"));
        assert!(s_empty.contains("<mergeCell ref=\"A6:J6\"/>"));
        assert!(s_empty.contains("<mergeCell ref=\"A15:D15\"/>"));
        assert!(s_empty.contains("<selection pane=\"bottomLeft\""));

        // 10 dòng (> 8 dòng mẫu) -> dữ liệu hàng 6..15, chữ ký dịch xuống 17..18, dimension A1:M18
        let many: Vec<NonconformingRow> = (0..10)
            .map(|i| NonconformingRow {
                sort_ts: Utc::now(),
                run_date_display: "10/12/2026".to_owned(),
                equipment_display: "AU680".to_owned(),
                test_display: format!("GLU-{i}"),
                lot_display: "LOT-1".to_owned(),
                level_display: "Mức 1".to_owned(),
                status: "REJECT".to_owned(),
                value_display: "6.40".to_owned(),
                mean_sd_display: "5.50 ± 0.25".to_owned(),
                z_score: Some(3.6),
                rules_display: "1-3s".to_owned(),
                error_type_display: "Sai số ngẫu nhiên".to_owned(),
                capa_code: format!("CAPA-{i}"),
                root_cause_action: "Hiệu chuẩn lại".to_owned(),
                rerun_display: "5.52 (Đạt)".to_owned(),
                performer: "KTV A".to_owned(),
                approver: "QA B".to_owned(),
            })
            .collect();
        let bytes_many = package_nonconforming_xlsx(&tenant, d, d, Some("AU680"), &many).unwrap();
        let tpl_many = ZipTemplate::from_bytes(&bytes_many).unwrap();
        let s_many = tpl_many.get_utf8("xl/worksheets/sheet2.xml").unwrap();
        assert!(s_many.contains("<dimension ref=\"A1:M18\"/>"));
        assert!(s_many.contains("<mergeCell ref=\"A17:D17\"/>"));
        assert!(s_many.contains("<mergeCell ref=\"G18:J18\"/>"));
        assert!(!s_many.contains("<mergeCell ref=\"A6:J6\"/>"));
    }

    #[test]
    fn all_ten_embedded_raw_templates_decompress_with_valid_crc32() {
        let templates: [(&str, &[u8]); 10] = [
            ("PHIEU THEO DOI QC SINH HOA.docx", TPL_P1_SINH_HOA),
            ("PHIEU THEO DOI QC huyet hoc.docx", TPL_P1_HUYET_HOC),
            ("PHIEU THEO DOI QC Ion.docx", TPL_P1_ION),
            ("PHIEU THEO DOI QC MIỄN DỊCH.docx", TPL_P1_MIEN_DICH),
            ("PHIEU THEO DOI QC CỒN.docx", TPL_P1_CON),
            ("PHIEU THEO DOI QC HbA1c.docx", TPL_P1_HBA1C),
            (
                "BANG GHI NHAN NỘI KIỂM KHÔNG ĐẠT.xlsx",
                TPL_P2_NONCONFORMING,
            ),
            (
                "kê hoạch triển khai thực hiện nội kiểm.docx",
                TPL_P3_ANNUAL_PLAN,
            ),
            (
                "PHIEU DANH GIA KQ NOI KIEM ĐỊNH TÍNH.docx",
                TPL_P4A_QUALITATIVE,
            ),
            ("phiêu tách chiêt.docx", TPL_P4B_ALIQUOT),
        ];
        for (name, bytes) in templates {
            let tpl = ZipTemplate::from_bytes(bytes)
                .unwrap_or_else(|_| panic!("Giải nén phôi gốc {name} thất bại"));
            assert!(!tpl.entries.is_empty(), "Phôi {name} không có entry nào");
            if name.ends_with(".docx") {
                let doc = tpl
                    .get_utf8("word/document.xml")
                    .expect("word/document.xml");
                assert!(doc.contains("<w:body"), "Thiếu <w:body trong {name}");
            } else {
                let sheet = tpl
                    .get_utf8("xl/worksheets/sheet2.xml")
                    .expect("xl/worksheets/sheet2.xml");
                assert!(
                    sheet.contains("<sheetData>"),
                    "Thiếu <sheetData> trong {name}"
                );
            }
        }
    }
}
