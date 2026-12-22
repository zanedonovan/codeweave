use crate::{store::decode, Node};
use anyhow::{ensure, Result};
use rusqlite::{params, params_from_iter, Connection};
use std::collections::{BTreeMap, HashSet};

pub(crate) fn search(
    db: &Connection,
    repo: &str,
    q: &str,
    kind: Option<&str>,
    limit: usize,
) -> Result<Vec<Node>> {
    ensure!(q.len() <= 4096, "query exceeds 4096 bytes");
    let mut words = Vec::new();
    let mut token = String::new();
    let mut quoted = false;
    for c in q.chars() {
        if c == '"' {
            quoted = !quoted
        } else if c.is_whitespace() && !quoted {
            if !token.is_empty() {
                words.push(std::mem::take(&mut token))
            }
        } else {
            token.push(c)
        }
    }
    if !token.is_empty() {
        words.push(token)
    }
    let mut terms = Vec::new();
    let mut fields = BTreeMap::<&str, Vec<String>>::new();
    if let Some(k) = kind {
        fields
            .entry("kind")
            .or_default()
            .push(if k == "type" { "type_alias" } else { k }.into())
    }
    for word in words {
        if let Some((field, v)) = word.split_once(':') {
            let col = match field.to_ascii_lowercase().as_str() {
                "language" | "lang" => Some("language"),
                "kind" => Some("kind"),
                "path" => Some("path"),
                "name" => Some("name"),
                _ => None,
            };
            if let Some(col) = col {
                if !v.is_empty() {
                    fields.entry(col).or_default().push(v.into());
                    continue;
                }
            }
        }
        terms.push(word)
    }
    let mut bind = vec![repo.to_string()];
    let mut clauses = Vec::new();
    for (col, vs) in fields {
        let mut cond = Vec::new();
        for v in vs.into_iter().take(32) {
            bind.push(v);
            cond.push(match col {
                "name" | "path" => format!("instr(lower(n.{col}),lower(?))>0"),
                _ => format!("n.{col}=? COLLATE NOCASE"),
            })
        }
        clauses.push(format!(" AND ({})", cond.join(" OR ")))
    }
    let filters = clauses.concat();
    let text = terms.join(" ");
    let mut out: Vec<Node> = Vec::new();
    let mut seen = HashSet::new();
    fn run(
        db: &Connection,
        sql: String,
        bind: Vec<String>,
        limit: usize,
        out: &mut Vec<Node>,
        seen: &mut HashSet<String>,
    ) -> Result<()> {
        if out.len() >= limit {
            return Ok(());
        }
        let mut s = db.prepare(&sql)?;
        for row in s.query_map(params_from_iter(bind.iter()), |r| decode::<Node>(r.get(0)?))? {
            let n = row?;
            if seen.insert(n.id.clone()) {
                out.push(n);
                if out.len() >= limit {
                    break;
                }
            }
        }
        Ok(())
    }
    let sql = format!("SELECT n.data FROM node n WHERE n.repo=?{filters}");
    let order = format!(" ORDER BY n.path,n.start_line,n.id LIMIT {limit}");
    if !text.is_empty() {
        let mut a = bind.clone();
        a.extend([text.clone(), text.clone()]);
        run(
            db,
            format!("{sql} AND (n.name=? COLLATE NOCASE OR n.qname=?) {order}"),
            a,
            limit,
            &mut out,
            &mut seen,
        )?;
    }
    let tokens: Vec<_> = text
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
        run(db,format!("SELECT n.data FROM names JOIN node n ON n.rowid=names.rowid WHERE n.repo=?{filters} AND names MATCH ? ORDER BY bm25(names,8,2,1,6),n.path,n.start_line,n.id LIMIT {limit}"),a,limit,&mut out,&mut seen)?;
        if tokens.len() == 1 && out.len() < limit {
            bind.push(format!("%{}%", tokens[0]));
            run(
                db,
                format!("{sql} AND n.name LIKE ? {order}"),
                bind,
                limit,
                &mut out,
                &mut seen,
            )?;
        }
    } else if !filters.is_empty() {
        run(
            db,
            format!("{sql} {order}"),
            bind,
            limit,
            &mut out,
            &mut seen,
        )?;
    }
    out.sort_by_key(|n| looks_generated(&n.file_path));
    Ok(out)
}
fn looks_generated(path: &str) -> bool {
    let basename = path.rsplit('/').next().unwrap_or(path);
    const SUFFIXES: &[&str] = &[
        ".pb.go",
        ".pulsar.go",
        "_mock.go",
        "_mocks.go",
        "_pb2.py",
        "_pb2_grpc.py",
        "_pb2.pyi",
        ".pb.cc",
        ".pb.h",
        "Grpc.cs",
        ".g.cs",
        "OuterClass.java",
        "Grpc.java",
        ".pb.swift",
        ".g.dart",
        ".freezed.dart",
        ".pb.dart",
        ".pbgrpc.dart",
        ".chopper.dart",
        ".generated.rs",
        ".min.js",
        ".min.mjs",
    ];
    SUFFIXES.iter().any(|s| basename.ends_with(s))
        || basename.starts_with("mock_") && basename.ends_with(".go")
        || ["js", "ts", "jsx", "tsx"].iter().any(|ext| {
            basename.ends_with(&format!(".generated.{ext}"))
                || basename.ends_with(&format!(".gen.{ext}"))
        })
        || ["js", "ts"].iter().any(|ext| {
            basename.ends_with(&format!(".pb.{ext}")) || basename.ends_with(&format!("_pb.{ext}"))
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
    let common=" AND (?4 IS NULL OR path=?4 OR substr(path,-length(?4)-1)='/'||?4) AND (?5 IS NULL OR (start_line<=?5 AND end_line>=?5)) ORDER BY path,start_line,id LIMIT 65";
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
    let exact = execute("id=?2 OR name=?2 OR qname=?2 OR qname=?3")?;
    if !exact.is_empty() || !(symbol.contains("::") || symbol.contains('.')) {
        return Ok(exact);
    }
    execute("substr(qname,-length(?2)-2)='::'||?2 OR substr(qname,-length(?3)-2)='::'||?3")
}
