//! Deliberately small compilation-database language; unknown search modes are opaque.
use super::*;
use serde::Deserialize;
#[derive(Deserialize)]
struct Row {
    directory: String,
    file: String,
    arguments: Option<Vec<String>>,
    command: Option<String>,
}
fn word(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 2048
        && s.bytes().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, b'/' | b'.' | b'_' | b'+' | b'-' | b'=' | b':' | b' ')
        })
}
fn local(abs: &Path, wd: &str, s: &str) -> Option<String> {
    if s == "." {
        return Some(wd.into());
    }
    let p = Path::new(s);
    if p.is_absolute() {
        let r = p
            .strip_prefix(abs)
            .ok()?
            .to_str()?
            .replace(std::path::MAIN_SEPARATOR, "/");
        return (r.is_empty() || relative(&r)).then_some(r);
    }
    let s = s.strip_prefix("./").unwrap_or(s);
    relative(s).then(|| joined(wd, s))
}
/// Only an understood local root or an explicitly opaque outside/sysroot
/// spelling is admitted. Unknown relative syntax is not an external root.
fn system_root(abs: &Path, wd: &str, value: &str) -> Option<Option<String>> {
    if let Some(path) = local(abs, wd, value) {
        return Some(Some(path));
    }
    let p = Path::new(value);
    (value.starts_with('=') || (p.is_absolute() && !p.starts_with(abs))).then_some(None)
}

/// Adding local system directories may cause a real compiler to remove an
/// ordinary -I path if it denotes the same directory. Certify the narrower
/// non-aliased profile using only held local directory metadata.
fn qualify_system_roots(root: &Dir, mut search: Search) -> Option<Search> {
    if search.system.iter().all(Option::is_none) {
        // Preserve the established external-only policy. No local system
        // candidates depend on these opaque roots or on host defaults.
        search.system.clear();
        return Some(search);
    }
    if search.system.len() > MAX_ROOTS {
        return None;
    }
    let ordinary = search.quote.iter().chain(&search.normal);
    // An opaque system root could alias an ordinary root and change its
    // priority. Do not extend that mixed translation-unit profile.
    if search.system.iter().any(Option::is_none)
        && (!search.quote.is_empty() || !search.normal.is_empty())
    {
        return None;
    }
    let ordinary_names: BTreeSet<_> = ordinary.clone().flatten().collect();
    if search
        .system
        .iter()
        .flatten()
        .any(|path| ordinary_names.contains(path))
    {
        return None;
    }
    let mut system_names = BTreeSet::new();
    let ordinary_ids: Option<BTreeSet<_>> = ordinary
        .map(|p| held::directory_identity(root, p.as_deref()?))
        .collect();
    let ordinary_ids = ordinary_ids?;
    let mut system_ids = BTreeSet::new();
    for path in search.system.iter().flatten() {
        let id = held::directory_identity(root, path)?;
        if !system_names.insert(path) || ordinary_ids.contains(&id) || !system_ids.insert(id) {
            return None;
        }
    }
    Some(search)
}

fn parse_args(abs: &Path, wd: &str, file: &str, row: Row, root: &Dir) -> Option<Search> {
    let args = match (row.arguments, row.command) {
        (Some(args), None) => args,
        (None, Some(command))
            if command.len() <= 16384
                && command.bytes().all(|b| {
                    b == b' '
                        || (b.is_ascii_graphic()
                            && !matches!(
                                b,
                                b'\''
                                    | b'"'
                                    | b'\\'
                                    | b'$'
                                    | b';'
                                    | b'&'
                                    | b'|'
                                    | b'<'
                                    | b'>'
                                    | b'`'
                                    | b'('
                                    | b')'
                            ))
                }) =>
        {
            command
                .split_ascii_whitespace()
                .map(str::to_owned)
                .collect()
        }
        _ => return None,
    };
    if args.len() > 256 || !args.iter().all(|w| word(w)) {
        return None;
    }
    let mut a = args.iter().map(String::as_str);
    if !matches!(
        a.next()?,
        "cc" | "c++" | "gcc" | "g++" | "clang" | "clang++"
    ) {
        return None;
    }
    let mut selected = false;
    let mut search = Search::default();
    while let Some(w) = a.next() {
        if let Some((flag, rest)) = ["-iquote", "-isystem", "-I"]
            .into_iter()
            .find_map(|f| w.strip_prefix(f).map(|p| (f, p)))
        {
            let v = if rest.is_empty() { a.next()? } else { rest };
            if v.starts_with('-') || v.contains("..") {
                return None;
            }
            if flag == "-isystem" {
                search.system.push(system_root(abs, wd, v)?);
            } else {
                let dest = if flag == "-iquote" {
                    &mut search.quote
                } else {
                    &mut search.normal
                };
                dest.push(local(abs, wd, v));
                if dest.len() > MAX_ROOTS {
                    return None;
                }
            }
            continue;
        }
        if w == "-o" {
            let output = a.next()?;
            if local(abs, wd, output).is_none() {
                return None;
            }
            continue;
        }
        if w == "-c"
            || w.strip_prefix("-std=").is_some_and(|v| {
                matches!(
                    v,
                    "c89"
                        | "gnu89"
                        | "c90"
                        | "gnu90"
                        | "c99"
                        | "gnu99"
                        | "c11"
                        | "gnu11"
                        | "c17"
                        | "gnu17"
                        | "c23"
                        | "gnu23"
                        | "c++98"
                        | "gnu++98"
                        | "c++03"
                        | "gnu++03"
                        | "c++11"
                        | "gnu++11"
                        | "c++14"
                        | "gnu++14"
                        | "c++17"
                        | "gnu++17"
                        | "c++20"
                        | "gnu++20"
                        | "c++23"
                        | "gnu++23"
                )
            })
        {
            continue;
        }
        if !w.starts_with('-') && local(abs, wd, w).as_deref() == Some(file) && !selected {
            selected = true;
            continue;
        }
        return None;
    }
    if !selected {
        return None;
    }
    qualify_system_roots(root, search)
}
pub(super) fn parse(b: &[u8], abs: &Path, root: &Dir) -> Option<Configuration> {
    let rows = serde_json::from_slice::<Vec<Row>>(b).ok()?;
    if rows.len() > 4096 {
        return None;
    }
    let mut d = Configuration::default();
    for row in rows {
        let wd = local(abs, "", &row.directory)?;
        let file = local(abs, &wd, &row.file)?;
        let args = held::working_directory(root, &wd)
            .then(|| parse_args(abs, &wd, &file, row, root))
            .flatten();
        d.entries
            .entry(file)
            .and_modify(|v| *v = None)
            .or_insert(args);
    }
    Some(d)
}
