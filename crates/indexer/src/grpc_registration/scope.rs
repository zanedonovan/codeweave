use super::*;
use std::path::Path;
pub(super) fn package<'a>(ms: &'a GoModules, path: &str) -> Option<(&'a str, String)> {
    let dir = Path::new(path).parent()?;
    let root = dir
        .ancestors()
        .find(|p| p.to_str().is_some_and(|s| ms.0.contains_key(s)))?;
    let (key, module) = ms.0.get_key_value(root.to_str()?)?;
    let relative = dir.strip_prefix(root).ok()?.to_str()?;
    Some((
        key,
        if relative.is_empty() {
            module.clone()
        } else {
            format!("{module}/{relative}")
        },
    ))
}
pub(super) fn checked_modules(dir: &Dir, ms: &GoModules) -> anyhow::Result<BTreeMap<String, bool>> {
    let mut out = BTreeMap::new();
    for root in ms.0.keys() {
        let r = Path::new(root);
        let mut indirect_environment = false;
        for path in r
            .ancestors()
            .map(|p| p.join("go.work"))
            .chain(std::iter::once(r.join("vendor")))
        {
            match dir.symlink_metadata(&path) {
                Ok(_) => indirect_environment = true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        }
        let text = crate::corpus::optional_text(dir, &r.join("go.mod"))?;
        let valid = text.as_deref().is_some_and(|s| {
            let mut block = false;
            let mut grpc = 0;
            let mut replaced = false;
            for l in s.lines() {
                let words = l
                    .split("//")
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .collect::<Vec<_>>();
                match words.as_slice() {
                    ["replace", ..] => replaced = true,
                    ["require", "("] => block = true,
                    [")"] => block = false,
                    ["require", GRPC, v] | [GRPC, v]
                        if (block || words[0] == "require") && v.starts_with("v1.") =>
                    {
                        grpc += 1
                    }
                    _ => (),
                }
            }
            !replaced && grpc == 1
        });
        out.insert(root.clone(), valid && !indirect_environment);
    }
    Ok(out)
}
