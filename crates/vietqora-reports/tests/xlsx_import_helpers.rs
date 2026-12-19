use vietqora_calc_engine::iso2429::{CriterionStatus, StarLevel, SubItemEvalInput, load_manifest};
use vietqora_reports::{Iso2429CriterionInput, Iso2429ExcelInput};

pub fn build_mixed_input() -> Iso2429ExcelInput {
    let manifest = load_manifest().expect("manifest");
    let (mut star1_k, mut star3_k, mut kad) = (false, false, false);
    let mut criteria = Vec::new();
    for chapter in &manifest.chapters {
        for criterion in &chapter.criteria {
            let (status, sub_items) = if !star1_k && criterion.star_level == StarLevel::Star1 {
                star1_k = true;
                (CriterionStatus::KhongDat, Vec::new())
            } else if !star3_k && criterion.star_level == StarLevel::Star3 {
                star3_k = true;
                (CriterionStatus::KhongDat, Vec::new())
            } else if !kad && criterion.allow_kad && criterion.star_level == StarLevel::None {
                kad = true;
                (CriterionStatus::KhongApDung, Vec::new())
            } else if criterion.sub_items.len() >= 2 && criterion.star_level == StarLevel::None {
                let half = criterion.sub_items.len().div_ceil(2);
                let subs = criterion
                    .sub_items
                    .iter()
                    .enumerate()
                    .map(|(idx, item)| SubItemEvalInput {
                        code: item.code.clone(),
                        passed: idx < half,
                    })
                    .collect();
                (CriterionStatus::MotPhan, subs)
            } else {
                (CriterionStatus::Dat, Vec::new())
            };
            criteria.push(Iso2429CriterionInput {
                criterion_code: criterion.code.clone(),
                status,
                sub_items,
                comment: Some(format!("Đánh giá chuẩn {}", criterion.code)),
                evidence_note: Some("Hồ sơ SOP nội bộ ISO 15189:2022".to_owned()),
            });
        }
    }
    Iso2429ExcelInput {
        organization_name: "Bệnh viện Đa khoa Trung ương".to_owned(),
        lab_name: "Khoa Xét nghiệm Tổng hợp".to_owned(),
        fiscal_year: 2026,
        exported_at: "2026-12-19".to_owned(),
        inspector_name: "Trưởng nhóm Đánh giá".to_owned(),
        hide_financial_inspector_view: true,
        criteria,
    }
}

fn push_bits(out: &mut Vec<u8>, acc: &mut u64, bits: &mut u8, val: u32, count: u8) {
    *acc |= u64::from(val) << *bits;
    *bits += count;
    while *bits >= 8 {
        out.push((*acc & 0xFF) as u8);
        *acc >>= 8;
        *bits -= 8;
    }
}

fn push_rev(out: &mut Vec<u8>, acc: &mut u64, bits: &mut u8, code: u32, count: u8) {
    let mut rev = 0u32;
    for i in 0..count {
        rev = (rev << 1) | ((code >> i) & 1);
    }
    push_bits(out, acc, bits, rev, count);
}

fn deflate_fixed(data: &[u8]) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u64, 0u8);
    push_bits(&mut out, &mut acc, &mut bits, 1, 1);
    push_bits(&mut out, &mut acc, &mut bits, 1, 2);
    for &b in data {
        if b < 144 {
            push_rev(&mut out, &mut acc, &mut bits, 0x30 + u32::from(b), 8);
        } else {
            push_rev(&mut out, &mut acc, &mut bits, 0x190 + u32::from(b - 144), 9);
        }
    }
    push_rev(&mut out, &mut acc, &mut bits, 0, 7);
    if bits > 0 {
        out.push(acc as u8);
    }
    out
}

