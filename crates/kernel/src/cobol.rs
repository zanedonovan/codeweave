// MIT, adapted from cloudspannerecosystem/spannercg (Copyright 2026 Google LLC).
//! COBOL: reconstruct section/paragraph ranges and hierarchical data items from
//! the original fixed-column grammar. Dynamic program names remain unlinked.
use crate::{buffers::EmitOut, syntax::*, textutil};
use regex::Regex;
use std::{collections::HashMap, sync::OnceLock};
use tree_sitter::Node;
struct Patterns {
    link: Regex,
    tx: Regex,
    sql: Regex,
    literal: Regex,
    register: Regex,
}
fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(||Patterns{
 link:Regex::new(r#"(?is)\b(?:LINK|XCTL)\b.*?\bPROGRAM\s*\(\s*(?:['"]([a-z0-9$#@-]+)['"]|([a-z0-9-]+))\s*\)"#).unwrap(),
 tx:Regex::new(r#"(?is)\b(?:RETURN|START)\b.*?\bTRANSID\s*\(\s*(?:['"]([a-z0-9$#@]{1,4})['"]|([a-z0-9-]+))\s*\)"#).unwrap(),
 sql:Regex::new(r"(?is)\bSQL\b.*?\bINCLUDE\s+([a-z0-9$#@-]+)").unwrap(),literal:Regex::new(r#"(?i)\bVALUE\s+['"]([a-z0-9$#@-]+)['"]"#).unwrap(),register:Regex::new(r"(?i)^(RETURN-CODE|SQLCODE|SQLSTATE|TALLY|EIB[A-Z-]+|DFH[A-Z-]+|WHEN-COMPILED|LENGTH|ADDRESS)$").unwrap()
})
}
fn sig(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.encode_utf16().count() > 120 {
        let mut p = textutil::slice_utf16(&s, 119).0;
        p.push('…');
        p
    } else {
        s
    }
}
fn end(n: Node) -> u32 {
    n.end_position().row as u32 + 1
}
fn first_word(n: Node) -> Option<Node> {
    if n.kind() == "WORD" {
        Some(n)
    } else {
        children(n).into_iter().find_map(first_word)
    }
}
#[derive(Default)]
struct State {
    values: HashMap<String, Option<String>>,
}
impl State {
    fn copy(&self, n: Node, ctx: &mut Context) {
        if let Some(book) = n.child_by_field_name("book") {
            let name = ctx.text(book).trim().trim_matches(['\'', '"']);
            if !name.is_empty() {
                let s = sig(ctx.text(n));
                ctx.emit(
                    "import",
                    name,
                    n,
                    Attributes {
                        signature: Some(&s),
                        ..Default::default()
                    },
                );
                ctx.reference(ctx.top(), "imports", name, n)
            }
        }
    }
    fn exec(&self, n: Node, ctx: &mut Context, from: u32) {
        let text = ctx.text(n);
        let p = patterns();
        for (r, tx) in [(&p.link, false), (&p.tx, true)] {
            if let Some(c) = r.captures(text) {
                let t = c.get(1).map(|m| m.as_str()).or_else(|| {
                    c.get(2)
                        .and_then(|m| self.values.get(&m.as_str().to_ascii_uppercase()))
                        .and_then(|s| s.as_deref())
                });
                if let Some(t) = t {
                    if !tx {
                        ctx.reference(from, "calls", t, n)
                    } else if (1..=4).contains(&t.len())
                        && t.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"$#@".contains(&b))
                    {
                        ctx.reference(
                            from,
                            "calls",
                            &format!("cics-transid:{}", t.to_ascii_uppercase()),
                            n,
                        )
                    }
                }
            }
        }
        if let Some(name) = p.sql.captures(text).and_then(|c| c.get(1)) {
            let s = sig(text);
            ctx.emit(
                "import",
                name.as_str(),
                n,
                Attributes {
                    signature: Some(&s),
                    ..Default::default()
                },
            );
            ctx.reference(from, "imports", name.as_str(), n)
        }
    }
    fn data(&mut self, section: Node, ctx: &mut Context) {
        let entries = children(section);
        let infos = entries
            .iter()
            .map(|n| {
                (n.kind() == "data_description").then(|| {
                    let level = child_kind(*n, "level_number")
                        .and_then(|l| ctx.text(l).parse::<u16>().ok())
                        .unwrap_or(1);
                    (
                        level,
                        child_kind(*n, "entry_name").map(|m| ctx.text(m).trim()),
                    )
                })
            })
            .collect::<Vec<_>>();
        // A group closes immediately before the next peer/ancestor. Sibling
        // source ranges are ordered; close each open level once, including
        // unnamed/FILLER layout entries but not COPY or EXEC rows.
        let mut group_ends = vec![0_u32; entries.len()];
        let mut open: Vec<(u16, usize)> = Vec::new();
        let mut last_data_end = 0;
        for (i, info) in infos.iter().enumerate() {
            if let Some((level, _)) = info {
                if *level != 88 {
                    while open
                        .last()
                        .is_some_and(|(prev, _)| matches!(*level, 1 | 66 | 77) || prev >= level)
                    {
                        let (_, index) = open.pop().unwrap();
                        group_ends[index] = last_data_end;
                    }
                    open.push((*level, i));
                } else {
                    group_ends[i] = end(entries[i]);
                }
                last_data_end = end(entries[i]);
            }
        }
        for (_, index) in open {
            group_ends[index] = last_data_end;
        }
        let base = ctx.stack.len();
        let mut levels = vec![];
        for (i, &n) in entries.iter().enumerate() {
            let Some((level, name)) = infos[i] else {
                match n.kind() {
                    "copy_statement" => self.copy(n, ctx),
                    "exec_statement" => self.exec(n, ctx, ctx.top()),
                    _ => {}
                }
                continue;
            };
            let condition = level == 88;
            let top = |l| matches!(l, 1 | 66 | 77);
            if !condition {
                while levels
                    .last()
                    .is_some_and(|&prev| top(level) || prev >= level)
                {
                    levels.pop();
                    ctx.stack.pop();
                }
            }
            let Some(name) = name.filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("FILLER"))
            else {
                continue;
            };
            let s = sig(ctx.text(n));
            let r = ctx.emit(
                if condition {
                    "constant"
                } else if levels.is_empty() {
                    "variable"
                } else {
                    "field"
                },
                name,
                n,
                Attributes {
                    signature: Some(&s),
                    ..Default::default()
                },
            );
            ctx.extend_end_line(r, group_ends[i]);
            self.values
                .entry(name.to_ascii_uppercase())
                .or_insert_with(|| {
                    patterns()
                        .literal
                        .captures(&s)
                        .and_then(|c| c.get(1))
                        .map(|m| m.as_str().into())
                });
            if !condition {
                levels.push(level);
                ctx.stack.push((r, name.into()))
            }
        }
        ctx.stack.truncate(base);
    }
    fn writes(&self, n: Node, fields: &[&str], from: u32, ctx: &mut Context) {
        for field in fields {
            let mut cursor = n.walk();
            for target in n.children_by_field_name(*field, &mut cursor) {
                if let Some(word) = first_word(target) {
                    let name = ctx.text(word).trim();
                    if !name.is_empty() && !patterns().register.is_match(name) {
                        ctx.reference(from, "references", name, word)
                    }
                }
            }
        }
    }
    fn refs(&self, n: Node, from: u32, ctx: &mut Context) {
        match n.kind() {
            "move_statement" => self.writes(n, &["dst"], from, ctx),
            "add_statement" => self.writes(n, &["to", "giving"], from, ctx),
            "compute_statement" => self.writes(n, &["left"], from, ctx),
            "subtract_statement" => self.writes(
                n,
                if n.child_by_field_name("giving").is_some() {
                    &["giving"]
                } else {
                    &["from"]
                },
                from,
                ctx,
            ),
            "perform_statement_call_proc" => {
                if let Some(p) = n.child_by_field_name("procedure") {
                    for l in children(p).into_iter().filter(|l| l.kind() == "label") {
                        ctx.reference(from, "calls", ctx.text(l).trim(), l)
                    }
                }
            }
            "call_statement" => {
                if let Some(x) = n.child_by_field_name("x").filter(|n| n.kind() == "string") {
                    let name = ctx.text(x).trim_matches(['\'', '"']).trim();
                    if !name.is_empty() {
                        ctx.reference(from, "calls", name, x)
                    }
                }
            }
            "goto_statement" => {
                if let Some(to) = n.child_by_field_name("to") {
                    ctx.reference(from, "calls", ctx.text(to).trim(), to)
                }
            }
            "exec_statement" => self.exec(n, ctx, from),
            "copy_statement" => self.copy(n, ctx),
            _ => {
                for c in children(n) {
                    self.refs(c, from, ctx)
                }
            }
        }
    }
    fn procedure(&self, n: Node, ctx: &mut Context) {
        let items = children(n);
        let mut current = ctx.top();
        let base = ctx.stack.len();
        let mut next_section = end(n);
        let mut next_para = end(n);
        let mut bounds = vec![0; items.len()];
        for (i, &c) in items.iter().enumerate().rev() {
            let sec = c.kind() == "section_header";
            if sec || c.kind() == "paragraph_header" {
                let line = c.start_position().row as u32 + 1;
                bounds[i] = (if sec { next_section } else { next_para }).max(line);
                if sec {
                    next_section = line - 1;
                }
                next_para = line - 1;
            }
        }
        for (i, c) in items.into_iter().enumerate() {
            let sec = c.kind() == "section_header";
            if sec || c.kind() == "paragraph_header" {
                if sec {
                    ctx.stack.truncate(base)
                }
                let name = ctx
                    .text(c)
                    .trim()
                    .trim_end_matches('.')
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                let r = ctx.emit(
                    "function",
                    name,
                    c,
                    Attributes {
                        signature: sec.then_some("SECTION"),
                        ..Default::default()
                    },
                );
                ctx.extend_end_line(r, bounds[i]);
                if sec {
                    ctx.stack.push((r, name.into()))
                }
                current = r;
            } else {
                self.refs(c, current, ctx)
            }
        }
        ctx.stack.truncate(base);
    }
    fn walk(&mut self, n: Node, ctx: &mut Context) {
        match n.kind() {
            "program_definition" => {
                let base = ctx.stack.len();
                if let Some(np) = child_kind(n, "identification_division")
                    .and_then(|id| child_kind(id, "program_name"))
                {
                    let name = ctx
                        .text(np)
                        .trim()
                        .trim_matches(['\'', '"'])
                        .trim_end_matches('.');
                    if !name.is_empty() {
                        let r = ctx.emit("module", name, n, Attributes::default());
                        ctx.stack.push((r, name.into()));
                    }
                }
                for c in children(n) {
                    self.walk(c, ctx)
                }
                ctx.stack.truncate(base);
            }
            "procedure_division" => self.procedure(n, ctx),
            "working_storage_section" | "record_description_list" => self.data(n, ctx),
            "copybook_fragment" if child_kind(n, "record_description_list").is_none() => {
                self.procedure(n, ctx)
            }
            "copy_statement" => self.copy(n, ctx),
            "exec_statement" => self.exec(n, ctx, ctx.top()),
            _ => {
                for c in children(n) {
                    self.walk(c, ctx)
                }
            }
        }
    }
}
pub(crate) fn extract(path: &str, source: &str) -> Result<EmitOut, String> {
    let tree = parse_tree(source, "cobol")?;
    let mut ctx = Context::new(path, source);
    State::default().walk(tree.root_node(), &mut ctx);
    Ok(ctx.finish())
}
