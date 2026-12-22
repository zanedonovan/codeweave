//! Template and framework-file extraction, derived from SpannerCG (MIT).
use crate::ExtractError;
use cg_core::GraphFile;
pub(super) fn detect(_path: &str, _source: &str) -> Option<&'static str> { None }
pub(super) fn extract(_path: &str, _source: &str, _language: &str, _canonical: bool) -> Option<Result<GraphFile, ExtractError>> { None }
