//! Observed full-scan counts only; never infer a complete scanner pass from an old graph.
use super::IndexReport;
use anyhow::{ensure, Result};
use cg_core::{GraphFile, ScanAccounting};
pub(crate) fn measure(report: &IndexReport, files: &[GraphFile]) -> Result<ScanAccounting> {
    ensure!(
        report.files == files.len(),
        "file accounting disagrees with publication"
    );
    ScanAccounting::from_counts_with_parse_failures(
        files.len() as u64,
        report.skipped_unsupported as u64,
        report.skipped_oversized as u64,
        report.skipped_binary as u64,
        files.iter().filter(|f| !f.diagnostics.is_empty()).count() as u64,
        report.parse_failure_files as u64,
    )
}
