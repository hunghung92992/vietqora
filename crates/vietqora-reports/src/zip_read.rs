use std::collections::BTreeMap;

use crate::{ReportError, zip_inflate::inflate_raw};

const MAX_ZIP_BYTES: usize = 10 * 1024 * 1024;
const MAX_ENTRY_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ZipFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

pub fn read_zip(bytes: &[u8]) -> Result<Vec<ZipFile>, ReportError> {
    if bytes.len() > MAX_ZIP_BYTES {
        return Err(ReportError::ZipBombLimitExceeded);
    }
    let eocd = find_eocd(bytes)?;
    let count = get_u16(bytes, eocd + 10)? as usize;
    if count > 256 {
        return Err(ReportError::ZipLimitExceeded("too many entries".into()));
    }
    let central_size = get_u32(bytes, eocd + 12)? as usize;
    let central_offset = get_u32(bytes, eocd + 16)? as usize;
    if central_offset.checked_add(central_size) != Some(eocd) {
        return Err(ReportError::InvalidInput(
            "invalid central directory bounds".into(),
        ));
    }
    let mut position = central_offset;
    let mut total = 0usize;
    let mut paths = std::collections::BTreeSet::new();
    let mut files = Vec::with_capacity(count);
    for _ in 0..count {
        if get_u32(bytes, position)? != 0x0201_4B50 {
            return Err(ReportError::InvalidInput(
                "invalid central directory entry".into(),
            ));
        }
        let method = get_u16(bytes, position + 10)?;
        let expected_crc = get_u32(bytes, position + 16)?;
        let compressed = get_u32(bytes, position + 20)? as usize;
        let uncompressed = get_u32(bytes, position + 24)? as usize;
        let remaining = MAX_TOTAL_BYTES.saturating_sub(total);
        let entry_limit = MAX_ENTRY_BYTES.min(remaining);
        if uncompressed > entry_limit {
            return Err(ReportError::ZipBombLimitExceeded);
        }
        let name_len = get_u16(bytes, position + 28)? as usize;
        let extra_len = get_u16(bytes, position + 30)? as usize;
        let comment_len = get_u16(bytes, position + 32)? as usize;
        let local_offset = get_u32(bytes, position + 42)? as usize;
        let name_end = position
            .checked_add(46)
            .and_then(|v| v.checked_add(name_len))
            .ok_or_else(|| ReportError::InvalidInput("ZIP bounds overflow".into()))?;
        let path = std::str::from_utf8(
            bytes
                .get(position + 46..name_end)
                .ok_or_else(|| ReportError::InvalidInput("ZIP name out of bounds".into()))?,
        )
        .map_err(|_| ReportError::InvalidInput("ZIP path is not UTF-8".into()))?
        .to_owned();
        validate_path(&path)?;
        if !paths.insert(path.clone()) {
            return Err(ReportError::DuplicateZipEntry(path));
        }
        if get_u32(bytes, local_offset)? != 0x0403_4B50 {
            return Err(ReportError::InvalidInput(
                "invalid local file header".into(),
            ));
        }
        let local_name = get_u16(bytes, local_offset + 26)? as usize;
        let local_extra = get_u16(bytes, local_offset + 28)? as usize;
        let data_start = local_offset
            .checked_add(30)
            .and_then(|v| v.checked_add(local_name))
            .and_then(|v| v.checked_add(local_extra))
            .ok_or_else(|| ReportError::InvalidInput("ZIP data bounds overflow".into()))?;
        let data_end = data_start
            .checked_add(compressed)
            .ok_or_else(|| ReportError::InvalidInput("ZIP data bounds overflow".into()))?;
        let raw = bytes
            .get(data_start..data_end)
            .ok_or_else(|| ReportError::InvalidInput("ZIP data out of bounds".into()))?;
        if method == 0 && raw.len() > entry_limit {
            return Err(ReportError::ZipBombLimitExceeded);
        }
        let data = match method {
            0 => raw.to_vec(),
            8 => inflate_raw(raw, entry_limit)?,
            _ => return Err(ReportError::UnsupportedZipCompression(method)),
        };
        if data.len() > 1_048_576 && (compressed == 0 || data.len() / compressed > 100) {
            return Err(ReportError::ZipBombLimitExceeded);
        }
        if data.len() != uncompressed || crc32(&data) != expected_crc {
            return Err(ReportError::ZipCrcMismatch(path));
        }
        total = total
            .checked_add(data.len())
            .ok_or(ReportError::ZipBombLimitExceeded)?;
        if total > MAX_TOTAL_BYTES {
            return Err(ReportError::ZipBombLimitExceeded);
        }
        files.push(ZipFile { path, bytes: data });
        position = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or_else(|| ReportError::InvalidInput("central directory overflow".into()))?;
    }
    Ok(files)
}

pub fn read_zip_map(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, ReportError> {
    Ok(read_zip(bytes)?
        .into_iter()
        .map(|file| (file.path, file.bytes))
        .collect())
}

fn find_eocd(bytes: &[u8]) -> Result<usize, ReportError> {
    let start = bytes.len().saturating_sub(65_557);
    for pos in (start..=bytes.len().saturating_sub(22)).rev() {
        if bytes.get(pos..pos + 4) == Some(b"PK\x05\x06")
            && get_u16(bytes, pos + 20)
                .ok()
                .and_then(|n| pos.checked_add(22 + n as usize))
                == Some(bytes.len())
        {
            return Ok(pos);
        }
    }
    Err(ReportError::InvalidInput("ZIP EOCD not found".into()))
}
fn get_u16(bytes: &[u8], at: usize) -> Result<u16, ReportError> {
    let slice = bytes
        .get(at..at + 2)
        .ok_or_else(|| ReportError::InvalidInput("truncated ZIP header".into()))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}
fn get_u32(bytes: &[u8], at: usize) -> Result<u32, ReportError> {
    let slice = bytes
        .get(at..at + 4)
        .ok_or_else(|| ReportError::InvalidInput("truncated ZIP header".into()))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
fn validate_path(path: &str) -> Result<(), ReportError> {
    if path.is_empty()
        || path.starts_with(['/', '\\'])
        || path.split(['/', '\\']).any(|part| part == "..")
        || path.chars().any(char::is_control)
    {
        return Err(ReportError::UnsafeZipPath(path.to_owned()));
    }
    Ok(())
}
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
