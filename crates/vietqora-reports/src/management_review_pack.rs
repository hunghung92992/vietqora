use sha2::{Digest, Sha256};

use crate::management_review_docx::render_management_review_docx;
use crate::management_review_types::{ManagementReviewInput, canonical_summary};
use crate::management_review_xlsx::render_management_review_xlsx;
use crate::{ReportError, ZipEntry, build_zip_with_manifest};

pub fn build_management_review_zip(
    input: &ManagementReviewInput,
) -> Result<(Vec<u8>, String), ReportError> {
    let summary = canonical_summary(input)?;
    let entries = vec![
        ZipEntry::new(
            "management_review.docx",
            render_management_review_docx(input)?,
        ),
        ZipEntry::new(
            "management_review.xlsx",
            render_management_review_xlsx(input)?,
        ),
        ZipEntry::new("summary_canonical.json", summary.as_bytes().to_vec()),
    ];
    let (zip, _) = build_zip_with_manifest(&entries)?;
    Ok((zip.clone(), hex::encode(Sha256::digest(&zip))))
}
