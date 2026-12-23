//! Reverse full components, including a terminal separator: suffix lookup is an
//! ordered prefix search, not an all-files scan for each shared `index.ts`.
use std::collections::{BTreeMap, BTreeSet};
fn key(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 1);
    for part in path.rsplit('/') {
        out.push_str(part);
        out.push('/');
    }
    out
}
pub(super) struct Suffixes<'a>(BTreeMap<String, &'a str>);
impl<'a> Suffixes<'a> {
    pub fn new(paths: &BTreeSet<&'a str>) -> Self {
        Self(paths.iter().map(|&p| (key(p), p)).collect())
    }
    pub fn unique(&self, rel: &str) -> Option<&'a str> {
        let prefix = key(rel);
        let mut matches = self
            .0
            .range::<str, _>((
                std::ops::Bound::Included(prefix.as_str()),
                std::ops::Bound::Unbounded,
            ))
            .take_while(|(k, _)| k.starts_with(&prefix));
        let (_, v) = matches.next()?;
        matches.next().is_none().then_some(*v)
    }
}
#[test]
fn suffixes_match_complete_literal_components_and_only_unique_paths() {
    let paths = BTreeSet::from([
        "a/suffix_/index.ts",
        "a/SUFFIX_/index.ts",
        "b/x/suffix_/index.ts",
        "c/prefix_suffix_/index.ts",
        "a/p%/index.ts",
        "other/index.tsx",
    ]);
    let ix = Suffixes::new(&paths);
    for (k, v) in [
        ("index.ts", None),
        ("suffix_/index.ts", None),
        ("SUFFIX_/index.ts", Some("a/SUFFIX_/index.ts")),
        ("x/suffix_/index.ts", Some("b/x/suffix_/index.ts")),
        ("uffix_/index.ts", None),
        ("p%/index.ts", Some("a/p%/index.ts")),
        ("INDEX.ts", None),
        ("index.tsx", Some("other/index.tsx")),
    ] {
        assert_eq!(ix.unique(k), v, "{k}")
    }
}
