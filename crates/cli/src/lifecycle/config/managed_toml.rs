//! Pure bounded edits. Callers must establish ownership before replacing/removing any file entry.
use anyhow::{bail, ensure, Context, Result};
use std::ops::Range;
use toml_edit::{Array, Document, Item, Table, Value};

const LIMIT: usize = 1024 * 1024;
const INVALID: &str = "invalid or unsupported TOML; unmodified";

fn parse(s: &str) -> Result<Document<&str>> {
    ensure!(s.len() <= LIMIT, "configuration exceeds size limit");
    Document::parse(s).map_err(|_| anyhow::anyhow!("invalid TOML; unmodified"))
}
fn name(header: &str) -> Result<&str> {
    let s = header
        .strip_prefix("mcp_servers.")
        .context("expected managed MCP table")?;
    ensure!(
        !s.is_empty()
            && s.len() <= 128
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
        "invalid MCP table name"
    );
    Ok(s)
}
fn item<'a>(doc: &'a Document<&str>, header: &str) -> Result<Option<&'a Item>> {
    let id = name(header)?;
    let Some(parent) = doc.as_table().get("mcp_servers") else {
        return Ok(None);
    };
    let p = parent
        .as_table_like()
        .context("mcp_servers is not a table")?;
    let item = p.get(id);
    if let Some(t) = item {
        ensure!(t.is_table_like(), "existing codeweave entry is not a table");
    }
    Ok(item)
}
fn table<'a>(doc: &'a Document<&str>, header: &str) -> Result<Option<&'a Table>> {
    item(doc, header)?
        .map(|t| t.as_table().context(INVALID))
        .transpose()
}
pub(crate) fn standard_layout(s: &str, header: &str) -> Result<bool> {
    let d = parse(s)?;
    let current = item(&d, header)?;
    Ok(d.as_table()
        .get("mcp_servers")
        .is_none_or(|t| t.as_table().is_some_and(|t| !t.is_dotted()))
        && current.is_none_or(|i| {
            i.as_table()
                .is_some_and(|t| !t.is_dotted() && !t.is_implicit())
        }))
}
pub(crate) fn block(header: &str, command: &str, args: &[String]) -> Result<String> {
    name(header)?;
    let cmd = Value::from(command);
    let list = args.iter().map(String::as_str).collect::<Array>();
    Ok(format!("[{header}]\ncommand = {cmd}\nargs = {list}"))
}
// None means not installed. Extra/invalid fields are never evidence of ownership.
pub(crate) fn matches(s: &str, header: &str, exe: &str, args: &[String]) -> Result<Option<bool>> {
    let d = parse(s)?;
    Ok(item(&d, header)?.and_then(Item::as_table_like).map(|t| {
        t.len() == 2
            && t.get("command").and_then(Item::as_str) == Some(exe)
            && t.get("args").and_then(Item::as_array).is_some_and(|v| {
                v.iter()
                    .map(|x| x.as_str())
                    .eq(args.iter().map(|x| Some(x.as_str())))
            })
    }))
}
fn range(s: &str, t: &Table) -> Result<Range<usize>> {
    let header = t.span().context(INVALID)?;
    // Explicit, parser-recognized table, not a dotted assignment, inline
    // table, dynamically formatted key, or bracket-shaped string value.
    ensure!(
        !t.is_implicit()
            && !t.is_dotted()
            && s.get(header.clone()).is_some_and(|x| x.starts_with('[')),
        INVALID
    );
    let mut end = header.end;
    for (_, v) in t.iter() {
        ensure!(v.is_value(), INVALID);
        end = end.max(v.span().context(INVALID)?.end);
    }
    let start = s[..header.start].rfind('\n').map_or(0, |p| p + 1);
    ensure!(
        s[start..header.start]
            .bytes()
            .all(|b| matches!(b, b' ' | b'\t')),
        INVALID
    );
    // Keep trailing standalone comments and siblings verbatim. The parser
    // supplied value.end, so this never splits multiline arrays or strings.
    end += s[end..].find('\n').map_or(s.len() - end, |p| p + 1);
    while end < s.len() {
        let n = s[end..].find('\n').map_or(s.len(), |i| end + i + 1);
        if !s[end..n]
            .bytes()
            .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
        {
            break;
        }
        end = n;
    }
    Ok(start..end)
}
pub(crate) fn upsert(s: &str, header: &str, new: &str) -> Result<(String, &'static str)> {
    let original = parse(s)?;
    let replacement = parse(new)?;
    let tpl = table(&replacement, header)?.context(INVALID)?;
    let rg = range(new, tpl)?;
    ensure!(
        rg.start == 0
            && rg.end == new.len()
            && tpl.len() == 2
            && tpl.get("command").and_then(Item::as_str).is_some()
            && tpl
                .get("args")
                .and_then(Item::as_array)
                .is_some_and(|a| a.iter().all(|v| v.is_str())),
        INVALID
    );
    let result = if let Some(current) = table(&original, header)? {
        let r = range(s, current)?;
        if s[r.clone()].trim_end_matches(['\r', '\n']) == new {
            return Ok((s.to_owned(), "unchanged"));
        }
        let after = &s[r.end..];
        (
            format!(
                "{}{}\n{}{}",
                &s[..r.start],
                new,
                if after.is_empty() { "" } else { "\n" },
                after
            ),
            "replaced",
        )
    } else {
        // A TOML header only needs a line boundary. Avoid adding a blank
        // line to an already complete sibling block that would remain after undo.
        let sep = if s.is_empty() || s.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        (format!("{s}{sep}{new}\n"), "inserted")
    };
    parse(&result.0)?;
    Ok(result)
}
pub(crate) fn remove(s: &str, header: &str) -> Result<(String, &'static str)> {
    let original = parse(s)?;
    let Some(t) = table(&original, header)? else {
        return Ok((s.into(), "not-found"));
    };
    let mut copy = s.to_string();
    copy.replace_range(range(s, t)?, "");
    parse(&copy)?;
    Ok((copy, "removed"))
}
pub(crate) fn replace_command(
    s: &str,
    header: &str,
    old: &str,
    new: &str,
    args: &[String],
) -> Result<Option<String>> {
    match matches(s, header, old, args)? {
        None => Ok(None),
        Some(false) => bail!("existing codeweave entry differs; unmodified"),
        Some(true) => {
            let d = parse(s)?;
            let t = item(&d, header)?
                .and_then(Item::as_table_like)
                .context(INVALID)?;
            let r = t.get("command").and_then(Item::span).context(INVALID)?;
            let mut out = s.to_string();
            out.replace_range(r, &Value::from(new).to_string());
            ensure!(matches(&out, header, new, args)? == Some(true), INVALID);
            Ok(Some(out))
        }
    }
}
