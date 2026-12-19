use crate::{
    ReportError,
    sop_docx_extract::{ExtractedBlock, ExtractedPage},
    zip_inflate::inflate_raw,
};

const MAX_INPUT: usize = 10 * 1024 * 1024;
const MAX_OUTPUT: usize = 4 * 1024 * 1024;

pub fn extract_pdf_pages(bytes: &[u8]) -> Result<Vec<ExtractedPage>, ReportError> {
    if bytes.len() > MAX_INPUT {
        return Err(ReportError::ZipBombLimitExceeded);
    }
    if !bytes.starts_with(b"%PDF-") {
        return Err(ReportError::InvalidInput("PDF header missing".to_owned()));
    }
    let mut pages = Vec::new();
    let mut output_used = 0usize;
    let mut cursor = 0;
    while let Some(relative) = bytes[cursor..].windows(6).position(|w| w == b"stream") {
        let stream_keyword = cursor + relative;
        let stream_start = stream_keyword + 6;
        let data_start = if bytes.get(stream_start..stream_start + 2) == Some(b"\r\n") {
            stream_start + 2
        } else if bytes.get(stream_start..stream_start + 1) == Some(b"\n") {
            stream_start + 1
        } else {
            stream_start
        };
        let Some(end_relative) = bytes[data_start..]
            .windows(9)
            .position(|w| w == b"endstream")
        else {
            return Err(ReportError::InvalidInput(
                "unterminated PDF stream".to_owned(),
            ));
        };
        let data_end = data_start + end_relative;
        let dictionary_start = bytes[..stream_keyword]
            .iter()
            .rposition(|b| *b == b'<')
            .unwrap_or(0);
        let dictionary = &bytes[dictionary_start..stream_keyword];
        let raw = &bytes[data_start..data_end];
        let decoded = if dictionary.windows(12).any(|w| w == b"/FlateDecode") {
            if raw.len() < 2 || (u16::from(raw[0]) << 8 | u16::from(raw[1])) % 31 != 0 {
                return Err(ReportError::InvalidInput(
                    "invalid PDF zlib header".to_owned(),
                ));
            }
            inflate_raw(&raw[2..], MAX_OUTPUT.saturating_sub(output_used))?
        } else {
            if raw.len() > MAX_OUTPUT.saturating_sub(output_used) {
                return Err(ReportError::ZipBombLimitExceeded);
            }
            raw.to_vec()
        };
        output_used = output_used
            .checked_add(decoded.len())
            .ok_or(ReportError::ZipBombLimitExceeded)?;
        let text = extract_text(&decoded)?;
        if !text.is_empty() {
            pages.push(ExtractedPage {
                page_no: pages.len() as u32 + 1,
                blocks: vec![ExtractedBlock {
                    is_heading: false,
                    text,
                }],
            });
        }
        cursor = data_end + 9;
    }
    if pages.is_empty() {
        return Err(ReportError::InvalidInput(
            "PDF contains no text streams".to_owned(),
        ));
    }
    Ok(pages)
}

fn extract_text(data: &[u8]) -> Result<String, ReportError> {
    let Ok(text) = std::str::from_utf8(data) else {
        return Ok(String::new());
    };
    let mut result = String::new();
    let mut scan = 0usize;
    while let Some(rel_begin) = text[scan..].find("BT") {
        let begin = scan + rel_begin + 2;
        let end = text[begin..].find("ET").map_or(text.len(), |at| begin + at);
        let body = &text[begin..end];
        let mut cursor = 0;
        while cursor < body.len() {
            let Some(next) = body[cursor..].find(['(', '<']) else {
                break;
            };
            let start = cursor + next;
            let (value, end_at) = if body.as_bytes()[start] == b'(' {
                literal(&body[start..])?
            } else {
                hex_string(&body[start..])?
            };
            result.push_str(&value);
            result.push(' ');
            cursor = start + end_at;
        }
        scan = (end + 2).min(text.len());
    }
    Ok(result.trim().to_owned())
}

fn literal(input: &str) -> Result<(String, usize), ReportError> {
    let bytes = input.as_bytes();
    let mut depth = 0usize;
    let mut out = Vec::new();
    let mut index = 1;
    while index < bytes.len() {
        match bytes[index] {
            b'(' => {
                depth += 1;
                out.push(b'(');
            }
            b')' if depth == 0 => {
                let text = String::from_utf8(out)
                    .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect());
                return Ok((text, index + 1));
            }
            b')' => {
                depth -= 1;
                out.push(b')');
            }
            b'\\' => {
                index += 1;
                let Some(&escaped) = bytes.get(index) else {
                    return Err(ReportError::InvalidInput("truncated PDF escape".to_owned()));
                };
                match escaped {
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'),
                    b'(' | b')' | b'\\' => out.push(escaped),
                    b'0'..=b'7' => {
                        let mut value = escaped - b'0';
                        for _ in 0..2 {
                            if let Some(next @ b'0'..=b'7') = bytes.get(index + 1).copied() {
                                index += 1;
                                value = value.wrapping_mul(8).wrapping_add(next - b'0');
                            } else {
                                break;
                            }
                        }
                        out.push(value);
                    }
                    _ => out.push(escaped),
                }
            }
            byte => out.push(byte),
        }
        index += 1;
    }
    Err(ReportError::InvalidInput(
        "unterminated PDF literal".to_owned(),
    ))
}

fn hex_string(input: &str) -> Result<(String, usize), ReportError> {
    let end = input
        .find('>')
        .ok_or_else(|| ReportError::InvalidInput("unterminated PDF hex string".to_owned()))?;
    let raw = &input.as_bytes()[1..end];
    let mut bytes = Vec::new();
    let mut index = 0;
    while index < raw.len() {
        let high = hex_digit(raw[index])?;
        let low = raw.get(index + 1).map_or(0, |b| hex_digit(*b).unwrap_or(0));
        bytes.push(high * 16 + low);
        index += 2;
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        let mut units = Vec::new();
        for pair in bytes[2..].chunks(2) {
            if pair.len() == 2 {
                units.push(u16::from_be_bytes([pair[0], pair[1]]));
            }
        }
        return String::from_utf16(&units)
            .map(|v| (v, end + 1))
            .map_err(|_| ReportError::InvalidInput("invalid UTF-16BE PDF text".to_owned()));
    }
    String::from_utf8(bytes)
        .map(|v| (v, end + 1))
        .map_err(|_| ReportError::InvalidInput("invalid PDF hex text".to_owned()))
}

fn hex_digit(byte: u8) -> Result<u8, ReportError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(ReportError::InvalidInput(
            "invalid PDF hex digit".to_owned(),
        )),
    }
}
