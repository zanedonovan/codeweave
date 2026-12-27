//! Presentation only: render the already-authorized indexed response without
//! another query, checkout read, or alteration of its typed JSON contract.
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use std::{collections::BTreeSet, fmt::Write as _};

mod adaptive;

const NODE_LIMIT: usize = 128 * 1024;
const EXPLORE_LIMIT: usize = 25_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub(crate) enum ResponseFormat {
    #[default]
    Json,
    Markdown,
}

pub(crate) fn number_lines() -> bool {
    std::env::var("SPANNERCG_EXPLORE_LINENUMS").as_deref() != Ok("0")
}

pub(crate) fn supports(tool: &str) -> bool {
    matches!(tool, "node" | "explore" | "callers" | "callees" | "impact")
}

pub(crate) fn render(tool: &str, value: &Value, numbers: bool) -> Result<String> {
    render_with_source(tool, value, numbers, false)
}

/// Only the operator-enabled local handler calls this entry point.
pub(crate) fn render_verified(tool: &str, value: &Value, numbers: bool) -> Result<String> {
    let grant = &value["verifiedCheckoutSource"];
    let verified = grant["scope"] == "selectedPrimaryBodies"
        && grant["revision"].as_str().is_some()
        && grant["revision"] == value["revision"];
    render_with_source(tool, value, numbers, verified)
}

fn render_with_source(tool: &str, value: &Value, numbers: bool, verified: bool) -> Result<String> {
    match tool {
        "node" => node(value, verified),
        "explore" => explore(value, numbers, verified),
        "callers" | "callees" | "impact" => traversal(value, tool),
        _ => bail!("Markdown is unavailable for this indexed operation"),
    }
}

fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

fn visible(s: &str, body: bool) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if body && matches!(c, '\n' | '\t') {
            out.push(c);
        } else if c.is_control()
            || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
        {
            write!(out, "\\u{{{:x}}}", c as u32).expect("String formatting cannot fail");
        } else {
            out.push(c);
        }
    }
    out
}

fn inline(s: &str) -> String {
    let mut out = String::new();
    for c in visible(s, false).chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\\' | '[' | ']' | '(' | ')' | '*' | '_' | '#' | '!' | '|' | '~' | '`' | '"' | '+'
            | '-' | '.' | ':' | '@' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn longest_backticks(s: &str) -> usize {
    s.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

fn span(s: &str) -> String {
    let body = visible(s, false);
    let delimiter = "`".repeat(longest_backticks(&body) + 1);
    let pad = if body.starts_with([' ', '`']) || body.ends_with([' ', '`']) {
        " "
    } else {
        ""
    };
    format!("{delimiter}{pad}{body}{pad}{delimiter}")
}

fn fenced(text: &str, lang: &str, numbers: bool) -> String {
    let body = if numbers {
        visible(text, true)
    } else {
        // Strip only the actual numbered-line prefix supplied by the index.
        text.split_inclusive('\n')
            .map(|line| match line.split_once('\t') {
                Some((n, rest)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => rest,
                _ => line,
            })
            .map(|line| visible(line, true))
            .collect::<String>()
    };
    let fence = "`".repeat((longest_backticks(&body) + 1).max(3));
    let lang = if lang.len() <= 24 && lang.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        lang
    } else {
        ""
    };
    let newline = if body.ends_with('\n') { "" } else { "\n" };
    format!("\n{fence}{lang}\n{body}{newline}{fence}\n\n")
}

fn key(v: &Value) -> (&str, &str) {
    (field(v, "repo"), field(v, "id"))
}

fn file_key(v: &Value) -> (&str, &str) {
    (field(v, "repo"), field(v, "filePath"))
}

fn text(code: &Value) -> Option<&str> {
    (code["available"] == true && code["withheld"] != true && code["origin"] == "indexedSnapshot")
        .then(|| code["text"].as_str())
        .flatten()
        .filter(|s| !s.is_empty())
}

fn authorized_body(code: &Value, verified: bool) -> bool {
    code["available"] == true && code["withheld"] != true
        && (code["origin"] == "indexedSnapshot"
            || verified && code["origin"] == "verifiedCheckout" && code["checkoutEvidence"] == "matched")
}
fn display_text(code: &Value, verified: bool) -> Option<&str> {
    authorized_body(code, verified).then(|| code["text"].as_str()).flatten().filter(|s| !s.is_empty())
}
fn verified_label(code: &Value, verified: bool, out: &mut String) {
    if authorized_body(code, verified) && code["origin"] == "verifiedCheckout" {
        out.push_str("Source: verified checkout sample at the indexed digest.\n");
    }
}
fn reason(code: &Value) -> String {
    inline(code["reason"].as_str().unwrap_or("not displayed"))
}

fn snapshot(v: &Value) -> String {
    let mut out = format!(
        "Snapshot: {} at {}\n",
        inline(field(v, "repo")),
        inline(field(v, "revision"))
    );
    if v["indexParseFailures"].as_object().is_some_and(|m| !m.is_empty()) {
        out.push_str("Index is partial: malformed source files were omitted. Missing symbols or relationships are not evidence of absence.\n");
    }
    if let Some(notice) = v["worktreeNotice"].as_str() {
        writeln!(out, "**Worktree notice:** {}", inline(notice))
            .expect("String formatting cannot fail");
    }
    if v.get("sourceFreshness").is_some() {
        out.push_str("Source freshness: sampled checkout files only; all graph locations and any displayed source refer to the indexed revision, not current live text. Unchecked locations may be shifted.\n");
    }
    out
}

fn freshness_note(v: &Value, repo: &str, path: &str) -> Option<&'static str> {
    let freshness = v.get("sourceFreshness")?;
    let result = if v["repo"] == repo {
        freshness["files"]
            .as_array()?
            .iter()
            .find(|f| f["path"] == path)
            .and_then(|f| f["checkout"].as_str())
    } else {
        None
    };
    Some(match result {
        Some("matched") => "Checkout bytes matched the indexed digest when sampled.",
        Some("drifted") => "File changed on disk after it was last indexed; line references may be shifted. Sync first.",
        Some("absent") => "Indexed file is absent from checkout; sync first.",
        _ => "Checkout freshness not inspected; source and locations are archived only.",
    })
}

fn revision<'a>(v: &'a Value, repo: &str) -> Result<&'a str> {
    v["revisions"][repo]
        .as_str()
        .context("missing displayed repository revision")
}

fn location(n: &Value) -> String {
    format!(
        "{}:{}–{}",
        span(field(n, "filePath")),
        n["startLine"],
        n["endLine"]
    )
}

/// Keep the inline path literal only for a deliberately narrow, bounded shape.
/// Everything else uses the same protected code spans as the dependency rows.
fn is_plain_dependency_path(path: &str) -> bool {
    path.len() <= 128
        && path.split('/').all(|segment| {
            let bytes = segment.as_bytes();
            bytes.first().is_some_and(u8::is_ascii_alphanumeric)
                && bytes.last().is_some_and(u8::is_ascii_alphanumeric)
                && bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'.')
                && !bytes.get(..4).is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"www."))
        })
}

fn file_dependencies(v: &Value, out: &mut String, header_at: usize) {
    // The existing 256-byte reserve also covers the final graph-metadata note.
    // Insert the header only after source and symbol budgeting, so its placement
    // does not change which source or symbol rows fit.
    const HEADER_LIMIT: usize = 192;
    let rows = v["localDependentFiles"].as_array();
    let complete = v["dependentFilesTruncated"] == false
        && rows.is_some_and(|rows| {
            rows.iter().all(|row| row.as_str().is_some_and(|path| !path.is_empty()))
        });
    let mut seen = BTreeSet::new();
    let deps: Vec<_> = rows
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|p| !p.is_empty() && seen.insert(*p))
        .collect();
    if let [path] = deps.as_slice() {
        if complete {
            let path = if is_plain_dependency_path(path) {
                (*path).to_owned()
            } else {
                span(path)
            };
            let header = format!("Indexed static dependency: used by 1 file: {path}\n");
            if header.len() <= HEADER_LIMIT && out.len() + 256 <= NODE_LIMIT {
                out.insert_str(header_at, &header);
                return;
            }
        }
    }

    let mut rendered = String::new();
    let mut shown = 0;
    for p in &deps {
        let line = format!("- {}\n", span(p));
        if out.len() + rendered.len() + line.len() + 256 > NODE_LIMIT {
            break;
        }
        rendered.push_str(&line);
        shown += 1;
    }
    let incomplete = !complete || shown < deps.len();
    let header = if incomplete && shown == 0 {
        "Indexed static dependencies: incomplete; no dependent paths displayed.\n".to_owned()
    } else {
        let at_least = if incomplete { "at least " } else { "" };
        let plural = if shown == 1 { "" } else { "s" };
        format!("Used by {at_least}{shown} indexed dependent file{plural} (static).\n")
    };
    out.insert_str(header_at, &header);
    if !rendered.is_empty() {
        out.push('\n');
        out.push_str(&rendered);
    }
}

