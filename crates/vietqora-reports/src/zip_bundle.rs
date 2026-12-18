use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use crate::ReportError;

const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = 0x5C21;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntry {
    pub path: String,
    pub bytes: Vec<u8>,
}

impl ZipEntry {
    pub fn new(path: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            path: path.into(),
            bytes: bytes.into(),
        }
    }
}

pub fn build_zip(entries: &[ZipEntry]) -> Result<Vec<u8>, ReportError> {
    let entries = validated_entries(entries)?;
    let mut output = Vec::new();
    let mut central = Vec::new();

    for entry in &entries {
        let name = entry.path.as_bytes();
        let name_len = u16::try_from(name.len())
            .map_err(|_| ReportError::ZipBuildError("file name is too long".to_owned()))?;
        let size = u32::try_from(entry.bytes.len())
            .map_err(|_| ReportError::ZipBuildError("file is too large".to_owned()))?;
        let offset = u32::try_from(output.len())
            .map_err(|_| ReportError::ZipBuildError("ZIP is too large".to_owned()))?;
        let crc = crc32(&entry.bytes);

        output.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        output.extend_from_slice(&20u16.to_le_bytes());
        output.extend_from_slice(&0x0800u16.to_le_bytes());
        output.extend_from_slice(&0u16.to_le_bytes());
        output.extend_from_slice(&DOS_TIME.to_le_bytes());
        output.extend_from_slice(&DOS_DATE.to_le_bytes());
        output.extend_from_slice(&crc.to_le_bytes());
        output.extend_from_slice(&size.to_le_bytes());
        output.extend_from_slice(&size.to_le_bytes());
        output.extend_from_slice(&name_len.to_le_bytes());
        output.extend_from_slice(&0u16.to_le_bytes());
        output.extend_from_slice(name);
        output.extend_from_slice(&entry.bytes);

        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&DOS_TIME.to_le_bytes());
        central.extend_from_slice(&DOS_DATE.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }

    let count = u16::try_from(entries.len())
        .map_err(|_| ReportError::ZipBuildError("too many ZIP entries".to_owned()))?;
    let central_offset = u32::try_from(output.len())
        .map_err(|_| ReportError::ZipBuildError("ZIP is too large".to_owned()))?;
    let central_size = u32::try_from(central.len())
        .map_err(|_| ReportError::ZipBuildError("central directory is too large".to_owned()))?;
    output.extend_from_slice(&central);
    output.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    output.extend_from_slice(&0u16.to_le_bytes());
    output.extend_from_slice(&0u16.to_le_bytes());
    output.extend_from_slice(&count.to_le_bytes());
    output.extend_from_slice(&count.to_le_bytes());
    output.extend_from_slice(&central_size.to_le_bytes());
    output.extend_from_slice(&central_offset.to_le_bytes());
    output.extend_from_slice(&0u16.to_le_bytes());
    Ok(output)
}

pub fn build_zip_with_manifest(entries: &[ZipEntry]) -> Result<(Vec<u8>, String), ReportError> {
    let mut validated = validated_entries(entries)?;
    let mut manifest = String::new();
    for entry in &validated {
        let digest = Sha256::digest(&entry.bytes);
        manifest.push_str(&hex::encode(digest));
        manifest.push_str("  ");
        manifest.push_str(&entry.path);
        manifest.push('\n');
    }
    validated.push(ZipEntry::new(
        "manifest_sha256.txt",
        manifest.as_bytes().to_vec(),
    ));
    Ok((build_zip(&validated)?, manifest))
}

pub fn xml_escape(raw: &str) -> String {
    let mut output = String::with_capacity(raw.len() + 8);
    for ch in raw.chars() {
        let code = ch as u32;
        let valid = matches!(code, 0x09 | 0x0A | 0x0D)
            || (0x20..=0xD7FF).contains(&code)
            || (0xE000..=0xFFFD).contains(&code)
            || (0x10000..=0x10FFFF).contains(&code);
        if !valid {
            continue;
        }
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            _ => output.push(ch),
        }
    }
    output
}

fn validated_entries(entries: &[ZipEntry]) -> Result<Vec<ZipEntry>, ReportError> {
    let mut paths = BTreeSet::new();
    let mut validated = entries.to_vec();
    validated.sort_by(|left, right| left.path.cmp(&right.path));
    for entry in &validated {
        validate_path(&entry.path)?;
        if !paths.insert(entry.path.as_str()) {
            return Err(ReportError::ZipBuildError(format!(
                "duplicate ZIP path: {}",
                entry.path
            )));
        }
    }
    Ok(validated)
}

fn validate_path(path: &str) -> Result<(), ReportError> {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.split(['/', '\\']).any(|part| part == "..")
        || path.chars().any(char::is_control)
    {
        return Err(ReportError::ZipBuildError(format!(
            "unsafe ZIP path: {path:?}"
        )));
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
