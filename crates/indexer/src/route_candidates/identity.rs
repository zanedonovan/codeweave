//! Stable ID for source-derived framework declarations. Lengths delimit each input field.
use anyhow::{ensure, Result};
use sha2::{Digest, Sha256};

/// Prefix is a fixed node category, not source text. The 128-bit hexadecimal suffix
/// follows the graph kernel's existing stable node-id width. This is not a security token.
pub fn bounded_framework_id(prefix: &str, parts: &[&str]) -> Result<String> {
    ensure!(
        !prefix.is_empty()
            && prefix.len() <= 24
            && prefix
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-'),
        "invalid framework identity category"
    );
    Ok(make(prefix, parts))
}
pub(super) fn make(prefix: &str, parts: &[&str]) -> String {
    let mut h = Sha256::new();
    h.update(b"codeweave/framework-node/v1\0");
    for p in std::iter::once(prefix).chain(parts.iter().copied()) {
        h.update((p.len() as u64).to_be_bytes());
        h.update(p.as_bytes());
    }
    let hex = format!("{:x}", h.finalize());
    format!("{prefix}:{}", &hex[..32])
}
pub(crate) fn mobile(
    path: &str,
    tag: &str,
    kind: &str,
    qual: &str,
    name: &str,
    l: u32,
    c: u32,
) -> String {
    let line = l.to_string();
    let col = c.to_string();
    let parts = [path, tag, qual, name, line.as_str(), col.as_str()];
    if 12 + parts.iter().map(|p| p.len()).sum::<usize>() <= 384 {
        return format!("mobile:{}", parts.join(":"));
    }
    make("mobile", &[kind, path, tag, qual, name, &line, &col])
}
