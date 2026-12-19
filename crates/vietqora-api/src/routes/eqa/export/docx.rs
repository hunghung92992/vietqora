//! Bộ dựng OOXML/ZIP nhỏ, không phụ thuộc thư viện ngoài.
use axum::{
    body::Body,
    http::{
        Response, StatusCode,
        header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, HeaderValue},
    },
};
use vietqora_domain::ApiError;

pub const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

pub fn xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        let code = c as u32;
        let valid_xml = matches!(code, 0x09 | 0x0A | 0x0D)
            || (0x20..=0xD7FF).contains(&code)
            || (0xE000..=0xFFFD).contains(&code)
            || (0x10000..=0x10FFFF).contains(&code);
        if !valid_xml {
            continue;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}
pub fn p(text: &str, bold: bool) -> String {
    let rpr = if bold { "<w:rPr><w:b/></w:rPr>" } else { "" };
    let mut runs = String::new();
    for (idx, line) in text.split('\n').enumerate() {
        if idx > 0 {
            runs.push_str("<w:r><w:br/></w:r>");
        }
        let clean = line.strip_suffix('\r').unwrap_or(line);
        runs.push_str(&format!(
            "<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
            xml(clean)
        ));
    }
    format!("<w:p>{runs}</w:p>")
}
fn cell(text: &str) -> String {
    format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"1800\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
        p(text, false)
    )
}
pub fn table(rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let grid = (0..cols)
        .map(|_| "<w:gridCol w:w=\"1800\"/>")
        .collect::<String>();
    let body = rows
        .iter()
        .map(|r| {
            let cells = (0..cols)
                .map(|i| cell(r.get(i).map_or("", String::as_str)))
                .collect::<String>();
            format!("<w:tr>{cells}</w:tr>")
        })
        .collect::<String>();
    format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/></w:tblBorders></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{body}</w:tbl>"
    )
}
fn crc(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffff;
    for b in data {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = (c >> 1) ^ ((0xedb8_8320) & (0u32.wrapping_sub(c & 1)));
        }
    }
    !c
}
pub fn zip(entries: Vec<(&str, String)>) -> Result<Vec<u8>, ApiError> {
    let count = u16::try_from(entries.len()).map_err(|_| ApiError::internal())?;
    let mut out = Vec::new();
    let mut central = Vec::new();
    // DOS date/time cố định hợp lệ: 2026-01-01 00:00:00
    let dos_time: u16 = 0;
    let dos_date: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;
    for (name, text) in entries {
        let data = text.into_bytes();
        let off = u32::try_from(out.len()).map_err(|_| ApiError::internal())?;
        let n = name.as_bytes();
        let sz = u32::try_from(data.len()).map_err(|_| ApiError::internal())?;
        let c = crc(&data);
        let nl = u16::try_from(n.len()).map_err(|_| ApiError::internal())?;
        // Local File Header (30 bytes + filename + data)
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0x0800u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&dos_time.to_le_bytes());
        out.extend_from_slice(&dos_date.to_le_bytes());
        out.extend_from_slice(&c.to_le_bytes());
        out.extend_from_slice(&sz.to_le_bytes());
        out.extend_from_slice(&sz.to_le_bytes());
        out.extend_from_slice(&nl.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(n);
        out.extend_from_slice(&data);
        // Central Directory File Header (46 bytes + filename)
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&dos_time.to_le_bytes());
        central.extend_from_slice(&dos_date.to_le_bytes());
        central.extend_from_slice(&c.to_le_bytes());
        central.extend_from_slice(&sz.to_le_bytes());
        central.extend_from_slice(&sz.to_le_bytes());
        central.extend_from_slice(&nl.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(n);
    }
    let co = u32::try_from(out.len()).map_err(|_| ApiError::internal())?;
    let cs = u32::try_from(central.len()).map_err(|_| ApiError::internal())?;
    out.extend_from_slice(&central);
    // End of Central Directory Record (22 bytes)
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cs.to_le_bytes());
    out.extend_from_slice(&co.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    Ok(out)
}
pub fn doc(body: String) -> Result<Vec<u8>, ApiError> {
    let main = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>{body}<w:sectPr><w:footerReference w:type="default" r:id="rIdFooter"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="900" w:right="900" w:bottom="900" w:left="900" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let footer = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:r><w:t xml:space="preserve">VIETQORA · Phiên bản kiểm soát · Trang </w:t></w:r><w:fldSimple w:instr="PAGE"><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:ftr>"#.to_owned();
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/></Types>"#.to_owned();
    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned();
    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rIdFooter" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/></Relationships>"#.to_owned();
    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman" w:cs="Times New Roman"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="vi-VN"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#.to_owned();
    zip(vec![
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", root_rels),
        ("word/document.xml", main),
        ("word/footer1.xml", footer),
        ("word/_rels/document.xml.rels", doc_rels),
        ("word/styles.xml", styles),
    ])
}
pub fn response(name: &str, bytes: Vec<u8>) -> Result<Response<Body>, ApiError> {
    let ascii = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_owned();
    let encoded = name
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.') {
                format!("{}", b as char)
            } else {
                format!("%{b:02X}")
            }
        })
        .collect::<String>();
    let cd = format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}");
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, HeaderValue::from_static(DOCX))
        .header(
            CONTENT_DISPOSITION,
            HeaderValue::from_str(&cd).map_err(|_| ApiError::internal())?,
        )
        .header(CACHE_CONTROL, "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    fn u16_at(b: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([b[i], b[i + 1]])
    }
    fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
    }
    #[allow(clippy::expect_used)]
    fn parse_and_verify_zip(b: &[u8]) -> HashMap<String, String> {
        assert!(b.len() >= 22);
        let eocd = b.len() - 22;
        assert_eq!(&b[eocd..eocd + 4], b"PK\x05\x06");
        let count = u16_at(b, eocd + 10) as usize;
        assert_eq!(u16_at(b, eocd + 8) as usize, count);
        let (cd_size, cd_off) = (u32_at(b, eocd + 12) as usize, u32_at(b, eocd + 16) as usize);
        assert_eq!(cd_off + cd_size, eocd);
        let (mut pos, mut map) = (cd_off, HashMap::new());
        for _ in 0..count {
            assert_eq!(&b[pos..pos + 4], b"PK\x01\x02");
            let (method, dos_date) = (u16_at(b, pos + 10), u16_at(b, pos + 14));
            let (cd_crc, sz) = (u32_at(b, pos + 16), u32_at(b, pos + 20) as usize);
            assert_eq!(
                (method, dos_date, u32_at(b, pos + 24) as usize),
                (0, 0x5C21, sz)
            );
            let (nl, el, cl) = (
                u16_at(b, pos + 28) as usize,
                u16_at(b, pos + 30) as usize,
                u16_at(b, pos + 32) as usize,
            );
            let lfh = u32_at(b, pos + 42) as usize;
            let name = std::str::from_utf8(&b[pos + 46..pos + 46 + nl]).expect("cd utf8");
            pos += 46 + nl + el + cl;
            assert_eq!(&b[lfh..lfh + 4], b"PK\x03\x04");
            assert_eq!(
                (
                    u16_at(b, lfh + 8),
                    u32_at(b, lfh + 14),
                    u32_at(b, lfh + 18) as usize,
                    u32_at(b, lfh + 22) as usize,
                    u16_at(b, lfh + 26) as usize
                ),
                (0, cd_crc, sz, sz, nl)
            );
            assert_eq!(
                std::str::from_utf8(&b[lfh + 30..lfh + 30 + nl]).expect("lfh utf8"),
                name
            );
            let start = lfh + 30 + nl + u16_at(b, lfh + 28) as usize;
            let data = &b[start..start + sz];
            assert_eq!(crc(data), cd_crc);
            map.insert(
                name.to_owned(),
                std::str::from_utf8(data).expect("xml utf8").to_owned(),
            );
        }
        assert_eq!(pos, eocd);
        map
    }
    #[test]
    #[allow(clippy::expect_used)]
    fn xml_and_layout_helpers() {
        assert_eq!(xml("Đạt & <đúng>\u{0b}\u{ffff}"), "Đạt &amp; &lt;đúng&gt;");
        assert!(p("Dòng 1\nDòng 2", true).contains("<w:br/>"));
        assert!(table(&[]).is_empty());
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn zip_ooxml_central_directory_and_schema_order() {
        let mut body = p("Tiếng Việt", true);
        body.push_str(&table(&[
            vec!["STT".into(), "Chỉ tiêu".into()],
            vec!["1".into(), "Glucose".into()],
        ]));
        let entries = parse_and_verify_zip(&doc(body).expect("test docx"));
        for part in [
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/footer1.xml",
            "word/_rels/document.xml.rels",
            "word/styles.xml",
        ] {
            assert!(entries.contains_key(part), "thiếu {part}");
        }
        assert!(entries["[Content_Types].xml"].contains("/word/styles.xml"));
        assert!(entries["word/_rels/document.xml.rels"].contains("Target=\"styles.xml\""));
        assert!(entries["word/styles.xml"].contains("Times New Roman"));
        let doc_xml = &entries["word/document.xml"];
        assert!(doc_xml.find("<w:footerReference").unwrap() < doc_xml.find("<w:pgSz").unwrap());
        assert!(doc_xml.find("<w:pgSz").unwrap() < doc_xml.find("<w:pgMar").unwrap());
    }
}
