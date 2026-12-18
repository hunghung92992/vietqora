use super::manifest::load_manifest;
use super::types::*;
use crate::CalcError;
use std::collections::{HashMap, HashSet};

pub fn score_cabinet(inputs: &[CriterionEvalInput]) -> Result<CabinetScoreResult, CalcError> {
    let manifest = load_manifest()?;
    let mut seen = HashSet::new();
    let mut supplied = HashMap::new();
    for input in inputs {
        if !seen.insert(input.criterion_code.as_str()) {
            return Err(CalcError::DuplicateCriterion);
        }
        let def = manifest
            .criterion_by_code(&input.criterion_code)
            .ok_or(CalcError::UnknownCriterion)?;
        validate_input(def, input)?;
        supplied.insert(input.criterion_code.as_str(), input);
    }
    let mut traces = Vec::with_capacity(manifest.criteria_count());
    let mut chapters = Vec::with_capacity(12);
    let mut missing1 = Vec::new();
    let mut missing3 = Vec::new();
    for chapter in &manifest.chapters {
        let mut summary = ChapterSummary {
            chapter_no: chapter.chapter_no,
            applied_max: 0.0,
            earned: 0.0,
            percentage: 0.0,
            star1_applied: 0,
            star3_applied: 0,
            star1_earned: 0,
            star3_earned: 0,
        };
        for def in &chapter.criteria {
            let input = supplied.get(def.code.as_str()).copied();
            let status = input.map_or(CriterionStatus::KhongDat, |x| x.status);
            let applied_max = if status == CriterionStatus::KhongApDung {
                0.0
            } else {
                f64::from(def.max_score)
            };
            let earned = match status {
                CriterionStatus::Dat => applied_max,
                CriterionStatus::MotPhan => applied_max / 2.0,
                _ => 0.0,
            };
            summary.applied_max += applied_max;
            summary.earned += earned;
            let star_applied = status != CriterionStatus::KhongApDung;
            let star_earned = status == CriterionStatus::Dat;
            match def.star_level {
                StarLevel::Star1 if star_applied => {
                    summary.star1_applied += 1;
                    if star_earned {
                        summary.star1_earned += 1
                    } else {
                        missing1.push(def.code.clone())
                    }
                }
                StarLevel::Star3 if star_applied => {
                    summary.star3_applied += 1;
                    if star_earned {
                        summary.star3_earned += 1
                    } else {
                        missing3.push(def.code.clone())
                    }
                }
                _ => {}
            }
            let sub_map: HashMap<&str, bool> = input
                .map(|x| {
                    x.sub_items
                        .iter()
                        .map(|s| (s.code.as_str(), s.passed))
                        .collect()
                })
                .unwrap_or_default();
            let canonical_sub_items = def
                .sub_items
                .iter()
                .map(|s| SubItemEvalInput {
                    code: s.code.clone(),
                    passed: sub_map.get(s.code.as_str()).copied().unwrap_or(false),
                })
                .collect();
            traces.push(CriterionScoreTrace {
                criterion_code: def.code.clone(),
                status,
                applied_max,
                earned,
                star_level: def.star_level,
                sub_items: canonical_sub_items,
            });
        }
        summary.percentage = percentage(summary.earned, summary.applied_max);
        chapters.push(summary);
    }
    let applied_max = chapters.iter().map(|x| x.applied_max).sum();
    let earned = chapters.iter().map(|x| x.earned).sum();
    let percentage = percentage(earned, applied_max);
    let level_by_score = quality_level_by_percentage(percentage);
    let (final_level, downgrade_reason) = final_level(level_by_score, &missing1, &missing3);
    Ok(CabinetScoreResult {
        traces,
        chapters,
        applied_max,
        earned,
        percentage,
        level_by_score,
        final_level,
        star_gate_trace: StarGateTrace {
            missing_star1_codes: missing1,
            missing_star3_codes: missing3,
            downgrade_reason,
        },
    })
}

fn validate_input(def: &CriterionDef, input: &CriterionEvalInput) -> Result<(), CalcError> {
    if input.status == CriterionStatus::KhongApDung && !def.allow_kad {
        return Err(CalcError::KadNotAllowed);
    }
    let allowed: HashSet<&str> = def.sub_items.iter().map(|x| x.code.as_str()).collect();
    let mut seen = HashSet::new();
    for item in &input.sub_items {
        if !allowed.contains(item.code.as_str()) || !seen.insert(item.code.as_str()) {
            return Err(CalcError::InvalidSubItem);
        }
    }
    if input.status == CriterionStatus::MotPhan {
        if def.sub_items.is_empty() {
            return Err(CalcError::InvalidPartialScore);
        }
        if input.sub_items.iter().filter(|x| x.passed).count() * 2 < def.sub_items.len() {
            return Err(CalcError::InvalidPartialScore);
        }
    }
    Ok(())
}
fn percentage(earned: f64, applied: f64) -> f64 {
    if applied == 0.0 {
        0.0
    } else {
        earned / applied * 100.0
    }
}
pub fn quality_level_by_percentage(p: f64) -> QualityLevel {
    if !p.is_finite() || p < 20.0 {
        QualityLevel::ChuaXepMuc
    } else if p < 35.0 {
        QualityLevel::Muc1
    } else if p < 65.0 {
        QualityLevel::Muc2
    } else if p < 85.0 {
        QualityLevel::Muc3
    } else if p < 95.0 {
        QualityLevel::Muc4
    } else {
        QualityLevel::Muc5
    }
}
fn final_level(
    level: QualityLevel,
    missing1: &[String],
    missing3: &[String],
) -> (QualityLevel, Option<String>) {
    if !missing1.is_empty() {
        return (
            QualityLevel::ChuaXepMuc,
            Some("thiếu tiêu chí 1* áp dụng".to_owned()),
        );
    }
    if matches!(
        level,
        QualityLevel::Muc3 | QualityLevel::Muc4 | QualityLevel::Muc5
    ) && !missing3.is_empty()
    {
        return (
            QualityLevel::Muc2,
            Some("thiếu tiêu chí 3* áp dụng".to_owned()),
        );
    }
    (level, None)
}
