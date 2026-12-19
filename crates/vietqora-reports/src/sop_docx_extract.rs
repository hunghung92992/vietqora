use crate::{ReportError, zip_read::read_zip_map};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedPage {
    pub page_no: u32,
    pub blocks: Vec<ExtractedBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedBlock {
    pub is_heading: bool,
    pub text: String,
}

pub fn extract_docx_pages(bytes: &[u8]) -> Result<Vec<ExtractedPage>, ReportError> {
    let files = read_zip_map(bytes)?;
    let xml = files
        .get("word/document.xml")
        .ok_or_else(|| ReportError::InvalidInput("DOCX word/document.xml is missing".to_owned()))?;
    let xml = std::str::from_utf8(xml)
        .map_err(|_| ReportError::InvalidInput("DOCX document is not UTF-8".to_owned()))?;
    reject_unsafe_xml(xml)?;
    let mut pages = vec![ExtractedPage {
        page_no: 1,
        blocks: Vec::new(),
    }];
    for paragraph in paragraphs(xml) {
        let heading = is_heading(paragraph);
        let mut cursor = paragraph;
        loop {
            let break_at = cursor
                .find("<w:br")
                .and_then(|at| cursor[at..].find('>').map(|rel| (at, at + rel + 1)));
            let (part, rest) = match break_at {
                Some((at, end))
                    if cursor[at..end].contains("w:type=\"page\"")
                        || cursor[at..end].contains("w:type='page'") =>
                {
                    (&cursor[..at], &cursor[end..])
                }
                _ => (cursor, ""),
            };
            let text = paragraph_text(part)?;
            if !text.is_empty() {
                if let Some(page) = pages.last_mut() {
                    page.blocks.push(ExtractedBlock {
                        is_heading: heading,
                        text,
                    });
                }
            }
            if rest.is_empty() {
                break;
            }
            let next_no = pages.last().map_or(1, |page| page.page_no + 1);
            pages.push(ExtractedPage {
                page_no: next_no,
                blocks: Vec::new(),
            });
            cursor = rest;
        }
    }
    Ok(pages)
}

fn reject_unsafe_xml(xml: &str) -> Result<(), ReportError> {
    let lower = xml.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        Err(ReportError::UnsafeXml)
    } else {
        Ok(())
    }
}

fn paragraphs(xml: &str) -> Vec<&str> {
    let mut result = Vec::new();
    let mut cursor = 0;
    while let Some(relative) = xml[cursor..].find("<w:p") {
        let start = cursor + relative;
        let boundary = xml.as_bytes().get(start + 4).copied();
        if !matches!(
            boundary,
            Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') | Some(b'>') | Some(b'/')
        ) {
            cursor = start + 4;
            continue;
        }
        let Some(open_end) = xml[start..].find('>') else {
            break;
        };
        let body_start = start + open_end + 1;
        let Some(close) = xml[body_start..].find("</w:p>") else {
            break;
        };
        let end = body_start + close + "</w:p>".len();
        result.push(&xml[start..end]);
        cursor = end;
    }
    result
}

fn is_heading(paragraph: &str) -> bool {
    let lower = paragraph.to_ascii_lowercase();
    if lower.contains("w:pstyle") && lower.contains("heading") {
        return true;
    }
    if !lower.contains("<w:b") {
        return false;
    }
    paragraph_text(paragraph).is_ok_and(|text| text.chars().count() <= 120 && !text.contains('\n'))
}

fn paragraph_text(xml: &str) -> Result<String, ReportError> {
    let mut result = String::new();
    let mut cursor = 0;
    while let Some(relative) = xml[cursor..].find("<w:t") {
        let start = cursor + relative;
        let boundary = xml.as_bytes().get(start + 4).copied();
        if !matches!(
            boundary,
            Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') | Some(b'>') | Some(b'/')
        ) {
            cursor = start + 4;
            continue;
        }
        let Some(open_end) = xml[start..].find('>') else {
            break;
        };
        let body_start = start + open_end + 1;
        let Some(close) = xml[body_start..].find("</w:t>") else {
            return Err(ReportError::InvalidInput(
                "DOCX text run is truncated".to_owned(),
            ));
        };
        result.push_str(&decode_entities(&xml[body_start..body_start + close])?);
        cursor = body_start + close + "</w:t>".len();
    }
    Ok(result)
}

fn decode_entities(input: &str) -> Result<String, ReportError> {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('&') {
        result.push_str(&rest[..start]);
        let end = rest[start..]
            .find(';')
            .ok_or_else(|| ReportError::InvalidInput("unterminated DOCX XML entity".to_owned()))?
            + start;
        let entity = &rest[start + 1..end];
        let ch = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ if entity.starts_with("#x") => char::from_u32(
                u32::from_str_radix(&entity[2..], 16)
                    .map_err(|_| ReportError::InvalidInput("invalid XML entity".to_owned()))?,
            )
            .ok_or_else(|| ReportError::InvalidInput("invalid XML entity".to_owned()))?,
            _ if entity.starts_with('#') => char::from_u32(
                entity[1..]
                    .parse::<u32>()
                    .map_err(|_| ReportError::InvalidInput("invalid XML entity".to_owned()))?,
            )
            .ok_or_else(|| ReportError::InvalidInput("invalid XML entity".to_owned()))?,
            _ => return Err(ReportError::InvalidInput("unknown XML entity".to_owned())),
        };
        result.push(ch);
        rest = &rest[end + 1..];
    }
    result.push_str(rest);
    Ok(result)
}
