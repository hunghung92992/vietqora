use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StarLevel {
    None,
    #[serde(rename = "STAR_1")]
    Star1,
    #[serde(rename = "STAR_3")]
    Star3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CriterionStatus {
    Dat,
    MotPhan,
    KhongDat,
    KhongApDung,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QualityLevel {
    ChuaXepMuc,
    Muc1,
    Muc2,
    Muc3,
    Muc4,
    Muc5,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubItemDef {
    pub code: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CriterionDef {
    pub code: String,
    pub title: String,
    pub max_score: u16,
    pub star_level: StarLevel,
    pub allow_kad: bool,
    pub sub_items: Vec<SubItemDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterManifest {
    pub chapter_no: u8,
    pub sheet_name: String,
    pub title: String,
    pub criteria: Vec<CriterionDef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Iso2429Manifest {
    pub chapters: Vec<ChapterManifest>,
}

impl Iso2429Manifest {
    pub fn criteria_count(&self) -> usize {
        self.chapters.iter().map(|c| c.criteria.len()).sum()
    }
    pub fn sub_item_count(&self) -> usize {
        self.chapters
            .iter()
            .flat_map(|c| &c.criteria)
            .map(|x| x.sub_items.len())
            .sum()
    }
    pub fn total_max_score(&self) -> u16 {
        self.chapters
            .iter()
            .map(ChapterManifest::total_max_score)
            .sum()
    }
    pub fn star_count(&self, level: StarLevel) -> usize {
        self.chapters
            .iter()
            .flat_map(|c| &c.criteria)
            .filter(|x| x.star_level == level)
            .count()
    }
    pub fn criterion_by_code(&self, code: &str) -> Option<&CriterionDef> {
        self.chapters
            .iter()
            .flat_map(|c| &c.criteria)
            .find(|x| x.code == code)
    }
}

impl ChapterManifest {
    pub fn total_max_score(&self) -> u16 {
        self.criteria.iter().map(|x| x.max_score).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubItemEvalInput {
    pub code: String,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CriterionEvalInput {
    pub criterion_code: String,
    pub status: CriterionStatus,
    pub sub_items: Vec<SubItemEvalInput>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CriterionScoreTrace {
    pub criterion_code: String,
    pub status: CriterionStatus,
    pub applied_max: f64,
    pub earned: f64,
    pub star_level: StarLevel,
    pub sub_items: Vec<SubItemEvalInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterSummary {
    pub chapter_no: u8,
    pub applied_max: f64,
    pub earned: f64,
    pub percentage: f64,
    pub star1_applied: usize,
    pub star3_applied: usize,
    pub star1_earned: usize,
    pub star3_earned: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarGateTrace {
    pub missing_star1_codes: Vec<String>,
    pub missing_star3_codes: Vec<String>,
    pub downgrade_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabinetScoreResult {
    pub traces: Vec<CriterionScoreTrace>,
    pub chapters: Vec<ChapterSummary>,
    pub applied_max: f64,
    pub earned: f64,
    pub percentage: f64,
    pub level_by_score: QualityLevel,
    pub final_level: QualityLevel,
    pub star_gate_trace: StarGateTrace,
}
