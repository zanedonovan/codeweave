//! Maven/Gradle markers are project boundaries only; no build file evaluation.
use cap_std::fs::Dir;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
fn source_set<'a>(project: &str, path: &'a str) -> &'a str {
    let path = path
        .strip_prefix(project)
        .unwrap_or(path)
        .trim_start_matches('/');
    let mut parts = path.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("src"), Some(set), Some("java" | "kotlin" | "resources")) => set,
        _ => "flat",
    }
}
pub(super) fn discover(
    dir: &Dir,
    paths: &BTreeSet<String>,
    unmarked: &mut BTreeSet<String>,
) -> anyhow::Result<BTreeMap<String, String>> {
    let mut markers = BTreeMap::<String, Option<bool>>::new();
    let mut scopes = BTreeMap::new();
    for path in paths {
        let parent = Path::new(path).parent().unwrap_or(Path::new(""));
        for p in parent.ancestors() {
            let key = p.to_str().unwrap_or("");
            if !markers.contains_key(key) {
                let mut identified = None;
                for mark in ["pom.xml", "build.gradle", "build.gradle.kts"] {
                    match dir.symlink_metadata(p.join(mark)) {
                        Ok(m) => {
                            identified = Some(m.is_file() && identified != Some(false));
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                        Err(e) => return Err(e.into()),
                    }
                }
                markers.insert(key.to_string(), identified);
            }
            if let Some(valid) = markers[key] {
                if valid {
                    scopes.insert(path.clone(), format!("{key}\0{}", source_set(key, path)));
                }
                break;
            }
            if key.is_empty() && path.ends_with(".java") {
                unmarked.insert(path.clone());
            }
        }
    }
    Ok(scopes)
}