fn node(v: &Value, verified: bool) -> Result<String> {
    let mut out = snapshot(v);
    if let Some(path) = v["file"].as_str() {
        writeln!(out, "\n**{}**", span(path))?;
        if let Some(note) = freshness_note(v, field(v, "repo"), path) {
            writeln!(out, "{note}")?;
        }
        let dependency_header_at = out.len();
        let c = &v["code"];
        if authorized_body(c, verified) {
            verified_label(c, verified, &mut out);
            if c["pastEnd"] == true {
                writeln!(
                    out,
                    "Offset is past the end of the indexed file ({} lines).",
                    c["totalLines"]
                )?;
            } else if let Some(body) = display_text(c, verified) {
                let block = fenced(body, "text", true);
                if out.len() + block.len() + 512 <= NODE_LIMIT {
                    writeln!(
                        out,
                        "Indexed lines {}–{} of {}.",
                        c["startLine"], c["endLine"], c["totalLines"]
                    )?;
                    out.push_str(&block);
                } else {
                    out.push_str(
                        "Source window omitted by render ceiling; use a smaller offset/limit.\n",
                    );
                }
                if c["byteTruncated"] == true {
                    out.push_str("Indexed window clipped by source budget.\n");
                }
                if c["complete"] != true {
                    out.push_str("This is not the complete indexed file.\n");
                }
            } else {
                out.push_str("No source lines displayed.\n");
            }
        } else if !c.is_null() {
            writeln!(out, "Source: {}.", reason(c))?;
        }
        if let Some(nodes) = v["nodes"].as_array() {
            validate_nodes(v, nodes)?;
            out.push_str("\n**Symbols**\n");
            let mut shown = 0;
            for n in nodes {
                let line = format!(
                    "- {} ({}) line {}\n",
                    inline(field(n, "name")),
                    inline(field(n, "kind")),
                    n["startLine"]
                );
                if out.len() + line.len() + 256 > NODE_LIMIT {
                    break;
                }
                out.push_str(&line);
                shown += 1;
            }
            if shown < nodes.len() || v["truncated"] == true {
                writeln!(
                    out,
                    "Displayed {shown} symbols; additional indexed symbols omitted."
                )?;
            }
        }
        file_dependencies(v, &mut out, dependency_header_at);
    } else if let Some(paths) = v["files"].as_array() {
        if paths.is_empty() {
            out.push_str("No indexed file matches.\n");
        } else {
            out.push_str("Multiple indexed file candidates; select an exact path.\n");
            let mut shown = 0;
            for path in paths.iter().filter_map(Value::as_str) {
                let line = format!("- {}\n", span(path));
                if out.len() + line.len() + 256 > NODE_LIMIT {
                    break;
                }
                out.push_str(&line);
                shown += 1;
            }
            if shown < paths.len() || v["truncated"] == true {
                out.push_str("Additional candidates omitted.\n");
            }
        }
    } else {
        let nodes = v["nodes"]
            .as_array()
            .context("missing indexed definitions")?;
        validate_nodes(v, nodes)?;
        if nodes.is_empty() {
            out.push_str("No indexed symbol matches.\n");
        } else {
            let mut blocks = Vec::new();
            let mut len = out.len();
            for n in nodes {
                let (repo, _) = key(n);
                let rev = revision(v, repo)?;
                let mut block = format!(
                    "\n**{} ({})**\n**Location:** {} (repo {} at {})\n",
                    inline(field(n, "name")),
                    inline(field(n, "kind")),
                    location(n),
                    inline(repo),
                    inline(rev)
                );
                if let Some(note) = freshness_note(v, repo, field(n, "filePath")) {
                    writeln!(block, "{note}")?;
                }
                let c = &n["code"];
                let local = verified && field(n, "repo") == field(v, "repo");
                if let Some(body) = display_text(c, local) {
                    verified_label(c, local, &mut block);
                    block.push_str(&fenced(body, field(n, "language"), true));
                    if c["byteTruncated"] == true {
                        block.push_str("Indexed snippet clipped by source budget.\n");
                    }
                } else {
                    writeln!(block, "Source: {}.", reason(c))?;
                }
                if len + block.len() + 1024 > NODE_LIMIT {
                    break;
                }
                len += block.len();
                blocks.push(block);
            }
            let partial = blocks.len() < nodes.len() || v["truncated"] == true;
            let name = field(&nodes[0], "name");
            if nodes.iter().all(|n| field(n, "name") == name) {
                writeln!(
                    out,
                    "{}{} definitions named \"{}\".",
                    if partial { "At least " } else { "" },
                    blocks.len(),
                    inline(name)
                )?;
            } else {
                writeln!(out, "{} returned definitions.", blocks.len())?;
            }
            if v["ambiguous"] == true {
                out.push_str("Ambiguous result; specify file or line.\n");
            }
            if partial {
                out.push_str("Additional indexed definitions omitted.\n");
            }
            for b in blocks {
                out.push_str(&b);
            }
        }
    }
    out.push_str("\nUse JSON for detailed graph metadata.\n");
    ensure!(
        out.len() <= NODE_LIMIT,
        "rendered node exceeds byte ceiling; narrow query"
    );
    Ok(out)
}

/// A separate presentation of one returned traversal, never a new graph walk.
fn traversal_group(v: &Value, g: &Value, tool: &str) -> Result<String> {
    let root = &g["root"];
    validate_nodes(v, std::slice::from_ref(root))?;
    let nodes = g["nodes"]
        .as_array()
        .filter(|a| a.len() <= 256)
        .context("missing or oversized traversal nodes")?;
    validate_nodes(v, nodes)?;
    ensure!(
        nodes.iter().all(|n| key(n) != key(root)),
        "traversal root repeated among related nodes"
    );
    let edges = g["edges"]
        .as_array()
        .filter(|a| a.len() <= 1024)
        .context("missing or oversized traversal edges")?;
    let truncated = g["truncated"]
        .as_bool()
        .context("missing traversal bound")?;
    let lookup = |k| {
        std::iter::once(root)
            .chain(nodes.iter())
            .find(|n| key(n) == k)
    };
    let mut block = format!(
        "\n**{} ({})** — {} (repo {} at {})\n",
        span(field(root, "qualifiedName")),
        inline(field(root, "kind")),
        location(root),
        inline(field(root, "repo")),
        inline(revision(v, field(root, "repo"))?)
    );
    let lower = if truncated { "at least " } else { "" };
    if tool == "impact" {
        writeln!(
            block,
            "Indexed static traversal affects {lower}{} symbols (runtime impact unverified).",
            nodes.len()
        )?;
    } else {
        writeln!(
            block,
            "{lower}{} related indexed symbols (static evidence).",
            nodes.len()
        )?;
    }
    for n in nodes {
        let depth = n["depth"].as_u64().context("missing traversal depth")?;
        writeln!(
            block,
            "- {} ({}) (repo {} at {}; depth {depth})",
            span(field(n, "qualifiedName")),
            location(n),
            inline(field(n, "repo")),
            inline(revision(v, field(n, "repo"))?)
        )?;
    }
    for e in edges {
        let f = lookup(key(&e["from"])).context("missing traversal edge source")?;
        let t = lookup(key(&e["to"])).context("missing traversal edge target")?;
        let kind = field(e, "kind");
        let provenance = field(e, "provenance");
        ensure!(
            !kind.is_empty() && !provenance.is_empty(),
            "missing traversal edge type or provenance"
        );
        write!(
            block,
            "- {} → {} [{}; {}{}]",
            endpoint(f),
            endpoint(t),
            inline(kind),
            inline(provenance),
            e["semantics"]
                .as_str()
                .map(|s| format!("; {}", inline(s)))
                .unwrap_or_default()
        )?;
        if let (Some(line), Some(column)) =
            (e["line"].as_u64().filter(|n| *n > 0), e["column"].as_u64())
        {
            write!(
                block,
                " @ {}:{line}:{column} (zero-based column)",
                span(field(f, "filePath"))
            )?;
        }
        block.push('\n');
    }
    if truncated {
        block.push_str("Bounded traversal: additional indexed evidence may be omitted.\n");
    }
    Ok(block)
}

fn traversal(v: &Value, tool: &str) -> Result<String> {
    let mut out = snapshot(v);
    out.push_str("Static indexed evidence; absence is not proof of no runtime dependency.\n");
    if v["found"] == false {
        ensure!(
            v["matches"].as_array().is_some_and(Vec::is_empty)
                && v.get("groups").is_none()
                && v.get("root").is_none(),
            "invalid traversal miss"
        );
        let message = match field(v, "reason") {
            "no definition matched the selected file" => {
                "No definition matched the selected file; no wider lookup was performed."
            }
            _ => "No indexed definition matches.",
        };
        writeln!(out, "{message}")?;
    } else {
        let grouped = v.get("groups").is_some();
        let gs = if grouped {
            ensure!(
                v["ambiguous"] == true && v["found"] == true,
                "missing ambiguous traversal status"
            );
            v["groups"]
                .as_array()
                .filter(|g| !g.is_empty() && g.len() <= 8)
                .context("invalid traversal groups")?
                .as_slice()
        } else {
            std::slice::from_ref(v)
        };
        let matches = if grouped {
            let m = v["matches"]
                .as_array()
                .filter(|a| a.len() >= gs.len() && a.len() <= 64)
                .context("missing traversal matches")?;
            validate_nodes(v, m)?;
            Some(m)
        } else {
            None
        };
        let mut roots = BTreeSet::new();
        let mut blocks = Vec::new();
        let mut bytes = out.len();
        let mut bounded = v["truncated"]
            .as_bool()
            .context("missing traversal bound")?;
        for g in gs {
            let root = &g["root"];
            ensure!(
                roots.insert(key(root)) && matches.is_none_or(|m| m.contains(root)),
                "duplicate or unmatched traversal root"
            );
            let block = traversal_group(v, g, tool)?;
            bounded |= g["truncated"] == true;
            if bytes + block.len() + 512 > NODE_LIMIT {
                bounded = true;
                break;
            }
            bytes += block.len();
            blocks.push(block);
        }
        if grouped {
            let partial = blocks.len() < gs.len()
                || matches.is_some_and(|m| m.len() > gs.len())
                || v["groupsTruncated"] != false
                || v["matchesTruncated"] != false;
            bounded |= partial;
            writeln!(
                out,
                "{}{} distinct definitions displayed separately.",
                if partial { "At least " } else { "" },
                blocks.len()
            )?;
        }
        for block in blocks {
            out.push_str(&block);
        }
        if bounded {
            out.push_str("Bounded result: additional indexed definitions or evidence omitted.\n");
        }
    }
    out.push_str("\nUse JSON for detailed graph metadata.\n");
    ensure!(
        out.len() <= NODE_LIMIT,
        "rendered traversal exceeds byte ceiling; narrow query"
    );
    Ok(out)
}

type Group<'a> = Vec<&'a Value>;
fn validate_nodes(v: &Value, nodes: &[Value]) -> Result<()> {
    let mut identities = BTreeSet::new();
    for n in nodes {
        let (repo, id) = key(n);
        ensure!(
            !repo.is_empty() && !id.is_empty() && !field(n, "filePath").is_empty(),
            "missing indexed node identity"
        );
        ensure!(
            identities.insert((repo, id)),
            "duplicate indexed node identity"
        );
        revision(v, repo)?;
        ensure!(
            n["startLine"].is_u64() && n["endLine"].is_u64(),
            "missing indexed node coordinates"
        );
    }
    Ok(())
}

fn groups(v: &Value) -> Result<Vec<Group<'_>>> {
    let mut out: Vec<Group<'_>> = Vec::new();
    let nodes = v["nodes"].as_array().context("missing explore nodes")?;
    validate_nodes(v, nodes)?;
    for n in nodes {
        if let Some(g) = out.iter_mut().find(|g| file_key(g[0]) == file_key(n)) {
            g.push(n);
        } else {
            out.push(vec![n]);
        }
    }
    Ok(out)
}

fn declared(v: &Value) -> bool {
    matches!(
        field(v, "kind"),
        "module"
            | "class"
            | "struct"
            | "interface"
            | "trait"
            | "protocol"
            | "function"
            | "method"
            | "constructor"
            | "property"
            | "field"
            | "variable"
            | "constant"
            | "enum"
            | "enum_member"
            | "type_alias"
            | "namespace"
            | "parameter"
            | "component"
    )
}

fn explore(v: &Value, numbers: bool, verified: bool) -> Result<String> {
    let groups = groups(v)?;
    // Underlying source snippets are already constrained by sourceByteBudget.
    // Presentation overhead and safety escapes are governed by a separate total.
    let limit = usize::try_from(
        v["outputByteBudget"]
            .as_u64()
            .context("missing output budget")?,
    )?;
    ensure!(
        limit > 0 && limit <= EXPLORE_LIMIT,
        "invalid explore budget"
    );
    let mut count = groups.len();
    let mut links = true;
    let has_witnesses = v.get("staticFlow").is_some()
        || v.get("eventDispatch").is_some()
        || adaptive::Spine::from_result(v, verified).is_some();
    let mut witnesses = has_witnesses;
    let has_blast = v["blastRadius"]["groups"]
        .as_array()
        .is_some_and(|g| !g.is_empty())
        || v["blastRadius"]["truncated"] == true;
    let mut blast = has_blast;
    let has_dynamic = v["dynamicSites"].as_array().is_some_and(|s| !s.is_empty());
    let mut dynamic = has_dynamic;
    loop {
        let result = explore_view_with_source(
            v,
            &groups[..count],
            numbers,
            links,
            witnesses,
            blast,
            dynamic,
            verified,
            count < groups.len()
                || (!dynamic && has_dynamic)
                || (!blast && has_blast)
                || !links
                || (!witnesses && has_witnesses),
        )?;
        if result.len() <= limit {
            return Ok(result);
        }
        if dynamic {
            dynamic = false;
        } else if blast {
            blast = false;
        } else if witnesses {
            witnesses = false;
        } else if links {
            links = false;
        } else {
            ensure!(count > 0, "rendered snapshot metadata exceeds byte ceiling");
            count -= 1;
        }
    }
}

