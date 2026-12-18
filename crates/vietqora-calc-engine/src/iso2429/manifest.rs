use super::types::{ChapterManifest, CriterionDef, Iso2429Manifest, StarLevel, SubItemDef};
use crate::CalcError;
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct RawChapter {
    chapter_no: u8,
    sheet_name: String,
    title: String,
    criteria: Vec<RawCriterion>,
}
#[derive(Deserialize)]
struct RawCriterion {
    code: String,
    title: String,
    max_score: u16,
    star_level: StarLevel,
    allow_kad: bool,
    sub_items: Vec<SubItemDef>,
}

const RAW: [&str; 12] = [
    include_str!("../../data/iso2429/ch01.json"),
    include_str!("../../data/iso2429/ch02.json"),
    include_str!("../../data/iso2429/ch03.json"),
    include_str!("../../data/iso2429/ch04.json"),
    include_str!("../../data/iso2429/ch05.json"),
    include_str!("../../data/iso2429/ch06.json"),
    include_str!("../../data/iso2429/ch07.json"),
    include_str!("../../data/iso2429/ch08.json"),
    include_str!("../../data/iso2429/ch09.json"),
    include_str!("../../data/iso2429/ch10.json"),
    include_str!("../../data/iso2429/ch11.json"),
    include_str!("../../data/iso2429/ch12.json"),
];
static MANIFEST: OnceLock<Result<Iso2429Manifest, CalcError>> = OnceLock::new();

pub fn load_manifest() -> Result<&'static Iso2429Manifest, CalcError> {
    match MANIFEST.get_or_init(build_manifest) {
        Ok(m) => Ok(m),
        Err(e) => Err(*e),
    }
}

pub fn criterion_by_code(code: &str) -> Result<&'static CriterionDef, CalcError> {
    load_manifest()?
        .criterion_by_code(code)
        .ok_or(CalcError::UnknownCriterion)
}

fn build_manifest() -> Result<Iso2429Manifest, CalcError> {
    let mut chapters = Vec::with_capacity(12);
    for raw in RAW {
        let parsed: RawChapter =
            serde_json::from_str(raw).map_err(|_| CalcError::InvalidManifest)?;
        chapters.push(ChapterManifest {
            chapter_no: parsed.chapter_no,
            sheet_name: parsed.sheet_name,
            title: parsed.title,
            criteria: parsed
                .criteria
                .into_iter()
                .map(|c| CriterionDef {
                    code: c.code,
                    title: c.title,
                    max_score: c.max_score,
                    star_level: c.star_level,
                    allow_kad: c.allow_kad,
                    sub_items: c.sub_items,
                })
                .collect(),
        });
    }
    let manifest = Iso2429Manifest { chapters };
    if manifest.chapters.len() != 12
        || manifest.criteria_count() != 169
        || manifest.sub_item_count() != 226
        || manifest.total_max_score() != 268
        || manifest.star_count(StarLevel::Star1) != 15
        || manifest.star_count(StarLevel::Star3) != 18
        || manifest
            .chapters
            .iter()
            .enumerate()
            .any(|(i, c)| c.chapter_no != (i + 1) as u8)
    {
        return Err(CalcError::InvalidManifest);
    }
    Ok(manifest)
}
