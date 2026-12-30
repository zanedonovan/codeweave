use crate::{store::decode, Node};
use anyhow::{ensure, Result};
use rusqlite::{params, params_from_iter, Connection};
use std::collections::HashSet;

pub(crate) fn search(
    db: &Connection,
    repo: &str,
    q: &str,
    kind: Option<&str>,
    limit: usize,
) -> Result<Vec<Node>> {
    Ok(search_scored(db, repo, q, kind, limit)?
        .into_iter()
        .map(|(n, _)| n)
        .collect())
}

/// A literal filename is an Explore-only choice in the selected read snapshot.
struct ExploreFilename<'a> {
    path: &'a str,
    stem: &'a str,
    removed_terms: Vec<&'a str>,
}

fn explore_filename<'a>(
    db: &Connection,
    repo: &str,
    raw: &'a str,
) -> Result<Option<ExploreFilename<'a>>> {
    // Use the ORIGINAL spelling. A qualified symbol such as widget:ts can
    // normalize to widget.ts, but it does not request the literal file.
    if raw.len() > 4096
        || raw.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, '\u{feff}' | ':' | '"' | '\'' | '`' | '\\')
        })
        || raw.split('/').any(|p| p.is_empty() || matches!(p, "." | ".."))
    {
        return Ok(None);
    }
    let (dir, basename) = raw.rsplit_once('/').unwrap_or(("", raw));
    let Some((stem, ext)) = basename.rsplit_once('.') else {
        return Ok(None);
    };
    // This slice is proved for short file extensions, not generic dotted
    // queries or long extensions (which upstream text search may retain).
    if stem.starts_with('.')
        || !stem.chars().any(char::is_alphanumeric)
        || !(1..=2).contains(&ext.len())
        || !ext.bytes().all(|c| c.is_ascii_alphanumeric())
    {
        return Ok(None);
    }
    let exact = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM file WHERE repo=?1 AND path=?2)",
        params![repo, raw],
        |r| r.get::<_, bool>(0),
    )?;
    let exact = exact
        || (dir.is_empty()
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM node WHERE repo=?1 AND kind='file' AND name=?2 COLLATE BINARY)",
                params![repo, basename],
                |r| r.get::<_, bool>(0),
            )?);
    if !exact {
        return Ok(None);
    }

    let mut seen = HashSet::new();
    let removed_terms = std::iter::once(ext)
        .chain(dir.split(|c: char| !c.is_alphanumeric()))
        .filter(|t| !t.is_empty() && seen.insert(t.to_ascii_lowercase()))
        .take(24)
        .collect();
    Ok(Some(ExploreFilename {
        path: raw,
        stem,
        removed_terms,
    }))
}

pub(crate) fn search_for_explore(
    db: &Connection,
    repo: &str,
    raw: &str,
    normalized: &str,
    limit: usize,
) -> Result<Vec<Node>> {
    let filename = explore_filename(db, repo, raw)?;
    Ok(search_scored_mode(db, repo, normalized, None, limit, filename.as_ref())?
        .into_iter()
        .map(|(node, _)| node)
        .collect())
}

/// Search evidence: exact identity, FTS5, substring, then bounded typo fallback only on a miss.
/// Scores express evidence within a stage, not probabilities or a total order across stages.
pub(crate) fn search_scored(
    db: &Connection,
    repo: &str,
    q: &str,
    kind: Option<&str>,
    limit: usize,
) -> Result<Vec<(Node, f64)>> {
    search_scored_mode(db, repo, q, kind, limit, None)
}