// Existing pure renderer tests exercise the archive-only projection.
#[cfg(test)]
fn explore_view(v: &Value, groups: &[Group<'_>], numbers: bool, links: bool,
    witnesses: bool, blast: bool, dynamic: bool, pruned: bool) -> Result<String> {
    explore_view_with_source(v, groups, numbers, links, witnesses, blast, dynamic, false, pruned)
}

fn explore_view_with_source(
    v: &Value,
    groups: &[Group<'_>],
    numbers: bool,
    links: bool,
    witnesses: bool,
    blast: bool,
    dynamic: bool,
    verified: bool,
    pruned: bool,
) -> Result<String> {
    let visible_nodes: Vec<_> = groups.iter().flatten().copied().collect();
    let source_files = groups
        .iter()
        .filter(|g| g.iter().any(|n| display_text(&n["code"], verified && field(n, "repo") == field(v, "repo")).is_some()))
        .count();
    let symbols = visible_nodes
        .iter()
        .filter(|n| declared(n) && display_text(&n["code"], verified && field(n, "repo") == field(v, "repo")).is_some())
        .map(|n| key(n))
        .collect::<BTreeSet<_>>()
        .len();
    let mut out = format!("Found {symbols} symbols across {source_files} files. (Displayed source only.)\n\n{}Displayed {} indexed entries across {} file groups, including metadata without source.\nStatic indexed evidence; not proof of runtime behavior.\n",
        snapshot(v), visible_nodes.len(), groups.len());
    if pruned || v["truncated"] == true {
        out.push_str("Bounded result: additional indexed evidence or source was omitted.\n");
    }
    let adaptive = adaptive::Spine::from_result(v, verified);
    let mut projected = false;
    for g in groups {
        let (repo, path) = file_key(g[0]);
        let rev = revision(v, repo)?;
        let body = g.iter().any(|n| display_text(&n["code"], verified && field(n, "repo") == field(v, "repo")).is_some());
        let projection = adaptive.as_ref().and_then(|spine| spine.group(v, g));
        if let Some(projection) = &projection {
            projected = true;
            writeln!(
                out,
                "\n**{}** {} (repo {} at {})",
                span(path), projection.label(), inline(repo), inline(rev)
            )?;
            if projection.omission() {
                out.push_str("Some unselected indexed member signatures are not displayed.\n");
            }
        } else if body {
            writeln!(
                out,
                "\n**{}** — **Source Code** (repo {} at {})",
                span(path),
                inline(repo),
                inline(rev)
            )?;
        } else {
            writeln!(
                out,
                "\nIndexed symbols without displayed source: {} (repo {} at {})",
                span(path),
                inline(repo),
                inline(rev)
            )?;
        }
        if let Some(note) = freshness_note(v, repo, path) {
            writeln!(out, "{note}")?;
        }
        for n in g {
            writeln!(
                out,
                "- {} ({}) lines {}–{}",
                inline(field(n, "name")),
                inline(field(n, "kind")),
                n["startLine"],
                n["endLine"]
            )?;
            let c = &n["code"];
            let local = verified && field(n, "repo") == field(v, "repo");
            if let Some(s) = display_text(c, local) {
                verified_label(c, local, &mut out);
                out.push_str(&fenced(s, field(n, "language"), numbers));
                if c["byteTruncated"] == true {
                    out.push_str("Indexed snippet clipped by source budget.\n");
                }
            } else if let Some(projection) = &projection {
                if !projection.render_member(n, &mut out)? {
                    writeln!(out, "  Source: {}", reason(c))?;
                }
            } else {
                writeln!(out, "  Source: {}", reason(c))?;
            }
        }
    }
    if dynamic {
        dynamic_boundaries(v, &visible_nodes, verified, &mut out)?;
    }
    if blast {
        blast_radius(v, &visible_nodes, &mut out)?;
    }
    if witnesses {
        static_flow(v, &visible_nodes, &mut out)?;
        if let Some(spine) = adaptive.filter(|_| projected) {
            spine.render(&visible_nodes, &mut out)?;
        }
    }
    if links {
        relationships(v, &visible_nodes, &mut out, witnesses)?;
    }
    const FOOTER: &str = "\nUse JSON for detailed graph metadata and call-path witnesses.\n";
    // A presentation-only hint must not displace any already selected output.
    if !verified {
        if let Some(hint) = interface_family_hint(v, &visible_nodes) {
            if v["outputByteBudget"].as_u64().is_some_and(|limit| {
                (out.len() + hint.len() + FOOTER.len()) as u64 <= limit
            }) {
                out.push_str(&hint);
            }
        }
    }
    out.push_str(FOOTER);
    Ok(out)
}

fn interface_family_hint(v: &Value, nodes: &[&Value]) -> Option<String> {
    let f = &v["interfaceFamily"];
    let repo = field(v, "repo");
    if f["runtimeVerified"] != false
        || f["repo"] != repo
        || f["revision"] != revision(v, repo).ok()?
        || f["revision"] != v["revision"]
        || f["scope"] != "same-file direct indexed TypeScript implements declarations only"
    {
        return None;
    }
    let count = f["declaredClassCount"].as_u64()?;
    let samples = f["samples"].as_array()?;
    if !(8..=64).contains(&count)
        || f["uniqueIndexedDirectMethodCount"] != count
        || !(2..=8).contains(&samples.len())
        || samples.len() as u64 > count
        || f["samplesTruncated"] != (count > samples.len() as u64)
    {
        return None;
    }
    let owner = &f["interface"];
    let name = blast_field(owner, "qualifiedName", 1024)?;
    let path = blast_field(owner, "filePath", 4096)?;
    let signature_id = blast_field(f, "signatureId", 1024)?;
    let signature = nodes.iter().copied().find(|n| key(n) == (repo, signature_id))?;
    let method = blast_field(signature, "name", 256)?;
    if owner["kind"] != "interface"
        || signature["kind"] != "method"
        || signature["declarationOnly"] != true
        || signature["runtimeVerified"] != false
        || signature["filePath"] != path
        || signature["qualifiedName"] != format!("{name}::{method}")
    {
        return None;
    }
    let mut hint = format!(
        "\n**Interface dispatch (indexed declaration family; runtime unverified)**\n- {} — **{count}** indexed classes declaring `implements` for {}, each with an indexed direct same-name member. Same-file declarations only, not resolved call targets or signature compatibility.\n",
        span(method), span(name)
    );
    let mut seen = BTreeSet::new();
    for sample in samples {
        let id = blast_field(sample, "id", 1024)?;
        let qualified = blast_field(sample, "qualifiedName", 1024)?;
        let line = sample["startLine"].as_u64().filter(|n| *n > 0)?;
        if id == signature_id || !seen.insert(id) || sample["filePath"] != path
            || !nodes.iter().any(|n| {
                key(n) == (repo, id)
                    && n["kind"] == "method"
                    && n["name"] == method
                    && n["filePath"] == path
                    && n["qualifiedName"] == qualified
                    && n["startLine"] == line
            })
        {
            return None;
        }
        writeln!(hint, "  - {} ({}:{line})", span(qualified), span(path)).ok()?;
    }
    if count > samples.len() as u64 {
        hint.push_str("  Further indexed members omitted from this sample.\n");
    }
    Some(hint)
}

fn visible_callable<'a>(
    visible: &[&'a Value],
    repo: &str,
    id: &str,
    path: &str,
) -> Option<&'a Value> {
    visible.iter().copied().find(|n| {
        key(n) == (repo, id)
            && field(n, "filePath") == path
            && matches!(field(n, "kind"), "function" | "method")
    })
}

fn verified_dynamic_body(node: &Value) -> Option<&str> {
    let code = &node["code"];
    if code["origin"] != "verifiedCheckout"
        || code["checkoutEvidence"] != "matched"
        || code["byteTruncated"] != false
        || code["startLine"] != node["startLine"]
        || code["endLine"] != node["endLine"]
    {
        return None;
    }
    let body = display_text(code, true)?;
    let start = node["startLine"].as_u64()?;
    let end = node["endLine"].as_u64()?;
    if start == 0 || body.len() > 3200 {
        return None;
    }
    let mut count = 0u64;
    for line in body.lines() {
        let (number, _) = line.split_once('\t')?;
        let row = start.checked_add(count)?;
        if number.parse::<u64>().ok() != Some(row) || row > end {
            return None;
        }
        count += 1;
    }
    (count == end.checked_sub(start)?.checked_add(1)?).then_some(body)
}

fn verified_dynamic_position(body: &str, line: u64, column: u64) -> bool {
    body.lines().any(|numbered| {
        let Some((number, source)) = numbered.split_once('\t') else { return false };
        if number.parse::<u64>().ok() != Some(line) {
            return false;
        }
        let mut offset = 0u64;
        for c in source.chars() {
            if offset == column {
                return true;
            }
            offset += c.len_utf16() as u64;
        }
        false
    })
}

fn dynamic_boundaries(
    v: &Value,
    visible: &[&Value],
    verified: bool,
    out: &mut String,
) -> Result<()> {
    let repo = field(v, "repo");
    let Some(sites) = v["dynamicSites"].as_array().filter(|s| s.len() <= 4) else {
        return Ok(());
    };
    let mut block = String::new();
    for site in sites {
        if site["repo"] != repo || site["evidence"] != "source syntax only; not a call edge" {
            continue;
        }
        if verified {
            if site["sourceOrigin"] != "verifiedCheckout"
                || site["checkoutEvidence"] != "matched"
                || site["revision"] != v["revision"]
            {
                continue;
            }
        } else if site.get("sourceOrigin").is_some()
            || site.get("checkoutEvidence").is_some()
            || site.get("revision").is_some()
        {
            continue;
        }
        let form = match site["form"].as_str() {
            Some("computed-call") => "computed member call",
            Some("var-key-dispatch") => "variable-key dispatch syntax",
            Some("getattr-call" | "getattr-assign") => "getattr syntax",
            Some("ruby-send") => "Ruby send syntax",
            Some("typed-bus") => "typed bus syntax",
            Some("reflection") => "reflection syntax",
            _ => continue,
        };
        let (Some(id), Some(path), Some(line), Some(col)) = (
            site["ownerId"].as_str().filter(|x| !x.is_empty()),
            site["filePath"]
                .as_str()
                .filter(|x| !x.is_empty() && x.len() <= 1024),
            site["line"].as_u64().filter(|n| *n > 0),
            site["column"].as_u64(),
        ) else {
            continue;
        };
        let Some(n) = visible_callable(visible, repo, id, path) else {
            continue;
        };
        let c = &n["code"];
        let body = if verified {
            verified_dynamic_body(n).filter(|body| verified_dynamic_position(body, line, col))
        } else {
            text(c)
        };
        if body.is_none()
            || c["byteTruncated"] != false
            || c["startLine"] != n["startLine"]
            || c["endLine"] != n["endLine"]
            || !matches!((n["startLine"].as_u64(), n["endLine"].as_u64()), (Some(a), Some(b)) if (a..=b).contains(&line))
        {
            continue;
        }
        let literal = match (site.get("key"), site.get("keyBasis")) {
            (None, None) => None,
            (Some(k), Some(b)) => match (k.as_str(), b.as_str()) {
                (Some(k), Some(b @ ("literal spelling" | "literal prefix" | "type spelling")))
                    if !k.is_empty()
                        && k.len() <= 96
                        && k.bytes()
                            .all(|x| x.is_ascii_alphanumeric() || b"_$-.:".contains(&x)) =>
                {
                    Some((k, b))
                }
                _ => continue,
            },
            _ => continue,
        };
        let name = field(n, "name");
        if name.is_empty() || name.len() > 256 {
            continue;
        }
        write!(
            block,
            "- {} — {form} at {} (zero-based column)",
            span(name),
            span(&format!("{path}:{line}:{col}"))
        )?;
        if let Some((k, b)) = literal {
            write!(block, "; {b} {}", span(k))?;
        }
        if let Some(more) = site["moreSites"]
            .as_u64()
            .filter(|n| (1..=10_000).contains(n))
        {
            write!(block, "; {more} further matching syntax site(s)")?;
        }
        block.push('\n');
        if literal.is_some() {
            if let Some([peer]) = site["lexicalSuggestions"].as_array().map(Vec::as_slice) {
                let (pid, pname, pfile) = (
                    field(peer, "id"),
                    field(peer, "name"),
                    field(peer, "filePath"),
                );
                if peer["basis"] == "named in query; lexical match only"
                    && !pid.is_empty()
                    && pid != id
                    && !pname.is_empty()
                    && pname.len() <= 256
                    && !pfile.is_empty()
                    && pfile.len() <= 1024
                    && visible_callable(visible, repo, pid, pfile)
                        .is_some_and(|m| {
                            field(m, "name") == pname
                                && (!verified || verified_dynamic_body(m).is_some())
                        })
                {
                    writeln!(
                        block,
                        "  - Named lexical match: {} ({}) — not a resolved target.",
                        span(pname),
                        span(pfile)
                    )?;
                }
            }
        }
    }
    if !block.is_empty() {
        if verified {
            out.push_str("\n**Dynamic boundaries (verified checkout syntax at indexed digest; not resolved targets)**\n");
        } else {
            out.push_str("\n**Dynamic boundaries (indexed syntax; not resolved targets)**\n");
        }
        out.push_str(&block);
    }
    Ok(())
}

struct BlastSite<'a> {
    caller: &'a str,
    callee: &'a str,
    file: &'a str,
    name: &'a str,
    line: u64,
    col: u64,
    provenance: &'a str,
}

