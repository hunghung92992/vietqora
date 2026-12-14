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
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && !matches!(c, '\n' | '\r' | '\t') => {}
            c => out.push(c),
        }
    }
    out
}
pub fn p(text: &str, bold: bool) -> String {
    let rpr = if bold { "<w:rPr><w:b/></w:rPr>" } else { "" };
    format!(
        "<w:p><w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        xml(text)
    )
}
fn cell(text: &str) -> String {
    format!(
        "<w:tc><w:tcPr><w:tcW w:w=\"1800\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
        p(text, false)
    )
}
pub fn table(rows: &[Vec<String>]) -> String {
    let cols = rows.first().map_or(1, Vec::len);
    let grid = (0..cols)
        .map(|_| "<w:gridCol w:w=\"1800\"/>")
        .collect::<String>();
    let body = rows
        .iter()
        .map(|r| {
            format!(
                "<w:tr>{}</w:tr>",
                r.iter().map(|v| cell(v)).collect::<String>()
            )
        })
        .collect::<String>();
    format!(
        "<w:tbl><w:tblPr><w:tblBorders><w:top w:val=\"single\"/><w:left w:val=\"single\"/><w:bottom w:val=\"single\"/><w:right w:val=\"single\"/><w:insideH w:val=\"single\"/><w:insideV w:val=\"single\"/></w:tblBorders></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{body}</w:tbl>"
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
    for (name, text) in entries {
        let data = text.into_bytes();
        let off = u32::try_from(out.len()).map_err(|_| ApiError::internal())?;
        let n = name.as_bytes();
        let sz = u32::try_from(data.len()).map_err(|_| ApiError::internal())?;
        let c = crc(&data);
        let nl = u16::try_from(n.len()).map_err(|_| ApiError::internal())?;
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0x800u16.to_le_bytes());
        out.extend_from_slice(&[0; 6]);
        out.extend_from_slice(&c.to_le_bytes());
        out.extend_from_slice(&sz.to_le_bytes());
        out.extend_from_slice(&sz.to_le_bytes());
        out.extend_from_slice(&nl.to_le_bytes());
        out.extend_from_slice(&[0; 2]);
        out.extend_from_slice(n);
        out.extend_from_slice(&data);
        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x800u16.to_le_bytes());
        central.extend_from_slice(&[0; 4]);
        central.extend_from_slice(&c.to_le_bytes());
        central.extend_from_slice(&sz.to_le_bytes());
        central.extend_from_slice(&sz.to_le_bytes());
        central.extend_from_slice(&nl.to_le_bytes());
        central.extend_from_slice(&[0; 6]);
        central.extend_from_slice(&[0; 2]);
        central.extend_from_slice(&[0; 2]);
        central.extend_from_slice(&[0; 4]);
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(n);
    }
    let co = u32::try_from(out.len()).map_err(|_| ApiError::internal())?;
    let cs = u32::try_from(central.len()).map_err(|_| ApiError::internal())?;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cs.to_le_bytes());
    out.extend_from_slice(&co.to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    Ok(out)
}
pub fn doc(body: String) -> Result<Vec<u8>, ApiError> {
    let main = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="900" w:right="900" w:bottom="900" w:left="900"/><w:footerReference w:type="default" r:id="rIdFooter"/></w:sectPr></w:body></w:document>"#
    );
    let footer=r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:r><w:t>VIETQORA · Phiên bản kiểm soát · Trang </w:t></w:r><w:fldSimple w:instr="PAGE"><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:ftr>"#.to_owned();
    zip(vec![("[Content_Types].xml",r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/></Types>"#.to_owned()),("_rels/.rels",r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_owned()),("word/document.xml",main),("word/footer1.xml",footer),("word/_rels/document.xml.rels",r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdFooter" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/></Relationships>"#.to_owned()),("word/styles.xml",r#"<?xml version="1.0" encoding="UTF-8"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/><w:lang w:val="vi-VN"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#.to_owned())])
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
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xml_safe() {
        assert_eq!(xml("Đạt & <đúng>\u{0b}"), "Đạt &amp; &lt;đúng&gt;");
    }
    #[test]
    fn zip_ooxml() {
        let b = doc(p("Tiếng Việt", true)).expect("test docx");
        assert!(b.windows(4).any(|w| w == b"PK\x03\x04"));
        assert!(b.windows(19).any(|w| w == b"[Content_Types].xml"));
    }
}
