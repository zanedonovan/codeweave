//! Package/header diagnostics only. A label shared by releases is never a graph identity.
use anyhow::{ensure, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScipHeader<'a> {
    pub scheme: &'a str,
    pub manager: &'a str,
    pub package_name: &'a str,
    pub version: &'a str,
    pub descriptor: &'a str,
    pub symbol_norm: String,
    pub package_norm: Option<String>,
}
const LIMIT: usize = 64 * 1024;
/// Header tokens preserve their wire spelling, including doubled spaces. Descriptor is opaque.
pub fn scip_header(symbol: &str) -> Option<ScipHeader<'_>> {
    if symbol.len() > LIMIT || symbol.starts_with("local ") || symbol.chars().any(char::is_control)
    {
        return None;
    }
    let mut rest = symbol;
    let mut token = || {
        let mut i = 0;
        loop {
            let at = i + rest[i..].find(' ')?;
            if rest.as_bytes().get(at + 1) == Some(&b' ') {
                i = at + 2;
                continue;
            }
            if at == 0 {
                return None;
            }
            let (field, next) = rest.split_at(at);
            rest = &next[1..];
            return Some(field);
        }
    };
    let scheme = token()?;
    let manager = token()?;
    let package_name = token()?;
    let version = token()?;
    if rest.is_empty() {
        return None;
    }
    let group = format!("{scheme} {manager} {package_name}");
    Some(ScipHeader {
        scheme,
        manager,
        package_name,
        version,
        descriptor: rest,
        symbol_norm: format!("{group} . {rest}"),
        package_norm: (package_name != ".").then_some(group),
    })
}
/// Stable diagnostic digest, not a key for joining compile-time references.
pub fn scip_grouping_digest(label: &str) -> Result<[u8; 32]> {
    ensure!(label.len() <= LIMIT, "SCIP diagnostic label exceeds limit");
    Ok(Sha256::digest(label.as_bytes()).into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_groups_preserve_wire_spelling_while_versioned_symbols_are_distinct() {
        let a = scip_header("scip-x crates my  lib v1 T#f().").unwrap();
        let b = scip_header("scip-x crates my  lib v2 T#f().").unwrap();
        assert_eq!(a.package_name, "my  lib");
        assert_eq!(a.package_norm.as_deref(), Some("scip-x crates my  lib"));
        assert_ne!(a.version, b.version);
        assert_eq!(
            scip_grouping_digest(&a.symbol_norm).unwrap(),
            scip_grouping_digest(&b.symbol_norm).unwrap()
        );
        assert_eq!(
            scip_header("scip-x x . . `a b`#f().").unwrap().package_norm,
            None
        );
        for bad in [
            "",
            "local 2",
            "a b c d",
            "a b c d ",
            "a b c d x\0",
            " a b c d",
        ] {
            assert!(scip_header(bad).is_none())
        }
        assert!(scip_grouping_digest(&"x".repeat(LIMIT + 1)).is_err());
    }
}