fn deflate_dynamic_with_backref(data: &[u8]) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u64, 0u8);
    push_bits(&mut out, &mut acc, &mut bits, 1, 1);
    push_bits(&mut out, &mut acc, &mut bits, 2, 2);
    push_bits(&mut out, &mut acc, &mut bits, 1, 5); // hlit = 258
    push_bits(&mut out, &mut acc, &mut bits, 0, 5); // hdist = 1
    push_bits(&mut out, &mut acc, &mut bits, 15, 4); // hclen = 19
    let order = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    for sym in order {
        let len = match sym {
            1 | 8 | 9 => 2,
            16 | 17 => 3,
            _ => 0,
        };
        push_bits(&mut out, &mut acc, &mut bits, len, 3);
    }
    push_rev(&mut out, &mut acc, &mut bits, 0b01, 2);
    let mut rem = 253usize;
    while rem > 0 {
        let rep = rem.min(6);
        if rep >= 3 {
            push_rev(&mut out, &mut acc, &mut bits, 0b110, 3);
            push_bits(&mut out, &mut acc, &mut bits, (rep - 3) as u32, 2);
            rem -= rep;
        } else {
            push_rev(&mut out, &mut acc, &mut bits, 0b01, 2);
            rem -= 1;
        }
    }
    for _ in 0..4 {
        push_rev(&mut out, &mut acc, &mut bits, 0b10, 2);
    }
    push_rev(&mut out, &mut acc, &mut bits, 0b00, 2);
    let mut i = 0;
    while i < data.len() {
        if i > 0
            && i + 3 <= data.len()
            && data[i] == data[i - 1]
            && data[i + 1] == data[i]
            && data[i + 2] == data[i]
        {
            push_rev(&mut out, &mut acc, &mut bits, 0b1_1111_1111, 9);
            push_bits(&mut out, &mut acc, &mut bits, 0, 1);
            i += 3;
        } else {
            let b = u32::from(data[i]);
            if b < 254 {
                push_rev(&mut out, &mut acc, &mut bits, b, 8);
            } else {
                push_rev(&mut out, &mut acc, &mut bits, 508 + (b - 254), 9);
            }
            i += 1;
        }
    }
    push_rev(&mut out, &mut acc, &mut bits, 510, 9);
    if bits > 0 {
        out.push(acc as u8);
    }
    out
}

pub fn build_zip_custom(entries: Vec<(String, Vec<u8>, u16, Option<u32>)>) -> Vec<u8> {
    let (mut out, mut cd) = (Vec::new(), Vec::new());
    let u16le = |v: u16| v.to_le_bytes();
    let u32le = |v: u32| v.to_le_bytes();
    for (path, plain, method, forced_crc) in &entries {
        let compressed = match *method {
            8 => deflate_fixed(plain),
            9 => deflate_dynamic_with_backref(plain),
            _ => plain.clone(),
        };
        let wire = if *method == 9 { 8 } else { *method };
        let crc = forced_crc.unwrap_or_else(|| crc32_ieee(plain));
        let off = out.len() as u32;
        for chunk in [
            &u32le(0x0403_4B50)[..],
            &u16le(20),
            &u16le(0),
            &u16le(wire),
            &u16le(0),
            &u16le(0x5C21),
            &u32le(crc),
            &u32le(compressed.len() as u32),
            &u32le(plain.len() as u32),
            &u16le(path.len() as u16),
            &u16le(0),
            path.as_bytes(),
            &compressed,
        ] {
            out.extend_from_slice(chunk);
        }
        for chunk in [
            &u32le(0x0201_4B50)[..],
            &u16le(20),
            &u16le(20),
            &u16le(0),
            &u16le(wire),
            &u16le(0),
            &u16le(0x5C21),
            &u32le(crc),
            &u32le(compressed.len() as u32),
            &u32le(plain.len() as u32),
            &u16le(path.len() as u16),
            &u16le(0),
            &u16le(0),
            &u16le(0),
            &u16le(0),
            &u32le(0),
            &u32le(off),
            path.as_bytes(),
        ] {
            cd.extend_from_slice(chunk);
        }
    }
    let (cd_off, cd_size, n) = (out.len() as u32, cd.len() as u32, entries.len() as u16);
    out.extend_from_slice(&cd);
    for chunk in [
        &u32le(0x0605_4B50)[..],
        &u16le(0),
        &u16le(0),
        &u16le(n),
        &u16le(n),
        &u32le(cd_size),
        &u32le(cd_off),
        &u16le(0),
    ] {
        out.extend_from_slice(chunk);
    }
    out
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}
