//! Held package declaration evidence; not the installed SDK or resolution of npm.
use anyhow::{ensure, Result};
use cap_std::fs::Dir;
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Deserialize)]
struct Deps {
    zustand: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    dependencies: Option<Deps>,
    dev_dependencies: Option<Deps>,
    peer_dependencies: Option<Deps>,
    optional_dependencies: Option<Deps>,
    name: Option<String>,
    overrides: Option<serde_json::Value>,
    resolutions: Option<serde_json::Value>,
    pnpm: Option<serde_json::Value>,
}
fn version(s: &str) -> bool {
    let v = s.strip_prefix(['^', '~']).unwrap_or(s);
    let seg: Vec<_> = v.split('.').collect();
    !seg.is_empty()
        && seg.len() <= 3
        && seg[0] == "4"
        && seg[1..].iter().all(|p| {
            !p.is_empty()
                && (p == &"0" || !p.starts_with('0'))
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u32>().is_ok()
        })
}
fn declares(bytes: &[u8]) -> bool {
    let Ok(m) = serde_json::from_slice::<Manifest>(bytes) else {
        return false;
    };
    // Explicit overrides/resolutions (including pnpm-specific configuration)
    // can change the package identity implied by a declaration. This bounded
    // profile does not resolve them, nor a local package named like the SDK.
    if m.name.as_deref() == Some("zustand")
        || m.overrides.is_some()
        || m.resolutions.is_some()
        || m.pnpm.is_some()
        || [m.peer_dependencies, m.optional_dependencies]
            .into_iter()
            .flatten()
            .filter_map(|d| d.zustand)
            .any(|s| !version(&s))
    {
        return false;
    }
    let vals: Vec<_> = [m.dependencies, m.dev_dependencies]
        .into_iter()
        .flatten()
        .filter_map(|d| d.zustand)
        .collect();
    !vals.is_empty() && vals.iter().all(|v| version(v))
}
pub(super) fn scopes<'a>(
    dir: &Dir,
    paths: impl Iterator<Item = &'a str>,
) -> Result<BTreeMap<String, String>> {
    let mut seen = BTreeMap::<String, Option<bool>>::new();
    let mut result = BTreeMap::new();
    for path in paths {
        let mut root = path.rsplit_once('/').map_or("", |x| x.0);
        loop {
            let v = if let Some(v) = seen.get(root) {
                *v
            } else {
                ensure!(seen.len() < 4096, "Zustand package evidence budget");
                let v = crate::route_candidates::probe_declaration(
                    dir,
                    root,
                    "package.json",
                    declares,
                )?;
                seen.insert(root.into(), v);
                v
            };
            if let Some(ok) = v {
                if ok {
                    result.insert(path.to_owned(), root.to_owned());
                }
                break;
            }
            if root.is_empty() {
                break;
            }
            root = root.rsplit_once('/').map_or("", |x| x.0);
        }
    }
    Ok(result)
}