fn search_scored_mode(
    db: &Connection,
    repo: &str,
    q: &str,
    kind: Option<&str>,
    limit: usize,
    filename: Option<&ExploreFilename<'_>>,
) -> Result<Vec<(Node, f64)>> {
    ensure!(q.len() <= 4096, "query exceeds 4096 bytes");
    let parsed = crate::query_syntax::parse_native_query(q);
    let text = parsed.text;
    let fields = [
        ("kind", parsed.kinds),
        ("language", parsed.languages),
        ("path", parsed.path_filters),
        ("name", parsed.name_filters),
    ];
    let mut bind = vec![repo.to_string()];
    let mut clauses = Vec::new();
    if let Some(k) = kind {
        bind.push(if k == "type" { "type_alias" } else { k }.to_owned());
        clauses.push(" AND n.kind=? COLLATE NOCASE".to_owned());
    }
    for (col, vs) in fields {
        if vs.is_empty() {
            continue;
        }
        ensure!(vs.len() <= 32, "at most 32 {col} alternatives per query");
        let mut cond = Vec::new();
        for v in vs {
            bind.push(v);
            cond.push(match col {
                "name" | "path" => format!("instr(lower(n.{col}),lower(?))>0"),
                _ => format!("n.{col}=? COLLATE NOCASE"),
            })
        }
        clauses.push(format!(" AND ({})", cond.join(" OR ")))
    }
    let filters = clauses.concat();

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    fn run(
        db: &Connection,
        sql: String,
        bind: Vec<String>,
        limit: usize,
        out: &mut Vec<(Node, f64)>,
        seen: &mut HashSet<String>,
    ) -> Result<()> {
        if out.len() >= limit {
            return Ok(());
        }
        let mut s = db.prepare(&sql)?;
        for row in s.query_map(params_from_iter(bind.iter()), |r| {
            Ok((decode::<Node>(r.get(0)?)?, r.get::<_, f64>(1)?))
        })? {
            let (n, score) = row?;
            if seen.insert(n.id.clone()) {
                out.push((n, score));
                if out.len() >= limit {
                    break;
                }
            }
        }
        Ok(())
    }
    let plain = format!("FROM node n WHERE n.repo=?{filters}");
    let order = format!(" ORDER BY cg_generated(n.path),n.path,n.start_line,n.id LIMIT {limit}");
    if !text.is_empty() {
        let mut a = bind.clone();
        a.extend([text.clone(), text.clone(), text.replace('.', "::")]);
        run(
            db,
            format!("SELECT n.data,1.0 {plain} AND (n.name=? COLLATE NOCASE OR n.qname=? OR n.qname=?) {order}"),
            a,
            limit,
            &mut out,
            &mut seen,
        )?;
    }
    if let Some(filename) = filename {
        // Preserve actual exact declaration names for directory/extension
        // terms, but reserve the broad stem slots. File-node names themselves
        // include extensions, so neither file metadata nor paths are evidence
        // for this channel. The cap matches Explore's leading graph seeds.
        let mut a = bind.clone();
        a.extend(filename.removed_terms.iter().map(|t| (*t).to_owned()));
        let placeholders = vec!["?"; filename.removed_terms.len()].join(",");
        let name_limit = limit.min(8);
        run(
            db,
            format!(
                "SELECT n.data,0.9 {plain} AND n.kind NOT IN ('file','import','export','config_key') AND n.name COLLATE NOCASE IN ({placeholders}) ORDER BY cg_generated(n.path),n.path,n.start_line,n.id LIMIT {name_limit}"
            ),
            a,
            limit,
            &mut out,
            &mut seen,
        )?;
    }
    let tokens: Vec<_> = filename.map_or(text.as_str(), |f| f.stem)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .take(24)
        .collect();
    if !tokens.is_empty() {
        let mut a = bind.clone();
        a.push(
            tokens
                .iter()
                .map(|t| format!("\"{t}\"*"))
                .collect::<Vec<_>>()
                .join(" OR "),
        );
        // Directory components narrow explicit path priority, not the broad
        // lexical OR. Keep the concrete file's definitions ahead of other
        // stem matches before the bounded candidate limit.
        let filename_order = if let Some(f) = filename.filter(|f| f.path.contains('/')) {
            a.push(f.path.to_owned());
            "(n.path=?) DESC,"
        } else {
            ""
        };
        run(db,format!("SELECT n.data,-bm25(names,8,2,1,6) AS relevance FROM names JOIN node n ON n.rowid=names.rowid WHERE n.repo=?{filters} AND names MATCH ? ORDER BY {filename_order}cg_generated(n.path),relevance DESC,n.path,n.start_line,n.id LIMIT {limit}"),a,limit,&mut out,&mut seen)?;
        if filename.is_none() && tokens.len() == 1 && out.len() < limit {
            let mut substring_args = bind.clone();
            substring_args.insert(0, tokens[0].to_owned());
            substring_args.push(format!("%{}%", tokens[0]));
            run(
                db,
                format!("SELECT n.data,CASE WHEN instr(lower(n.name),lower(?))=1 THEN 0.9 ELSE 0.8 END {plain} AND n.name LIKE ? {order}"),
                substring_args,
                limit,
                &mut out,
                &mut seen,
            )?;
        }
        if let Some(threshold) =
            fuzzy_budget(&text).filter(|_| filename.is_none() && out.is_empty() && limit > 0)
        {
            let threshold = threshold.to_string();
            let sql=format!("WITH nameset AS MATERIALIZED(SELECT DISTINCT n.name {plain} AND length(n.name) BETWEEN 1 AND 66 ORDER BY n.name LIMIT 2048),
                hits AS MATERIALIZED(SELECT name,cg_distance(?,name,?) AS dist FROM nameset)
                SELECT n.data,(0.5/(1+hits.dist)) FROM hits JOIN node n ON n.name=hits.name WHERE n.repo=?{filters} AND hits.dist<=CAST(? AS INTEGER)
                ORDER BY hits.dist,cg_generated(n.path),n.path,n.start_line,n.id LIMIT {limit}");
            let mut fuzzy_args = bind.clone();
            fuzzy_args.extend([text.to_lowercase(), threshold.clone()]);
            fuzzy_args.extend(bind.clone());
            fuzzy_args.push(threshold);
            run(db, sql, fuzzy_args, limit, &mut out, &mut seen)?;
        }
    } else if text.is_empty() && !filters.is_empty() {
        run(
            db,
            format!("SELECT n.data,0.0 {plain} {order}"),
            bind,
            limit,
            &mut out,
            &mut seen,
        )?;
    }
    Ok(out)
}
fn fuzzy_budget(text: &str) -> Option<usize> {
    let len = text.encode_utf16().count();
    ((3..=64).contains(&len)
        && text.chars().next()?.is_alphabetic()
        && text.chars().all(|c| c.is_alphanumeric() || c == '_'))
    .then_some(if len <= 4 { 1 } else { 2 })
}
pub(crate) fn register_functions(db: &Connection) -> rusqlite::Result<()> {
    use rusqlite::functions::FunctionFlags;
    let flags = FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_INNOCUOUS
        | FunctionFlags::SQLITE_UTF8;
    db.create_scalar_function("cg_generated", 1, flags, |c| {
        Ok(crate::looks_generated(c.get_raw(0).as_str()?))
    })?;
    db.create_scalar_function("cg_distance", 3, flags, |c| {
        let q = c.get_raw(0).as_str()?;
        let name = c.get_raw(1).as_str()?;
        let budget = if c.get_raw(2).as_str()? == "1" { 1 } else { 2 };
        Ok(crate::query_syntax::bounded_edit_distance(q, &name.to_lowercase(), budget) as i64)
    })
}
pub(crate) fn definitions(
    db: &Connection,
    repo: &str,
    symbol: &str,
    file: Option<&str>,
    line: Option<u32>,
) -> Result<Vec<Node>> {
    let file = file.map(|x| x.strip_prefix("./").unwrap_or(x));
    let alternate = if symbol.contains("::") {
        symbol.replace("::", ".")
    } else {
        symbol.replace('.', "::")
    };
    let qualifier = RustName::parse(symbol);
    // A held exact repository path is an explicit file selection, even if
    // this symbol or line has no definition there. Decide using the file
    // inventory in the same read snapshot, not the matching node rows:
    // otherwise a nested suffix can silently supply a different definition.
    // Preserve the existing suffix lookup only when no exact file is held.
    let exact_file = if let Some(path) = file {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM file WHERE repo=?1 AND path=?2)",
            params![repo, path],
            |r| r.get::<_, bool>(0),
        )?
    } else {
        false
    };
    let file_filter = if exact_file {
        " AND path=?4"
    } else {
        " AND (?4 IS NULL OR path=?4 OR substr(path,-length(?4)-1)='/'||?4)"
    };
    let common = format!("{file_filter} AND (?5 IS NULL OR (start_line<=?5 AND end_line>=?5)) ORDER BY path,start_line,id LIMIT 65");
    let execute = |predicate: &str| -> Result<Vec<Node>> {
        let sql = format!("SELECT data FROM node WHERE repo=?1 AND ({predicate}){common}");
        let mut st = db.prepare_cached(&sql)?;
        let rows = st
            .query_map(params![repo, symbol, alternate, file, line], |r| {
                decode(r.get(0)?)
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    };
    if let Some(q) = qualifier {
        // Anchor on the indexed leaf name first. No search across every row's JSON,
        // no joins on matching filenames; the alias comes from the declared module tree.
        let alias = "json_extract(data,'$.metadata.declaredRustPath')";
        let pred = if q.anchored {
            format!("{alias}=?6")
        } else {
            format!("({alias}=?6 OR substr({alias},-length(?6)-2)='::'||?6)")
        };
        let identity = if q.anchored {
            "id=?2"
        } else {
            "id=?2 OR name=?2 OR qname=?2 OR qname=?3"
        };
        let sql=format!("SELECT data FROM node WHERE repo=?1 AND ({identity} OR (name=?7 AND language='rust' AND {pred})){common}");
        let mut st = db.prepare_cached(&sql)?;
        let rows = st
            .query_map(
                params![repo, symbol, alternate, file, line, q.canonical, q.leaf],
                |r| decode(r.get(0)?),
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if !rows.is_empty() || q.anchored {
            return Ok(rows);
        }
    } else {
        let exact = execute("id=?2 OR name=?2 OR qname=?2 OR qname=?3")?;
        if !exact.is_empty() {
            return Ok(exact);
        }
    }
    if !(symbol.contains("::") || symbol.contains('.')) {
        return Ok(Vec::new());
    }
    let suffix = execute("substr(qname,-length(?2)-2)='::'||?2 OR substr(qname,-length(?3)-2)='::'||?3")?;
    if !suffix.is_empty() {
        return Ok(suffix);
    }
    let Some((path, leaf)) = python_package_function_path(db, repo, symbol)? else {
        return Ok(suffix);
    };
    // Top-level ownership is proven by the exact indexed file and contains
    // relation. The fallback is structural navigation, not import execution.
    let sql = format!(
        "SELECT data FROM node WHERE repo=?1 AND (path=?6 AND language='python' AND kind='function' AND name=?7 AND qname=?7 AND EXISTS(SELECT 1 FROM edge e JOIN node f ON f.repo=e.repo AND f.id=e.src WHERE e.repo=node.repo AND e.dst=node.id AND e.kind='contains' AND f.kind='file' AND f.path=node.path)){common}"
    );
    let mut st = db.prepare_cached(&sql)?;
    let rows = st
        .query_map(params![repo, symbol, alternate, file, line, path, leaf], |r| decode(r.get(0)?))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // Never choose a first declaration in an ambiguous module.
    Ok(if rows.len() == 1 { rows } else { Vec::new() })
}

/// A dotted ordinary Python package/module/function spelling is eligible only
/// if the selected indexed repository contains the exact regular-package
/// chain and one unopposed ordinary .py module. No source or sys.path lookup.
fn python_package_function_path<'a>(
    db: &Connection,
    repo: &str,
    symbol: &'a str,
) -> Result<Option<(String, &'a str)>> {
    if symbol.len() > 4096 {
        return Ok(None);
    }
    let parts: Vec<_> = symbol.split('.').collect();
    let identifier = |part: &&str| {
        let mut chars = part.chars();
        chars
            .next()
            .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
            && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
    };
    if !(3..=65).contains(&parts.len())
        || !parts.iter().all(identifier)
        || parts[parts.len() - 2] == "__init__"
    {
        return Ok(None);
    }
    let mut st = db.prepare_cached(
        "SELECT EXISTS(SELECT 1 FROM file WHERE repo=?1 AND path=?2 AND (?3=0 OR language='python'))",
    )?;
    let mut held = |path: &str, python_only: bool| -> Result<bool> {
        Ok(st.query_row(params![repo, path, python_only], |r| r.get(0))?)
    };
    let mut prefix = String::new();
    for segment in &parts[..parts.len() - 2] {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(segment);
        if !held(&format!("{prefix}/__init__.py"), true)?
            || held(&format!("{prefix}.py"), false)?
            || held(&format!("{prefix}.pyi"), false)?
            || held(&format!("{prefix}/__init__.pyi"), false)?
        {
            return Ok(None);
        }
    }
    let module = parts[..parts.len() - 1].join("/");
    let path = format!("{module}.py");
    if !held(&path, true)?
        || held(&format!("{module}.pyi"), false)?
        || held(&format!("{module}/__init__.py"), false)?
        || held(&format!("{module}/__init__.pyi"), false)?
    {
        return Ok(None);
    }
    Ok(Some((path, parts[parts.len() - 1])))
}

struct RustName<'a> {
    canonical: String,
    leaf: &'a str,
    anchored: bool,
}
impl<'a> RustName<'a> {
    fn parse(symbol: &'a str) -> Option<Self> {
        let sep = if symbol.contains("::") {
            "::"
        } else if symbol.contains('/') {
            "/"
        } else {
            return None;
        };
        let mut parts: Vec<_> = symbol.split(sep).collect();
        if parts.len() < 2
            || parts.len() > 65
            || !parts.iter().all(|p| {
                let mut cs = p.chars();
                cs.next()
                    .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
                    && cs.all(|c| c == '_' || c.is_ascii_alphanumeric())
            })
        {
            return None;
        }
        let anchored = parts.first() == Some(&"crate");
        if anchored {
            parts.remove(0);
        }
        if parts
            .iter()
            .any(|k| matches!(*k, "super" | "self" | "crate"))
        {
            return None;
        }
        Some(Self {
            canonical: parts.join("::"),
            leaf: *parts.last()?,
            anchored,
        })
    }
}