fn blast_field<'a>(v: &'a Value, key: &str, max: usize) -> Option<&'a str> {
    v[key].as_str().filter(|s| !s.is_empty() && s.len() <= max)
}

fn blast_site(v: &Value, qualified: bool) -> Option<BlastSite<'_>> {
    let provenance = blast_field(v, "provenance", 64)?;
    if !matches!(provenance, "heuristic" | "scip" | "tree-sitter")
        || (provenance == "heuristic" && !qualified)
    {
        return None;
    }
    Some(BlastSite {
        caller: blast_field(v, "callerId", 1024)?,
        callee: blast_field(v, "calleeId", 1024)?,
        file: blast_field(v, "callerFile", 1024)?,
        name: blast_field(v, "callerName", 256)?,
        line: v["line"]
            .as_u64()
            .filter(|n| *n > 0 && *n <= u64::from(u32::MAX))?,
        col: v["column"].as_u64().filter(|n| *n <= u64::from(u32::MAX))?,
        provenance,
    })
}

fn blast_group(
    g: &Value,
    visible: &[&Value],
    repo: &str,
    qualified: bool,
    truncated: bool,
) -> Option<String> {
    let root = blast_field(g, "rootId", 1024)?;
    let name = blast_field(g, "name", 256)?;
    let file = blast_field(g, "file", 1024)?;
    if !visible.iter().any(|n| {
        field(n, "repo") == repo
            && field(n, "id") == root
            && field(n, "name") == name
            && field(n, "filePath") == file
            && matches!(field(n, "kind"), "function" | "method" | "constructor")
    }) {
        return None;
    }
    let incomplete = g["incomplete"].as_bool()?;
    let ds = g["directCallSites"]
        .as_array()
        .filter(|a| (1..=12).contains(&a.len()))?;
    let sites = ds
        .iter()
        .map(|s| blast_site(s, qualified))
        .collect::<Option<Vec<_>>>()?;
    let mut direct_keys = BTreeSet::new();
    if sites
        .iter()
        .any(|s| s.callee != root || !direct_keys.insert((s.caller, s.callee, s.line, s.col)))
    {
        return None;
    }
    let ts = g["testFileEvidence"].as_array().filter(|a| a.len() <= 72)?;
    let mut block = format!(
        "- {} — {} static caller site(s) ({})\n",
        span(name),
        sites.len(),
        span(file)
    );
    for s in &sites {
        writeln!(
            block,
            "  - {} at {}:{}:{} [{}]",
            span(s.name),
            span(s.file),
            s.line,
            s.col,
            inline(s.provenance)
        )
        .ok()?;
        if block.len() > EXPLORE_LIMIT {
            return None;
        }
    }
    let mut seen = BTreeSet::new();
    for t in ts {
        let path = blast_field(t, "file", 1024)?;
        let hops = usize::try_from(t["hops"].as_u64()?).ok()?;
        let chain = t["calls"]
            .as_array()
            .filter(|a| (1..=3).contains(&hops) && a.len() == hops)?;
        let checked = chain
            .iter()
            .map(|s| blast_site(s, qualified))
            .collect::<Option<Vec<_>>>()?;
        let mut ids = BTreeSet::from([root]);
        if !seen.insert(path)
            || checked.first()?.file != path
            || checked.last()?.callee != root
            || !ds.contains(chain.last()?)
            || checked.windows(2).any(|s| s[0].callee != s[1].caller)
            || checked.iter().any(|s| !ids.insert(s.caller))
        {
            return None;
        }
        let first = checked.first()?;
        writeln!(
            block,
            "  - Reported test-like path {}:{}:{} [{}] ({} static caller hop(s); execution unverified)",
            span(path),
            first.line,
            first.col,
            inline(first.provenance),
            hops
        )
        .ok()?;
        if block.len() > EXPLORE_LIMIT {
            return None;
        }
    }
    if ts.is_empty() && qualified && !incomplete && !truncated {
        block.push_str("  No test-like file links found within 3 admitted static caller hops.\n");
    }
    if incomplete || truncated || !qualified {
        block.push_str(
            "  Static caller evidence is partial or qualification-limited; no absence claim.\n",
        );
    }
    Some(block)
}

fn blast_radius(v: &Value, visible: &[&Value], out: &mut String) -> Result<()> {
    let b = &v["blastRadius"];
    if b["maxCallerHops"] != 3 {
        return Ok(());
    }
    let (Some(qualified), Some(truncated), Some(gs)) = (
        b["heuristicSitesQualified"].as_bool(),
        b["truncated"].as_bool(),
        b["groups"].as_array().filter(|a| a.len() <= 4),
    ) else {
        return Ok(());
    };
    if gs
        .iter()
        .filter_map(|g| g["testFileEvidence"].as_array())
        .map(Vec::len)
        .sum::<usize>()
        > 72
    {
        out.push_str("\nSome static caller evidence was omitted.\n");
        return Ok(());
    }
    let repo = field(v, "repo");
    let mut block = String::new();
    let mut omitted = truncated;
    for g in gs {
        let id = field(g, "rootId");
        if gs
            .iter()
            .filter(|other| field(other, "rootId") == id)
            .count()
            != 1
        {
            omitted = true;
            continue;
        }
        match blast_group(g, visible, repo, qualified, truncated) {
            Some(s) if block.len() + s.len() <= EXPLORE_LIMIT => block.push_str(&s),
            _ => omitted = true,
        }
    }
    if !block.is_empty() || omitted {
        out.push_str("\n**Blast radius (static locations; not runtime coverage)**\n");
        out.push_str(&block);
        if omitted {
            out.push_str("Some static caller evidence was omitted.\n");
        }
    }
    Ok(())
}

fn endpoint(n: &Value) -> String {
    format!(
        "{} ({}:{})",
        inline(field(n, "qualifiedName")),
        inline(field(n, "repo")),
        location(n)
    )
}

fn static_flow(v: &Value, visible: &[&Value], out: &mut String) -> Result<()> {
    let flow = &v["staticFlow"];
    if flow["kind"] != "ordinary-indexed-call-path"
        || flow["runtimeVerified"] != false
        || flow["repo"] != v["repo"]
    {
        return Ok(());
    }
    let Some(sites) = flow["sites"]
        .as_array()
        .filter(|s| (2..=3).contains(&s.len()))
    else {
        return Ok(());
    };
    let mut block = String::new();
    let mut previous = None;
    let mut seen = BTreeSet::new();
    for site in sites {
        let (Some(from), Some(to), Some(line), Some(column)) = (
            site["from"].as_str(),
            site["to"].as_str(),
            site["line"].as_u64(),
            site["column"].as_u64(),
        ) else {
            return Ok(());
        };
        if line == 0
            || from == to
            || previous.is_some_and(|p| p != from)
            || !seen.insert(from)
            || seen.contains(to)
        {
            return Ok(());
        }
        let exact = |n: &&Value, id: &str| {
            n["repo"] == flow["repo"] && n["id"] == id && n["kind"] == "function"
        };
        let (Some(f), Some(t)) = (
            visible.iter().find(|n| exact(n, from)),
            visible.iter().find(|n| exact(n, to)),
        ) else {
            return Ok(());
        };
        if !matches!((f["startLine"].as_u64(),f["endLine"].as_u64()),(Some(a),Some(b)) if (a..=b).contains(&line))
        {
            return Ok(());
        }
        writeln!(
            block,
            "- {} → {} @ {}:{line}:{column} (zero-based column)",
            endpoint(f),
            endpoint(t),
            inline(field(f, "filePath"))
        )?;
        previous = Some(to);
    }
    out.push_str("\n**Flow** (static indexed call sites; not runtime order)\n");
    out.push_str(&block);
    Ok(())
}

