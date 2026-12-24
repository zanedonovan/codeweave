//! Only project-marker names are read. No project evaluation, source outside the indexed root,
//! project references, auto-discovery of DLLs or shell commands.
use super::*;
use std::path::Path;
pub(super) fn discover<'a>(
    dir: &Dir,
    paths: impl Iterator<Item = &'a String>,
) -> anyhow::Result<BTreeMap<String, String>> {
    let mut markers = BTreeMap::<String, Vec<String>>::new();
    let mut out = BTreeMap::new();
    for path in paths {
        let parent = Path::new(path).parent().unwrap_or(Path::new(""));
        for p in parent.ancestors() {
            let name = p.to_str().unwrap_or("");
            if !markers.contains_key(name) {
                let mut found = vec![];
                let entries = dir.read_dir(if name.is_empty() { Path::new(".") } else { p })?;
                for e in entries {
                    let e = e?;
                    let file = e.file_name();
                    if Path::new(&file)
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("csproj"))
                    {
                        if !e.file_type()?.is_file() {
                            found.push(String::new())
                        } else {
                            found.push(p.join(&file).to_string_lossy().to_string())
                        }
                    }
                }
                markers.insert(name.into(), found);
            }
            let m = &markers[name];
            if !m.is_empty() {
                if let [one] = &m[..] {
                    if !one.is_empty() {
                        out.insert(path.clone(), format!("project:{one}"));
                    }
                }
                break;
            }
            if name.is_empty() {
                out.insert(path.clone(), format!("directory:{}", parent.display()));
            }
        }
    }
    Ok(out)
}

/// Match an already known but unread/unadmitted C# path against the existing
/// source-only marker/directory scope. An ambiguous marker is not a new project.
pub(super) fn may_participate(scope: &str, path: &str) -> bool {
    let path = Path::new(path);
    if let Some(marker) = scope.strip_prefix("project:") {
        path.starts_with(Path::new(marker).parent().unwrap_or(Path::new("")))
    } else if let Some(dir) = scope.strip_prefix("directory:") {
        path.parent() == Some(Path::new(dir))
    } else {
        true
    }
}

/// Lossy/ambiguous marker spellings from the ordinary discovery are not
/// authority for the new strict source profile. Keep ordinary discovery intact.
pub(super) fn qualified_scope_name(scope: &str) -> bool {
    let path = scope
        .strip_prefix("project:")
        .or_else(|| scope.strip_prefix("directory:"));
    path.is_some_and(|p| {
        p.len() <= 4096
            && !p.contains('�')
            && Path::new(p)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
    })
}
