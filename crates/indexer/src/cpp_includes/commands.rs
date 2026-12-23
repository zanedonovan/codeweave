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
fn parse_args(abs: &Path, wd: &str, file: &str, row: Row) -> Option<Search> {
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
            if flag == "-isystem" && local(abs, wd, v).is_some() {
                return None;
            }
            if flag != "-isystem" {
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
    selected.then_some(search)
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
            .then(|| parse_args(abs, &wd, &file, row))
            .flatten();
        d.entries
            .entry(file)
            .and_modify(|v| *v = None)
            .or_insert(args);
    }
    Some(d)
}