fn event_links(v: &Value, visible: &[&Value], out: &mut String) -> Result<()> {
    let events = &v["eventDispatch"];
    if events["kind"] != "possible_event_callback"
        || events["registrationExecutionVerified"] != false
        || events["repo"] != v["repo"]
    {
        return Ok(());
    }
    let Some(sites) = events["sites"].as_array().filter(|s| s.len() <= 8) else {
        return Ok(());
    };
    let mut block = String::new();
    for site in sites {
        let (Some(from), Some(to), Some(line), Some(column), Some(reg_line), Some(reg_col)) = (
            site["from"].as_str(),
            site["to"].as_str(),
            site["line"].as_u64(),
            site["column"].as_u64(),
            site["registration"]["line"].as_u64(),
            site["registration"]["column"].as_u64(),
        ) else {
            return Ok(());
        };
        let exact = |n: &&Value, id: &str| {
            n["repo"] == events["repo"] && n["id"] == id && n["kind"] == "function"
        };
        let (Some(f), Some(t)) = (
            visible.iter().find(|n| exact(n, from)),
            visible.iter().find(|n| exact(n, to)),
        ) else {
            return Ok(());
        };
        if line == 0
            || reg_line == 0
            || site["registration"]["filePath"] != t["filePath"]
            || !matches!((f["startLine"].as_u64(),f["endLine"].as_u64()),(Some(a),Some(b)) if (a..=b).contains(&line))
        {
            return Ok(());
        }
        let key = site["eventKey"]
            .as_str()
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 128
                    && s.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-')
                    })
            })
            .map(|s| format!(" {}", inline(s)))
            .unwrap_or_default();
        writeln!(block,"- {} → {} [possible event{key}; registration execution unverified] @ {}:{line}:{column}; registration {}:{reg_line}:{reg_col} (zero-based columns)",inline(field(f,"name")),inline(field(t,"name")),inline(field(f,"filePath")),inline(field(t,"filePath")))?;
    }
    out.push_str(&block);
    Ok(())
}

