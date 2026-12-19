use std::collections::BTreeMap;

use crate::{ReportError, zip_read::read_zip_map};

#[derive(Debug, Clone, Default)]
pub struct CellData {
    pub value: String,
    pub formula: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WorksheetData {
    pub name: String,
    pub rows: BTreeMap<usize, BTreeMap<usize, CellData>>,
}

pub fn read_workbook(bytes: &[u8]) -> Result<Vec<WorksheetData>, ReportError> {
    let files = read_zip_map(bytes)?;
    let workbook = text_file(&files, "xl/workbook.xml")?;
    reject_unsafe_xml(&workbook)?;
    let rels = text_file(&files, "xl/_rels/workbook.xml.rels")?;
    reject_unsafe_xml(&rels)?;
    let relationships = parse_relationships(&rels)?;
    let shared = files
        .get("xl/sharedStrings.xml")
        .map(|data| parse_shared_strings(data))
        .transpose()?;
    let mut sheets = Vec::new();
    for sheet in tags(&workbook, "sheet") {
        let name = attribute(sheet, "name")
            .ok_or_else(|| ReportError::InvalidInput("sheet has no name".into()))?;
        let relation = attribute(sheet, "r:id")
            .ok_or_else(|| ReportError::InvalidInput("sheet has no relationship".into()))?;
        let target = relationships
            .get(&relation)
            .ok_or_else(|| ReportError::InvalidInput("sheet relationship missing".into()))?;
        let path = normalize_target(target);
        let xml = files
            .get(&path)
            .ok_or_else(|| ReportError::InvalidInput(format!("missing worksheet: {path}")))?;
        let xml = std::str::from_utf8(xml)
            .map_err(|_| ReportError::InvalidInput("worksheet is not UTF-8".into()))?;
        reject_unsafe_xml(xml)?;
        sheets.push(WorksheetData {
            name,
            rows: parse_sheet(xml, shared.as_deref().unwrap_or(&[]))?,
        });
    }
    Ok(sheets)
}

fn parse_sheet(
    xml: &str,
    shared: &[String],
) -> Result<BTreeMap<usize, BTreeMap<usize, CellData>>, ReportError> {
    let mut rows: BTreeMap<usize, BTreeMap<usize, CellData>> = BTreeMap::new();
    for cell in tags(xml, "c") {
        let reference = attribute(cell, "r")
            .ok_or_else(|| ReportError::InvalidInput("cell has no reference".into()))?;
        let (column, row) = cell_coordinate(&reference)?;
        let kind = attribute(cell, "t");
        let value = if kind.as_deref() == Some("inlineStr") {
            let rich = inner(cell, "is").unwrap_or_default();
            texts(rich, "t")?.join("")
        } else if kind.as_deref() == Some("s") {
            let index = inner(cell, "v")
                .unwrap_or_default()
                .trim()
                .parse::<usize>()
                .map_err(|_| ReportError::InvalidInput("invalid shared string index".into()))?;
            shared.get(index).cloned().ok_or_else(|| {
                ReportError::InvalidInput("shared string index out of range".into())
            })?
        } else {
            decode_entities(inner(cell, "v").unwrap_or_default().trim())?
        };
        let formula = inner(cell, "f").map(decode_entities).transpose()?;
        rows.entry(row)
            .or_default()
            .insert(column, CellData { value, formula });
    }
    Ok(rows)
}

fn parse_shared_strings(data: &[u8]) -> Result<Vec<String>, ReportError> {
    let xml = std::str::from_utf8(data)
        .map_err(|_| ReportError::InvalidInput("shared strings are not UTF-8".into()))?;
    reject_unsafe_xml(xml)?;
    tags(xml, "si")
        .into_iter()
        .map(|item| texts(item, "t").map(|v| v.join("")))
        .collect()
}

fn parse_relationships(xml: &str) -> Result<BTreeMap<String, String>, ReportError> {
    let mut map = BTreeMap::new();
    for relation in tags(xml, "Relationship") {
        let id = attribute(relation, "Id")
            .ok_or_else(|| ReportError::InvalidInput("relationship has no id".into()))?;
        let target = attribute(relation, "Target")
            .ok_or_else(|| ReportError::InvalidInput("relationship has no target".into()))?;
        map.insert(id, target);
    }
    Ok(map)
}

fn normalize_target(target: &str) -> String {
    if target.starts_with('/') {
        target.trim_start_matches('/').to_owned()
    } else {
        format!("xl/{target}")
    }
}
fn text_file(files: &BTreeMap<String, Vec<u8>>, path: &str) -> Result<String, ReportError> {
    let data = files
        .get(path)
        .ok_or_else(|| ReportError::InvalidInput(format!("missing OOXML part: {path}")))?;
    String::from_utf8(data.clone())
        .map_err(|_| ReportError::InvalidInput(format!("OOXML part is not UTF-8: {path}")))
}
fn reject_unsafe_xml(xml: &str) -> Result<(), ReportError> {
    let lower = xml.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        Err(ReportError::UnsafeXml)
    } else {
        Ok(())
    }
}
fn opening_end(xml: &str, start: usize, tag: &str) -> Option<usize> {
    let open = format!("<{tag}");
    if !xml[start..].starts_with(&open)
        || !matches!(
            xml[start + open.len()..].chars().next(),
            Some(' ') | Some('>') | Some('/')
        )
    {
        return None;
    }
    xml[start..].find('>').map(|n| start + n)
}
fn tags<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut result = Vec::new();
    let mut start = 0;
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    while let Some(relative) = xml[start..].find(&open) {
        let begin = start + relative;
        let Some(end_open) = opening_end(xml, begin, tag) else {
            start = begin + open.len();
            continue;
        };
        let content_start = end_open + 1;
        if xml[begin..=end_open].ends_with("/>") {
            result.push(&xml[begin..content_start]);
            start = content_start;
            continue;
        }
        let Some(relative_end) = xml[content_start..].find(&close) else {
            break;
        };
        let end = content_start + relative_end + close.len();
        result.push(&xml[begin..end]);
        start = end;
    }
    result
}
fn inner<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{tag}"))?;
    let end_open = opening_end(xml, start, tag)?;
    if xml[start..=end_open].ends_with("/>") {
        return None;
    }
    let begin_end = end_open + 1;
    let close = format!("</{tag}>");
    let end = xml[begin_end..].find(&close)? + begin_end;
    Some(&xml[begin_end..end])
}
fn texts(xml: &str, tag: &str) -> Result<Vec<String>, ReportError> {
    tags(xml, tag)
        .into_iter()
        .filter_map(|node| inner(node, tag))
        .map(decode_entities)
        .collect()
}
fn attribute(xml: &str, name: &str) -> Option<String> {
    let open_end = xml.find('>')?;
    let opening = &xml[..open_end];
    let needle = format!("{name}=\"");
    for (start, _) in opening.match_indices(&needle) {
        if start > 0 && matches!(opening.as_bytes()[start - 1], b' ' | b'\t' | b'\r' | b'\n') {
            let value_start = start + needle.len();
            let end = opening[value_start..].find('"')? + value_start;
            return decode_entities(&opening[value_start..end]).ok();
        }
    }
    None
}
fn cell_coordinate(value: &str) -> Result<(usize, usize), ReportError> {
    let split = value
        .find(|c: char| c.is_ascii_digit())
        .ok_or_else(|| ReportError::InvalidInput("invalid cell reference".into()))?;
    let letters = &value[..split];
    let row = value[split..]
        .parse::<usize>()
        .map_err(|_| ReportError::InvalidInput("invalid cell row".into()))?;
    if row == 0 || letters.is_empty() {
        return Err(ReportError::InvalidInput("invalid cell reference".into()));
    }
    let mut column = 0usize;
    for byte in letters.bytes() {
        if !byte.is_ascii_uppercase() {
            return Err(ReportError::InvalidInput("invalid cell column".into()));
        }
        column = column
            .checked_mul(26)
            .and_then(|n| n.checked_add(usize::from(byte - b'A' + 1)))
            .ok_or_else(|| ReportError::InvalidInput("cell column overflow".into()))?;
    }
    Ok((column, row))
}
fn decode_entities(value: &str) -> Result<String, ReportError> {
    let mut result = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        result.push_str(&rest[..start]);
        let end = rest[start..]
            .find(';')
            .ok_or_else(|| ReportError::InvalidInput("unterminated XML entity".into()))?
            + start;
        let entity = &rest[start + 1..end];
        let character = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ if entity.starts_with("#x") => char::from_u32(
                u32::from_str_radix(&entity[2..], 16)
                    .map_err(|_| ReportError::InvalidInput("invalid XML entity".into()))?,
            )
            .ok_or_else(|| ReportError::InvalidInput("invalid XML entity".into()))?,
            _ if entity.starts_with('#') => char::from_u32(
                entity[1..]
                    .parse::<u32>()
                    .map_err(|_| ReportError::InvalidInput("invalid XML entity".into()))?,
            )
            .ok_or_else(|| ReportError::InvalidInput("invalid XML entity".into()))?,
            _ => return Err(ReportError::InvalidInput("unknown XML entity".into())),
        };
        result.push(character);
        rest = &rest[end + 1..];
    }
    result.push_str(rest);
    Ok(result)
}
