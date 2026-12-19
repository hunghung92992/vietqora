use crate::{ReportError, sop_docx_extract::ExtractedPage};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SopChunkOptions {
    pub max_chars: usize,
    pub overlap_chars: usize,
}
impl Default for SopChunkOptions {
    fn default() -> Self {
        Self {
            max_chars: 1600,
            overlap_chars: 200,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SopChunk {
    pub chunk_index: u32,
    pub section_label: Option<String>,
    pub page_no: u32,
    pub content: String,
    pub source_sha256: String,
    pub redaction_count: usize,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RrfScore {
    pub id: String,
    pub score: f64,
}

pub fn redact_sop_pii(text: &str) -> (String, usize) {
    let mut output = String::new();
    let mut count = 0;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.starts_with("PID|") || line.starts_with("P|") {
            output.push_str("[REDACTED]");
            count += 1;
            output.push('\n');
            continue;
        }
        let mut current = line.to_owned();
        let mut email_spans = find_email_spans(&current);
        email_spans.reverse();
        for (start, end) in email_spans {
            current.replace_range(start..end, "[REDACTED]");
            count += 1;
        }
        if let Some(at) = current.find("PID|") {
            current.replace_range(at..current.len(), "[REDACTED]");
            count += 1;
        }
        let mut spans = digit_spans(&current);
        spans.reverse();
        for (start, end) in spans {
            let digits = current[start..end]
                .bytes()
                .filter(u8::is_ascii_digit)
                .count();
            if digits == 12 || is_phone(&current[start..end]) {
                current.replace_range(start..end, "[REDACTED]");
                count += 1;
            }
        }
        for label in ["Họ tên bệnh nhân:", "Bệnh nhân:"] {
            if let Some(at) = current.find(label) {
                let end = current[at..]
                    .find([';', ','])
                    .map_or(current.len(), |n| at + n);
                current.replace_range(at..end, "[REDACTED]");
                count += 1;
            }
        }
        output.push_str(&current);
        if lines.clone().next().is_some() {
            output.push('\n');
        }
    }
    (output, count)
}

pub fn chunk_sop_pages(
    pages: &[ExtractedPage],
    source_bytes: &[u8],
    opts: SopChunkOptions,
) -> Result<Vec<SopChunk>, ReportError> {
    if opts.max_chars == 0 || opts.overlap_chars >= opts.max_chars {
        return Err(ReportError::InvalidInput(
            "invalid SOP chunk options".to_owned(),
        ));
    }
    let hash = hex::encode(Sha256::digest(source_bytes));
    let mut result = Vec::new();
    let mut section = None;
    let mut carry = String::new();
    for page in pages {
        for block in &page.blocks {
            if block.is_heading
                || is_markdown_heading(&block.text)
                || is_number_heading(&block.text)
            {
                section = Some(block.text.clone());
            }
            let (clean, _redactions) = redact_sop_pii(&block.text);
            carry.push_str(&clean);
            carry.push('\n');
            while carry.chars().count() > opts.max_chars {
                let cut = choose_cut(&carry, opts.max_chars, opts.overlap_chars);
                let content = carry[..cut].trim().to_owned();
                if !content.is_empty() {
                    let chunk_redactions = content.matches("[REDACTED]").count();
                    result.push(SopChunk {
                        chunk_index: result.len() as u32,
                        section_label: section.clone(),
                        page_no: page.page_no,
                        content,
                        source_sha256: hash.clone(),
                        redaction_count: chunk_redactions,
                    });
                }
                let cut_chars = carry[..cut].chars().count();
                let tail = carry[..cut]
                    .chars()
                    .skip(cut_chars.saturating_sub(opts.overlap_chars))
                    .collect::<String>();
                carry = format!("{tail}{}", &carry[cut..]);
            }
        }
    }
    let content = carry.trim().to_owned();
    if !content.is_empty() {
        result.push(SopChunk {
            chunk_index: result.len() as u32,
            section_label: section,
            page_no: pages.last().map_or(1, |p| p.page_no),
            redaction_count: content.matches("[REDACTED]").count(),
            content,
            source_sha256: hash,
        });
    }
    Ok(result)
}

pub fn rrf_fuse(lexical_ids: &[String], vector_ids: &[String], top_k: usize) -> Vec<RrfScore> {
    let mut scores = BTreeMap::<String, f64>::new();
    for (rank, id) in lexical_ids.iter().enumerate() {
        *scores.entry(id.clone()).or_default() += 0.30 / (60.0 + rank as f64 + 1.0);
    }
    for (rank, id) in vector_ids.iter().enumerate() {
        *scores.entry(id.clone()).or_default() += 0.70 / (60.0 + rank as f64 + 1.0);
    }
    let mut result = scores
        .into_iter()
        .map(|(id, score)| RrfScore { id, score })
        .collect::<Vec<_>>();
    result.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    result.truncate(top_k);
    result
}

fn find_email_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    for (at, _) in text.match_indices('@') {
        let mut start = at;
        while start > 0 && !bytes[start - 1].is_ascii_whitespace() {
            start -= 1;
        }
        let mut end = at + 1;
        while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
            end += 1;
        }
        while end > start && b",;()".contains(&bytes[end - 1]) {
            end -= 1;
        }
        if start < at && at + 1 < end {
            spans.push((start, end));
        }
    }
    spans
}
fn digit_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut result = Vec::new();
    let mut start = None;
    for (i, &byte) in bytes.iter().enumerate() {
        let plus_vn = byte == b'+' && bytes.get(i + 1..i + 3) == Some(b"84") && start.is_none();
        if byte.is_ascii_digit()
            || plus_vn
            || (start.is_some() && matches!(byte, b' ' | b'.' | b'-'))
        {
            if start.is_none() && (byte.is_ascii_digit() || plus_vn) {
                start = Some(i);
            }
        } else if let Some(at) = start.take() {
            let mut end = i;
            while end > at && !bytes[end - 1].is_ascii_digit() {
                end -= 1;
            }
            if end - at >= 10 {
                result.push((at, end));
            }
        }
    }
    if let Some(at) = start {
        let mut end = bytes.len();
        while end > at && !bytes[end - 1].is_ascii_digit() {
            end -= 1;
        }
        if end - at >= 10 {
            result.push((at, end));
        }
    }
    result
}
fn is_phone(value: &str) -> bool {
    let digits = value.bytes().filter(u8::is_ascii_digit).collect::<Vec<_>>();
    (digits.len() == 10
        && digits[0] == b'0'
        && matches!(digits[1], b'3' | b'5' | b'7' | b'8' | b'9'))
        || (digits.len() == 11
            && digits.starts_with(b"84")
            && matches!(digits[2], b'3' | b'5' | b'7' | b'8' | b'9'))
}
fn is_markdown_heading(text: &str) -> bool {
    text.trim_start().starts_with('#')
}
fn is_number_heading(text: &str) -> bool {
    text.trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .count()
        > 0
        && text.contains('.')
}
fn choose_cut(text: &str, max: usize, overlap: usize) -> usize {
    let mut cut = text.char_indices().nth(max).map_or(text.len(), |(i, _)| i);
    if let Some(space) = text[..cut].rfind(char::is_whitespace) {
        if space > 0 && text[..space].chars().count() > overlap {
            cut = space;
        }
    }
    cut
}