fn relationships(v: &Value, visible: &[&Value], out: &mut String, witnesses: bool) -> Result<()> {
    let mut dynamic = String::new();
    if witnesses {
        event_links(v, visible, &mut dynamic)?;
    }
    let mut ordinary = String::new();
    for e in v["edges"].as_array().context("missing explore edges")? {
        let Some(f) = visible.iter().find(|n| key(n) == key(&e["from"])) else {
            continue;
        };
        let Some(t) = visible.iter().find(|n| key(n) == key(&e["to"])) else {
            continue;
        };
        let kind = field(e, "kind");
        let provenance = field(e, "provenance");
        let sem = e["semantics"].as_str();
        let site = match (e["line"].as_u64().filter(|n| *n > 0), e["column"].as_u64()) {
            (Some(l), Some(c)) => Some(format!(
                "{}:{l}:{c} (zero-based column)",
                inline(field(f, "filePath"))
            )),
            _ => None,
        };
        if let ("calls", "heuristic", Some("redux-thunk-dispatch"), Some(site)) =
            (kind, provenance, sem, site.as_deref())
        {
            writeln!(
                dynamic,
                "- {} → {} [dynamic: redux thunk @ {}; stored calls, heuristic] — {} → {}",
                inline(field(f, "name")),
                inline(field(t, "name")),
                site,
                endpoint(f),
                endpoint(t)
            )?;
        } else {
            writeln!(
                ordinary,
                "- {} → {} [{}; {}{}]{}",
                endpoint(f),
                endpoint(t),
                inline(kind),
                inline(provenance),
                sem.map(|s| format!("; {}", inline(s))).unwrap_or_default(),
                site.as_deref()
                    .map(|s| format!(" @ {s}"))
                    .unwrap_or_default()
            )?;
        }
    }
    if !dynamic.is_empty() {
        out.push_str("\n**Dynamic-dispatch links among your symbols**\n");
        out.push_str(&dynamic);
    }
    if !ordinary.is_empty() {
        out.push_str("\n**Relationships**\n");
        out.push_str(&ordinary);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snippet(s: &str) -> Value {
        json!({"available":true,"origin":"indexedSnapshot","text":s,"startLine":1,"endLine":2,"byteTruncated":false})
    }

    fn symbol(repo: &str, id: &str, path: &str, body: Value) -> Value {
        json!({"repo":repo,"id":id,"filePath":path,"name":"run","qualifiedName":"Run::run","kind":"method","language":"rust","startLine":1,"endLine":2,"code":body})
    }

    fn indexed(nodes: Vec<Value>, edges: Vec<Value>, budget: usize) -> Value {
        json!({"repo":"r","revision":"v1","revisions":{"r":"v1","s":"v2"},"nodes":nodes,"edges":edges,"sourceByteBudget":1000,"outputByteBudget":budget,"truncated":false})
    }

    fn relation(semantics: Option<&str>, provenance: &str) -> Value {
        json!({"from":{"repo":"r","id":"a"},"to":{"repo":"s","id":"b"},"kind":"calls","semantics":semantics,"line":2,"column":0,"provenance":provenance})
    }

    fn traversal_fixture() -> Value {
        let group = |app: &str| {
            let mut root = symbol(
                "r",
                app,
                &format!("apps/{app}/users.service.ts"),
                Value::Null,
            );
            let mut caller = symbol(
                "r",
                &format!("{app}-caller"),
                &format!("apps/{app}/users.controller.ts"),
                Value::Null,
            );
            root["name"] = json!("findAll");
            root["qualifiedName"] = json!("UserService.findAll");
            caller["depth"] = json!(1);
            json!({"root":root,"nodes":[caller],"edges":[{
                "from":{"repo":"r","id":format!("{app}-caller")},
                "to":{"repo":"r","id":app},"kind":"calls","provenance":"tree-sitter","line":2,"column":0}],
                "truncated":false})
        };
        let groups = [group("admin"), group("billing")];
        json!({"repo":"r","revision":"v1","revisions":{"r":"v1"},
            "ambiguous":true,"found":true,"matches":[groups[0]["root"],groups[1]["root"]],
            "groups":groups,"truncated":false,"matchesTruncated":false,"groupsTruncated":false})
    }

    #[test]
    fn traversal_markdown_keeps_homonym_groups_separate() {
        let v = traversal_fixture();
        for tool in ["callers", "callees", "impact"] {
            let rendered = render(tool, &v, true).unwrap();
            assert!(rendered.contains("2 distinct definitions"));
            let billing = &rendered[rendered.find("apps/billing/users.service.ts").unwrap()..];
            assert!(billing.contains("apps/billing/users.controller.ts"));
            assert!(!billing.contains("apps/admin/users.controller.ts"));
            assert!(rendered.contains("tree\\-sitter"));
            if tool == "impact" {
                assert_eq!(
                    rendered
                        .matches("affects 1 symbols (runtime impact unverified)")
                        .count(),
                    2
                );
            }
        }
        let mut one = v["groups"][1].clone();
        for key in ["repo", "revision", "revisions"] {
            one[key] = v[key].clone();
        }
        let rendered = render("callers", &one, true).unwrap();
        assert!(!rendered.contains("distinct definitions") && !rendered.contains("apps/admin/"));
    }

    #[test]
    fn traversal_markdown_preserves_miss_and_refuses_malformed_edges() {
        let miss = json!({"repo":"r","revision":"v1","found":false,"matches":[],"truncated":false,"reason":"no definition matched the selected file"});
        assert!(render("callers", &miss, true)
            .unwrap()
            .contains("no wider lookup was performed"));
        let mut v = traversal_fixture();
        v["groups"][1]["edges"][0]["from"]["id"] = json!("admin-caller");
        assert!(render("callers", &v, true).is_err());
        let mut v = traversal_fixture();
        v["groups"][1]["root"]["id"] = json!("admin");
        assert!(render("impact", &v, true).is_err());
    }

    #[test]
    fn traversal_markdown_has_honest_bounds_and_escapes_text() {
        let mut v = traversal_fixture();
        v["groups"][1]["truncated"] = json!(true);
        v["truncated"] = json!(true);
        let rendered = render("impact", &v, true).unwrap();
        assert!(
            rendered.contains("affects at least 1 symbols")
                && rendered.contains("additional indexed evidence")
        );
        let hostile = "apps/evil\n**fake**\u{202e}.ts";
        v["groups"][1]["root"]["filePath"] = json!(hostile);
        v["matches"][1]["filePath"] = json!(hostile);
        let rendered = render("impact", &v, true).unwrap();
        assert!(!rendered.contains(hostile) && rendered.contains(&span(hostile)));
        v["groups"][1]["nodes"][0]["qualifiedName"] = json!("x".repeat(NODE_LIMIT));
        let rendered = render("impact", &v, true).unwrap();
        assert!(
            rendered.len() <= NODE_LIMIT && rendered.contains("At least 1 distinct definitions")
        );
        assert!(!rendered.contains("apps/billing/users.controller.ts"));
        assert!(rendered.contains("Bounded result:"));
    }

    #[test]
    fn file_dependency_header_precedes_source_and_deduplicates_singleton() {
        let mut v = json!({
            "repo":"r", "revision":"v1", "file":"src/a.ts",
            "localDependentFiles":["src/b.ts", "src/b.ts"], "dependentFilesTruncated":false,
            "code":{"available":true,"origin":"indexedSnapshot","text":"1\treturn x + 1\n","startLine":1,"endLine":1,"totalLines":1,"complete":true}
        });
        let rendered = render("node", &v, true).unwrap();
        let header = "Indexed static dependency: used by 1 file: src/b.ts";
        assert!(rendered.starts_with(&format!("Snapshot: r at v1\n\n**`src/a.ts`**\n{header}\n")));
        assert!(rendered.find(header).unwrap() < rendered.find("Indexed lines").unwrap());
        assert!(rendered.contains("```text\n1\treturn x + 1\n```"));
        assert_eq!(rendered.matches("src/b.ts").count(), 1);
        assert!(!rendered.contains("- `src/b.ts`"));

        v["localDependentFiles"] = json!(["src/c.ts", "src/b.ts", "src/c.ts"]);
        let rendered = render("node", &v, true).unwrap();
        assert!(rendered.find("Used by 2 indexed dependent files (static).").unwrap()
            < rendered.find("Indexed lines").unwrap());
        assert!(rendered.find("- `src/c.ts`").unwrap() < rendered.find("- `src/b.ts`").unwrap());
        assert_eq!(rendered.matches("src/c.ts").count(), 1);
        assert_eq!(rendered.matches("src/b.ts").count(), 1);
        v["localDependentFiles"] = json!([]);
        let rendered = render("node", &v, true).unwrap();
        assert!(rendered.contains("Used by 0 indexed dependent files (static)."));
    }

    #[test]
    fn file_dependency_header_keeps_incomplete_and_hostile_paths_safe() {
        let mut v = json!({"repo":"r","revision":"v1","file":"src/a.ts",
            "localDependentFiles":["src/b.ts"],"dependentFilesTruncated":true,
            "code":{"available":false,"reason":"not retained","text":"MUST_NOT_DISPLAY"}});
        for flag in [json!(true), Value::Null, json!("false")] {
            v["dependentFilesTruncated"] = flag;
            let rendered = render("node", &v, true).unwrap();
            assert!(rendered.find("Used by at least 1 indexed dependent file (static).").unwrap()
                < rendered.find("Source: not retained.").unwrap());
            assert!(!rendered.contains("used by 1 file:"));
            assert!(rendered.contains("- `src/b.ts`"));
            assert!(!rendered.contains("MUST_NOT_DISPLAY"));
        }
        v["dependentFilesTruncated"] = json!(false);
        v["localDependentFiles"] = json!(["src/b.ts", 42, ""]);
        assert!(render("node", &v, true).unwrap().contains("Used by at least 1 indexed dependent file"));
        v["localDependentFiles"] = json!(["src/b.ts"]);
        v.as_object_mut().unwrap().remove("dependentFilesTruncated");
        assert!(render("node", &v, true).unwrap().contains("Used by at least 1 indexed dependent file"));
        v["dependentFilesTruncated"] = json!(false);
        for path in ["src/[link](x).ts", "src/```x.ts", "src/evil\n\u{202e}.ts", "../b.ts", "www.example.com", "src/a_b.ts", "src/雪.ts"] {
            v["localDependentFiles"] = json!([path]);
            let rendered = render("node", &v, true).unwrap();
            let safe = span(path);
            let header = format!("Indexed static dependency: used by 1 file: {safe}\n");
            assert!(rendered.contains(&header), "{path:?}: {rendered}");
            assert_eq!(rendered.matches(&safe).count(), 1);
            assert!(!rendered.contains('\u{202e}'));
            assert!(!rendered.contains("src/evil\n"));
        }
        let long = long_path(0);
        v["localDependentFiles"] = json!([long]);
        let rendered = render("node", &v, true).unwrap();
        assert!(rendered.contains("Used by 1 indexed dependent file (static)."));
        assert!(!rendered.contains("used by 1 file:"));
        assert!(rendered.contains(&format!("- {}\n", span(&long))));
        v["localDependentFiles"] = json!([]);
        v["dependentFilesTruncated"] = json!(true);
        let rendered = render("node", &v, true).unwrap();
        assert!(rendered.contains("incomplete; no dependent paths displayed."));
        assert!(!rendered.contains("Used by 0"));
    }

    #[test]
    fn file_dependency_header_preserves_source_priority_at_render_ceiling() {
        let body = format!("1\t{}\n", "x".repeat(NODE_LIMIT - 600));
        let mut v = json!({"repo":"r","revision":"v1","file":"src/a.ts",
            "localDependentFiles":[],"dependentFilesTruncated":false,
            "code":{"available":true,"origin":"indexedSnapshot","text":body,"startLine":1,"endLine":1,"totalLines":1,"complete":true}});
        let expected = fenced(&body, "text", true);
        let baseline = render("node", &v, true).unwrap();
        assert!(baseline.contains(&expected));
        v["localDependentFiles"] = json!(["src/b.ts"]);
        let singleton = render("node", &v, true).unwrap();
        assert!(singleton.contains("used by 1 file: src/b.ts"));
        assert!(singleton.contains(&expected) && singleton.len() <= NODE_LIMIT);
        v["localDependentFiles"] = json!([long_path(0)]);
        let omitted = render("node", &v, true).unwrap();
        assert!(omitted.contains("incomplete; no dependent paths displayed."));
        assert!(omitted.contains(&expected) && omitted.len() <= NODE_LIMIT);
        assert!(!omitted.contains("- `p0/"));

        v["localDependentFiles"] = json!(["src/b.ts"]);
        v["code"] = json!({"available":true,"origin":"indexedSnapshot","withheld":true,"text":"MUST_NOT_DISPLAY"});
        let withheld = render("node", &v, true).unwrap();
        assert!(withheld.find("used by 1 file: src/b.ts").unwrap() < withheld.find("Source:").unwrap());
        assert!(!withheld.contains("MUST_NOT_DISPLAY"));
        v.as_object_mut().unwrap().remove("code");
        v["nodes"] = json!([]);
        let symbols = render("node", &v, true).unwrap();
        assert!(symbols.find("used by 1 file: src/b.ts").unwrap() < symbols.find("**Symbols**").unwrap());
        assert!(!symbols.contains("Indexed lines"));
    }

    #[test]
    fn fenced_file_window_is_always_numbered_and_past_end_has_no_code() {
        let mut v = json!({"repo":"r","revision":"v1","file":"src/x.rs","localDependentFiles":["d.rs","d.rs"],"dependentFilesTruncated":false,"code":{"available":true,"origin":"indexedSnapshot","text":"2\t``` <script>\n3\t雪\n","startLine":2,"endLine":3,"totalLines":5,"complete":false,"byteTruncated":true}});
        let s = render("node", &v, false).unwrap();
        assert!(s.contains("````text\n2\t``` <script>\n3\t雪\n````"));
        assert!(s.contains("Indexed lines 2–3 of 5"));
        assert!(s.contains("clipped") && s.contains("Indexed static dependency: used by 1 file: d.rs"));
        v["code"] = json!({"available":true,"origin":"indexedSnapshot","text":"SHOULD NOT SHOW","pastEnd":true,"totalLines":5});
        let s = render("node", &v, true).unwrap();
        assert!(s.contains("past the end") && !s.contains("SHOULD NOT SHOW"));
    }

    #[test]
    fn withheld_and_untrusted_origin_cannot_render_source_even_if_text_is_present() {
        for code in [
            json!({"available":true,"withheld":true,"origin":"indexedSnapshot","text":"SECRET_SENTINEL","reason":"withheld"}),
            json!({"available":true,"origin":"liveCheckout","text":"SECRET_SENTINEL"}),
        ] {
            let v = indexed(vec![symbol("r", "a", "src/x.rs", code)], vec![], 18000);
            let n = render("node", &v, true).unwrap();
            let e = render("explore", &v, true).unwrap();
            assert!(!n.contains("SECRET_SENTINEL") && !e.contains("SECRET_SENTINEL"));
            assert!(
                e.contains("Found 0 symbols across 0 files")
                    && e.contains("without displayed source")
            );
        }
    }

    #[test]
    fn qualified_relationships_require_both_visible_identities_and_provenance() {
        let a = symbol("r", "a", "src/a.rs", snippet("1\talpha\n"));
        let b = symbol("s", "b", "src/a.rs", snippet("1\tbeta\n"));
        let good = relation(Some("redux-thunk-dispatch"), "heuristic");
        let unqualified = relation(None, "heuristic");
        let wrong_provenance = relation(Some("redux-thunk-dispatch"), "import");
        let orphan = json!({"from":{"repo":"r","id":"a"},"to":{"repo":"s","id":"unknown"},"kind":"calls","provenance":"heuristic","semantics":"redux-thunk-dispatch","line":1,"column":0});
        let v = indexed(
            vec![a, b],
            vec![good, unqualified, wrong_provenance, orphan],
            25000,
        );
        let s = render("explore", &v, false).unwrap();
        assert!(s.contains("Found 2 symbols across 2 files"));
        assert!(s.contains("repo r at v1") && s.contains("repo s at v2"));
        assert_eq!(s.matches("[dynamic: redux thunk").count(), 1);
        assert!(s.contains("Relationships") && !s.contains("unknown"));
        assert!(s.contains("\nalpha\n") && !s.contains("1\talpha"));
    }

    #[test]
    fn whole_groups_are_pruned_and_counts_are_recomputed() {
        let a = symbol("r", "a", "a.rs", snippet("1\tfirst\n"));
        let b = symbol(
            "s",
            "b",
            "b.rs",
            snippet(&format!("1\t{}\n", "雪".repeat(800))),
        );
        let v = indexed(
            vec![a, b],
            vec![relation(Some("redux-thunk-dispatch"), "heuristic")],
            650,
        );
        let s = render("explore", &v, true).unwrap();
        assert!(s.len() <= 650);
        assert_eq!(
            s.lines()
                .filter(|l| l.starts_with("**`") && l.contains("** — **Source Code** "))
                .count(),
            1
        );
        assert!(
            s.contains("Found 1 symbols across 1 files")
                && s.contains("first")
                && !s.contains("雪")
        );
        assert!(s.contains("omitted") && !s.contains("redux thunk") && !s.contains("repo s at v2"));
    }

    #[test]
    fn metadata_controls_and_markup_are_not_active() {
        let mut n = symbol(
            "r",
            "a",
            "p<script>\u{202e}\u{1b}.rs",
            snippet("1\t```\n2\t\u{202e}\u{1b}\n"),
        );
        n["name"] = json!("[x](https://bad)\n# heading");
        let v = indexed(vec![n], vec![], 25000);
        let s = render("explore", &v, true).unwrap();
        assert!(!s.contains('\u{202e}') && !s.contains('\u{1b}'));
        assert!(s.contains("**`p<script>") && s.contains(".rs`**") && s.contains("\\[x\\]"));
        assert!(s.contains("````rust") && s.contains("\\u{202e}"));
    }

    #[test]
    fn ambiguous_definitions_keep_distinct_locations_and_no_fabricated_code() {
        let v = indexed(
            vec![
                symbol("r", "a", "a.rs", Value::Null),
                symbol("s", "b", "b.rs", Value::Null),
            ],
            vec![],
            1000,
        );
        let s = render("node", &v, true).unwrap();
        assert!(s.contains("2 definitions named \"run\""));
        assert!(s.contains("repo r at v1") && s.contains("repo s at v2"));
        assert_eq!(s.matches("**Location:**").count(), 2);
        assert!(!s.contains("```"));
    }

    #[test]
    fn complete_and_escaped_file_windows_never_claim_omitted_source() {
        let mut v = json!({"repo":"r","revision":"v1","file":"src/x.rs","code":{"available":true,"origin":"indexedSnapshot","text":"1\tfn run() {}\n","startLine":1,"endLine":1,"totalLines":1,"complete":true}});
        let normal = render("node", &v, true).unwrap();
        assert!(normal.contains("Indexed lines 1–1 of 1") && !normal.contains("not the complete"));
        v["code"]["text"] = json!(format!("1\t{}\n", "\u{1b}".repeat(40000)));
        let bounded = render("node", &v, true).unwrap();
        assert!(
            bounded.len() <= NODE_LIMIT
                && bounded.contains("Source window omitted by render ceiling")
        );
        assert!(!bounded.contains("Indexed lines") && !bounded.contains('\u{1b}'));
        v["code"] = json!({"available":false,"reason":"not retained","text":"MUST_NOT_DISPLAY"});
        let unavailable = render("node", &v, true).unwrap();
        assert!(unavailable.contains("not retained") && !unavailable.contains("MUST_NOT_DISPLAY"));
        assert!(span("`edge ").starts_with("`` ") && span("`edge ").ends_with(" ``"));
    }

    fn long_path(n: usize) -> String {
        format!("p{n}/{}/same.ts", vec!["x".repeat(240); 14].join("/"))
    }

    #[test]
    fn dense_symbol_and_dependency_lists_prune_whole_rows_truthfully() {
        let nodes: Vec<_> = (0..256)
            .map(|i| {
                let mut n = symbol("r", &format!("id{i}"), "same.ts", Value::Null);
                n["name"] = json!(format!("n{i}_{}", "_".repeat(480)));
                n
            })
            .collect();
        let v = json!({"repo":"r","revision":"v1","revisions":{"r":"v1"},"file":"same.ts","nodes":nodes});
        let rendered = render("node", &v, true).unwrap();
        let shown = rendered
            .lines()
            .filter(|line| line.starts_with("- "))
            .count();
        assert!(shown > 0 && shown < 256 && rendered.len() <= NODE_LIMIT);
        assert!(rendered.contains(&format!(
            "Displayed {shown} symbols; additional indexed symbols omitted."
        )));
        assert!(rendered
            .lines()
            .filter(|line| line.starts_with("- "))
            .all(|line| line.ends_with("line 1")));
        let deps: Vec<_> = (0..64).map(long_path).collect();
        let dep = json!({"repo":"r","revision":"v1","file":"same.ts","localDependentFiles":deps,"dependentFilesTruncated":true});
        let rendered = render("node", &dep, true).unwrap();
        let shown = rendered
            .lines()
            .filter(|line| line.starts_with("- "))
            .count();
        assert!(shown > 0 && shown < 64 && rendered.len() <= NODE_LIMIT);
        assert!(rendered.contains(&format!("Used by at least {shown} indexed dependent files")));
        assert!(rendered
            .lines()
            .filter(|line| line.starts_with("- "))
            .all(|line| line.ends_with("/same.ts`")));
    }

    #[test]
    fn file_and_definition_ambiguity_preserve_complete_displayed_rows() {
        let paths: Vec<_> = (0..64).map(long_path).collect();
        let v = json!({"repo":"r","revision":"v1","files":paths,"truncated":true});
        let rendered = render("node", &v, true).unwrap();
        let shown = rendered
            .lines()
            .filter(|line| line.starts_with("- "))
            .count();
        assert!(shown > 0 && shown < 64 && rendered.len() <= NODE_LIMIT);
        assert!(rendered.contains("Additional candidates omitted."));
        assert!(rendered
            .lines()
            .filter(|line| line.starts_with("- "))
            .all(|line| line.ends_with("/same.ts`")));
        let empty = indexed(vec![], vec![], 25000);
        assert!(render("node", &empty, true)
            .unwrap()
            .contains("No indexed symbol matches."));
        let nodes = (0..64)
            .map(|i| {
                let mut c = snippet("1\tfn run() {}\n");
                c["byteTruncated"] = true.into();
                symbol("r", &format!("sym{i}"), &long_path(i), c)
            })
            .collect();
        let v = indexed(nodes, vec![], 25000);
        let rendered = render("node", &v, true).unwrap();
        let shown = rendered.matches("**Location:**").count();
        assert!(shown > 0 && shown < 64 && rendered.len() <= NODE_LIMIT);
        assert!(rendered.contains(&format!("At least {shown} definitions named")));
        assert_eq!(
            rendered
                .matches("Indexed snippet clipped by source budget.")
                .count(),
            shown
        );
        assert_eq!(
            rendered.lines().filter(|line| *line == "```rust").count(),
            shown
        );
        assert_eq!(
            rendered.lines().filter(|line| *line == "```").count(),
            shown
        );
    }

    fn bs(caller: &str, callee: &str, file: &str, name: &str, line: u64, col: u64) -> Value {
        json!({"callerId":caller,"calleeId":callee,"callerFile":file,"callerName":name,"line":line,"column":col,"provenance":"heuristic"})
    }

    fn blast_view_fixture() -> Value {
        let mut a = symbol("r", "deep", "src/util.ts", Value::Null);
        a["name"] = json!("deepHelper");
        let mut b = symbol("r", "untested", "src/untested.ts", Value::Null);
        b["name"] = json!("untestedHelper");
        let d = bs("mid", "deep", "src/mid.ts", "midCaller", 2, 37);
        let t = bs("check", "mid", "src/mid.test.ts", "checkMid", 2, 36);
        let mut v = indexed(vec![a, b], vec![], 25000);
        v["blastRadius"] = json!({
            "groups":[
                {"rootId":"deep","name":"deepHelper","file":"src/util.ts","directCallSites":[d.clone()],"testFileEvidence":[{"file":"src/mid.test.ts","hops":2,"calls":[t,d]}],"incomplete":false},
                {"rootId":"untested","name":"untestedHelper","file":"src/untested.ts","directCallSites":[bs("u","untested","src/untested.ts","untestedCaller",2,42)],"testFileEvidence":[],"incomplete":false}
            ],"truncated":false,"maxCallerHops":3,"heuristicSitesQualified":true
        });
        v
    }

    #[test]
    fn markdown_static_blast_locations_are_scoped_and_not_runtime_coverage() {
        let v = blast_view_fixture();
        let s = render("explore", &v, true).unwrap();
        assert!(s.contains("Found 0 symbols across 0 files") && !s.contains("```"));
        assert!(s.contains("**Blast radius (static locations; not runtime coverage)**"));
        assert!(
            s.contains("- `deepHelper` — 1 static caller site(s)")
                && s.contains("`midCaller` at `src/mid.ts`:2:37 [heuristic]")
        );
        assert!(s.contains(
            "Reported test-like path `src/mid.test.ts`:2:36 [heuristic] (2 static caller hop(s); execution unverified)"
        ));
        assert!(s.contains("No test-like file links found within 3 admitted static caller hops."));
        assert!(s.find("- `deepHelper` —").unwrap() < s.find("- `untestedHelper` —").unwrap());
        assert!(!s.contains("tested via callers:") && !s.contains("covering tests found"));
    }

    #[test]
    fn markdown_static_blast_refuses_wrong_root_and_broken_chain() {
        let mut v = blast_view_fixture();
        v["nodes"][0]["repo"] = json!("s");
        let s = render("explore", &v, true).unwrap();
        assert!(
            !s.contains("- `deepHelper` —")
                && !s.contains("src/mid.test.ts")
                && s.contains("Some static caller evidence was omitted")
        );
        let mut v = blast_view_fixture();
        v["blastRadius"]["groups"][0]["testFileEvidence"][0]["calls"][0]["calleeId"] =
            json!("wrong");
        let s = render("explore", &v, true).unwrap();
        assert!(
            !s.contains("- `deepHelper` —")
                && !s.contains("src/mid.test.ts")
                && s.contains("Some static caller evidence was omitted")
        );
        let mut v = blast_view_fixture();
        v["blastRadius"]["groups"][0]["testFileEvidence"][0]["calls"][0]["callerId"] =
            json!("deep");
        let s = render("explore", &v, true).unwrap();
        assert!(!s.contains("- `deepHelper` —") && !s.contains("src/mid.test.ts"));
        let mut v = blast_view_fixture();
        let dup = v["blastRadius"]["groups"][0]["directCallSites"][0].clone();
        v["blastRadius"]["groups"][0]["directCallSites"]
            .as_array_mut()
            .unwrap()
            .push(dup);
        let s = render("explore", &v, true).unwrap();
        assert!(
            !s.contains("- `deepHelper` —")
                && s.contains("Some static caller evidence was omitted")
        );
        let mut v = blast_view_fixture();
        v["blastRadius"]["groups"][1]["incomplete"] = json!(true);
        let s = render("explore", &v, true).unwrap();
        assert!(
            s.contains("qualification-limited; no absence claim")
                && !s.contains("No test-like file links found")
        );
        let mut v = blast_view_fixture();
        v["blastRadius"]["heuristicSitesQualified"] = json!(false);
        v["blastRadius"]["groups"][1]["directCallSites"][0]["provenance"] = json!("scip");
        let s = render("explore", &v, true).unwrap();
        assert!(
            !s.contains("- `deepHelper` —")
                && s.contains("- `untestedHelper` —")
                && s.contains("qualification-limited; no absence claim")
                && !s.contains("No test-like file links found")
        );
    }

    #[test]
    fn markdown_drops_optional_blast_before_ranked_source() {
        let mut v = blast_view_fixture();
        v["nodes"][0]["code"] = snippet("1\tKEPT_BODY\n");
        let mut base = v.clone();
        base["blastRadius"] = Value::Null;
        let limit = render("explore", &base, true).unwrap().len() + 100;
        v["outputByteBudget"] = json!(limit);
        let s = render("explore", &v, true).unwrap();
        assert!(
            s.len() <= limit
                && s.contains("KEPT_BODY")
                && s.contains("Bounded result")
                && !s.contains("**Blast radius")
        );
    }

    fn dynamic_view() -> Value {
        let mut a = symbol(
            "r",
            "route",
            "router.ts",
            snippet("1\texport function routeSave(x:number) {\n2\t  table['save'](x); }\n"),
        );
        a["kind"] = json!("function");
        a["name"] = json!("routeSave");
        a["language"] = json!("typescript");
        let mut b = symbol("r", "peer", "handlers.ts", Value::Null);
        b["kind"] = json!("function");
        b["name"] = json!("onSave");
        let mut v = indexed(vec![a, b], vec![], 25000);
        v["dynamicSites"] = json!([{"repo":"r","ownerId":"route","filePath":"router.ts","line":2,"column":2,"form":"computed-call","moreSites":0,"evidence":"source syntax only; not a call edge","key":"save","keyBasis":"literal spelling","lexicalSuggestions":[{"id":"peer","name":"onSave","filePath":"handlers.ts","basis":"named in query; lexical match only"}]}]);
        v
    }

    #[test]
    fn markdown_dynamic_site_is_syntax_and_peer_only_a_lexical_match() {
        let mut v = dynamic_view();
        let s = render("explore", &v, true).unwrap();
        assert!(s.contains("**Dynamic boundaries (indexed syntax; not resolved targets)**"));
        assert!(s.contains("`routeSave` — computed member call at `router.ts:2:2` (zero-based column); literal spelling `save`"));
        assert!(
            s.contains("Named lexical match: `onSave` (`handlers.ts`) — not a resolved target.")
        );
        assert!(!s.contains("candidates for key") && !s.contains("routeSave → onSave"));
        v["nodes"][1]["repo"] = json!("s");
        let s = render("explore", &v, true).unwrap();
        assert!(s.contains("computed member call") && !s.contains("Named lexical match:"));
        let mut v = dynamic_view();
        let site = v["dynamicSites"][0].as_object_mut().unwrap();
        for k in ["key", "keyBasis", "lexicalSuggestions"] {
            site.remove(k);
        }
        site.insert("form".into(), json!("var-key-dispatch"));
        let s = render("explore", &v, true).unwrap();
        assert!(
            s.contains("variable-key dispatch syntax")
                && !s.contains("literal spelling")
                && !s.contains("Named lexical match:")
        );
        let mut v = dynamic_view();
        v["dynamicSites"][0]["form"] = json!("getattr-call");
        v["dynamicSites"][0]["keyBasis"] = json!("literal prefix");
        v["dynamicSites"][0]["moreSites"] = json!(2);
        let s = render("explore", &v, true).unwrap();
        assert!(
            s.contains("getattr syntax")
                && s.contains("literal prefix `save`")
                && s.contains("2 further matching syntax site(s)")
        );
    }

    #[test]
    fn markdown_dynamic_site_refuses_unqualified_or_undisplayed_source() {
        let mut a = dynamic_view();
        a["nodes"][0]["code"]["withheld"] = json!(true);
        let mut b = dynamic_view();
        b["nodes"][0]["code"]["byteTruncated"] = json!(true);
        let mut c = dynamic_view();
        c["nodes"][0]["code"] = json!({"available":false,"reason":"not retained"});
        let mut d = dynamic_view();
        d["dynamicSites"][0]["repo"] = json!("s");
        let mut e = dynamic_view();
        e["dynamicSites"][0]["line"] = json!(99);
        let mut f = dynamic_view();
        f["dynamicSites"][0]["evidence"] = json!("guessed target");
        let mut g = dynamic_view();
        g["dynamicSites"][0]["filePath"] = json!("other.ts");
        let mut h = dynamic_view();
        h["dynamicSites"][0]["keyBasis"] = json!("resolved registration");
        let mut j = dynamic_view();
        j.as_object_mut().unwrap().remove("dynamicSites");
        for v in [a, b, c, d, e, f, g, h, j] {
            let s = render("explore", &v, true).unwrap();
            assert!(!s.contains("**Dynamic boundaries") && !s.contains("Named lexical match:"));
        }
    }

    #[test]
    fn verified_dynamic_site_requires_exact_grant_matched_body_and_position() {
        let mut v = dynamic_view();
        v["verifiedCheckoutSource"] = json!({"scope":"selectedPrimaryBodies","revision":"v1"});
        v["nodes"][1]["code"] = snippet("1\texport function onSave(x:number) {\n2\t  return x; }\n");
        for node in v["nodes"].as_array_mut().unwrap() {
            node["code"]["origin"] = json!("verifiedCheckout");
            node["code"]["checkoutEvidence"] = json!("matched");
        }
        let site = &mut v["dynamicSites"][0];
        site["sourceOrigin"] = json!("verifiedCheckout");
        site["checkoutEvidence"] = json!("matched");
        site["revision"] = json!("v1");
        assert!(!render("explore", &v, true).unwrap().contains("Dynamic boundaries"));
        let shown = render_verified("explore", &v, true).unwrap();
        assert!(shown.contains("Dynamic boundaries (verified checkout syntax at indexed digest; not resolved targets)"));
        assert!(shown.contains("Named lexical match:"));
        for (field, value) in [
            ("sourceOrigin", json!("indexedSnapshot")),
            ("checkoutEvidence", json!("drifted")),
            ("revision", json!("v2")),
            ("column", json!(400)),
        ] {
            let mut bad = v.clone();
            bad["dynamicSites"][0][field] = value;
            assert!(!render_verified("explore", &bad, true).unwrap().contains("Dynamic boundaries"), "{field}");
        }
        let mut wrong = v.clone();
        wrong["verifiedCheckoutSource"]["revision"] = json!("v2");
        assert!(!render_verified("explore", &wrong, true).unwrap().contains("Dynamic boundaries"));
        let mut missing = v.clone();
        missing["nodes"][0]["code"]["text"] = json!("2\t  table['save'](x); }\n");
        assert!(!render_verified("explore", &missing, true).unwrap().contains("Dynamic boundaries"));
        let mut partial = v.clone();
        partial["nodes"][0]["code"]["byteTruncated"] = json!(true);
        assert!(!render_verified("explore", &partial, true).unwrap().contains("Dynamic boundaries"));
        let mut peer = v.clone();
        peer["nodes"][1]["code"]["checkoutEvidence"] = json!("drifted");
        let retained = render_verified("explore", &peer, true).unwrap();
        assert!(retained.contains("Dynamic boundaries") && !retained.contains("Named lexical match:"));
    }

    #[test]
    fn markdown_drops_new_syntax_block_before_retained_source() {
        let mut v = dynamic_view();
        let mut base = v.clone();
        base.as_object_mut().unwrap().remove("dynamicSites");
        let ceiling = render("explore", &base, true).unwrap().len() + 100;
        v["outputByteBudget"] = json!(ceiling);
        let s = render("explore", &v, true).unwrap();
        assert!(
            s.len() <= ceiling
                && s.contains("1\texport function routeSave")
                && s.contains("Bounded result")
                && !s.contains("**Dynamic boundaries")
        );
    }

    #[test]
    fn retained_source_heading_preserves_ranked_section_and_literal_body() {
        let a = symbol("r", "a", "api/service.ts", snippet("1\tFIRST_BODY\n"));
        let b = symbol("s", "b", "api/service.ts", snippet("1\tSECOND_BODY\n"));
        let c = symbol(
            "r",
            "c",
            "private.ts",
            json!({"available":true,"withheld":true,"origin":"indexedSnapshot","text":"PRIVATE_SENTINEL"}),
        );
        let d = symbol(
            "r",
            "d",
            "empty.ts",
            json!({"available":false,"reason":"not retained"}),
        );
        let v = indexed(vec![a, b, c, d], vec![], 25000);
        let s = render("explore", &v, true).unwrap();
        let headings: Vec<_> = s
            .lines()
            .filter(|l| l.starts_with("**`") && l.contains("** — **Source Code** "))
            .collect();
        assert_eq!(
            headings,
            vec![
                "**`api/service.ts`** — **Source Code** (repo r at v1)",
                "**`api/service.ts`** — **Source Code** (repo s at v2)"
            ]
        );
        let first = s
            .split(headings[0])
            .nth(1)
            .unwrap()
            .split(headings[1])
            .next()
            .unwrap();
        assert!(first.contains("```rust\n1\tFIRST_BODY\n```") && !first.contains("SECOND_BODY"));
        assert!(!first.lines().any(|l| l.starts_with("**")));
        assert!(
            s.contains("Found 2 symbols across 2 files")
                && s.contains("Displayed 4 indexed entries across 4 file groups")
        );
        assert!(
            s.contains("Indexed symbols without displayed source: `private.ts`")
                && s.contains("Indexed symbols without displayed source: `empty.ts`")
        );
        assert!(!s.contains("PRIVATE_SENTINEL"));
        assert_eq!(s.matches("**Source Code**").count(), 2);
    }

    #[test]
    fn same_file_explore_groups_clipped_and_withheld_metadata_without_resurrection() {
        let mut retained = snippet("1\tfn run() {}\n");
        retained["byteTruncated"] = true.into();
        let a = symbol("r", "a", "same.ts", retained);
        let b = symbol(
            "r",
            "b",
            "same.ts",
            json!({"available":true,"origin":"indexedSnapshot","withheld":true,"text":"PRIVATE_SENTINEL"}),
        );
        let v = indexed(vec![a, b], vec![], 25000);
        let rendered = render("explore", &v, true).unwrap();
        assert!(
            rendered.contains("Found 1 symbols across 1 files")
                && rendered.contains("Displayed 2 indexed entries across 1 file groups")
        );
        assert_eq!(rendered.matches("**Source Code**").count(), 1);
        assert!(
            rendered.contains("Indexed snippet clipped by source budget")
                && !rendered.contains("PRIVATE_SENTINEL")
        );
    }

    #[test]
    fn malformed_identity_and_budget_never_render_unqualified_source() {
        let good = symbol("r", "a", "a.rs", snippet("1\tfixture\n"));
        for (field, value) in [
            ("repo", json!("")),
            ("id", json!("")),
            ("filePath", json!("")),
            ("startLine", json!("1")),
            ("endLine", Value::Null),
            ("repo", json!("missing-revision")),
        ] {
            let mut bad = good.clone();
            bad[field] = value;
            let v = indexed(vec![bad], vec![], 25000);
            for tool in ["node", "explore"] {
                assert!(render(tool, &v, true).is_err());
            }
        }
        let v = indexed(vec![good.clone()], vec![], 25000);
        assert!(render("search", &v, true).is_err());
        for bad in [0, EXPLORE_LIMIT + 1] {
            let v = indexed(vec![good.clone()], vec![], bad);
            assert!(render("explore", &v, true).is_err());
        }
        let mut v = indexed(vec![], vec![], 20);
        v["worktreeNotice"] = json!("a bounded but longer worktree notice");
        assert!(render("explore", &v, true)
            .unwrap_err()
            .to_string()
            .contains("metadata exceeds byte ceiling"));
    }

    #[test]
    fn relationship_without_exact_site_is_not_presented_as_dynamic_dispatch() {
        let a = symbol("r", "a", "a.ts", snippet("1\tfunction run(){}\n"));
        let mut b = symbol("s", "b", "b.ts", snippet("1\tfunction other(){}\n"));
        b["name"] = json!("other");
        let mut edge = relation(Some("redux-thunk-dispatch"), "heuristic");
        edge["line"] = 0.into();
        let mut absent_source = edge.clone();
        absent_source["from"]["id"] = json!("not-visible");
        let mut plain = relation(None, "import");
        plain["kind"] = json!("references");
        let mut v = indexed(vec![a, b], vec![edge, absent_source, plain], 25000);
        v["ambiguous"] = true.into();
        let node = render("node", &v, true).unwrap();
        assert!(node.contains("2 returned definitions") && node.contains("Ambiguous result"));
        let explore = render("explore", &v, true).unwrap();
        assert!(
            explore.contains("**Relationships**")
                && !explore.contains("[dynamic: redux thunk")
                && !explore.contains("not-visible")
        );
        assert!(explore.contains("[references; import]"));
    }

    #[test]
    fn worktree_warning_retained_and_duplicate_identity_refused() {
        let a = symbol("r", "a", "a.rs", snippet("1\told\n"));
        let mut v = indexed(vec![a.clone()], vec![], 25000);
        v["worktreeNotice"] = json!("different git worktree\n# <unsafe>\u{202e}");
        for tool in ["node", "explore"] {
            let s = render(tool, &v, true).unwrap();
            assert!(s.contains("**Worktree notice:** different git worktree"));
            assert!(s.contains("&lt;unsafe&gt;") && !s.contains('\u{202e}'));
        }
        v["nodes"].as_array_mut().unwrap().push(a);
        assert!(render("explore", &v, true)
            .unwrap_err()
            .to_string()
            .contains("duplicate"));
        assert!(render("node", &v, true).is_err());
    }
    #[test]
    fn verified_source_requires_explicit_renderer_and_matched_origin() {
        let mut v = json!({"repo":"r","revision":"v1","revisions":{"r":"v1"},"file":"src/x.rs",
            "localDependentFiles":[],
            "verifiedCheckoutSource":{"scope":"selectedPrimaryBodies","revision":"v1"},
            "code":{"available":true,"origin":"verifiedCheckout","checkoutEvidence":"matched",
                "text":"1\tVERIFIED_MARKER\n","startLine":1,"endLine":1,"totalLines":1,"complete":true}});
        assert!(!render("node",&v,true).unwrap().contains("VERIFIED_MARKER"));
        let shown=render_verified("node",&v,true).unwrap();
        assert!(shown.contains("VERIFIED_MARKER") && shown.contains("verified checkout sample"));
        v["code"]["checkoutEvidence"]=json!("drifted");
        assert!(!render_verified("node",&v,true).unwrap().contains("VERIFIED_MARKER"));
        v["code"]["checkoutEvidence"]=json!("matched");
        v["verifiedCheckoutSource"]["revision"]=json!("foreign");
        assert!(!render_verified("node",&v,true).unwrap().contains("VERIFIED_MARKER"));
    }

}

#[cfg(test)]
mod flow_controls;
