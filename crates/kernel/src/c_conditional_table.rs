//! Certificate for a C X-macro header sharing the trailing rows between an enum
//! and an inline struct array. No build flags are guessed: both complete virtual
//! translation units, with the exact row projections, must parse successfully.
//! The caller can use the layout branch's CST only when the including file
//! actually defined its switch. Locations always reference the original input.
use regex::Regex;
use std::{ops::Range, sync::OnceLock};
use tree_sitter::{Node, Parser, Tree};

pub struct Control {
    pub layout: Tree,
    pub switch: String,
    pub line: usize,
    pub column: usize,
}
fn blank(bytes: &mut [u8]) {
    for b in bytes {
        if *b != b'\n' && *b != b'\r' {
            *b = b' '
        }
    }
}
fn children(n: Node) -> Vec<Node> {
    let mut c = n.walk();
    n.named_children(&mut c).collect()
}
fn field<'a>(n: Node<'a>, f: &str) -> Option<Node<'a>> {
    n.child_by_field_name(f)
}
fn parsed(parser: &mut Parser, s: &[u8]) -> Option<Tree> {
    let t = parser.parse(s, None)?;
    crate::limits::validate_tree(&t).ok()?;
    (!t.root_node().has_error()).then_some(t)
}
fn replace(buf: &[u8], edits: &[(Range<usize>, String)]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(buf.len());
    let mut last = 0;
    for (r, with) in edits {
        out.extend_from_slice(buf.get(last..r.start)?);
        out.extend_from_slice(with.as_bytes());
        last = r.end;
    }
    out.extend_from_slice(buf.get(last..)?);
    Some(out)
}
pub fn certify(parser: &mut Parser, src: &str) -> Option<Control> {
    if src.len() > 256 * 1024
        || !src.trim_start().starts_with("#ifdef ")
        || !src.is_ascii()
        || src.contains('\\')
    {
        return None;
    }
    static DEF: OnceLock<Regex> = OnceLock::new();
    let def = DEF.get_or_init(|| {
        Regex::new(r"^define[ \t]+([a-zA-Z_]\w*)\(([a-zA-Z_, \t]+)\)[ \t]+(.+)$").unwrap()
    });
    let mut directives = vec![];
    let mut offset = 0;
    for (i, l) in src.split_inclusive('\n').enumerate() {
        if let Some(d) = l.trim().strip_prefix('#') {
            if directives.len() >= 5 {
                return None;
            }
            directives.push((i, offset..offset + l.len(), d.trim()));
        }
        offset += l.len();
    }
    let [start, yes, otherwise, no, end] = directives.as_slice() else {
        return None;
    };
    let switch = start.2.strip_prefix("ifdef ")?.trim();
    if switch.is_empty()
        || !switch
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || switch.as_bytes()[0].is_ascii_digit()
        || otherwise.2 != "else"
        || end.2 != "endif"
    {
        return None;
    }
    let pos = def.captures(yes.2)?;
    let neg = def.captures(no.2)?;
    let args: Vec<_> = pos[2].split(',').map(str::trim).collect();
    if args.is_empty()
        || args.len() > 16
        || args.iter().any(|a| a.is_empty())
        || args.iter().collect::<std::collections::BTreeSet<_>>().len() != args.len()
        || pos[1] != neg[1]
        || !args.iter().copied().eq(neg[2].split(',').map(str::trim))
    {
        return None;
    }
    let key = args.iter().position(|a| *a == neg[3].trim())?;
    let projection = pos[3]
        .trim()
        .strip_prefix('{')?
        .strip_suffix('}')?
        .split(',')
        .map(|a| args.iter().position(|p| *p == a.trim()))
        .collect::<Option<Vec<_>>>()?;
    let mut y = src.as_bytes().to_vec();
    blank(&mut y[start.1.clone()]);
    blank(&mut y[otherwise.1.start..end.1.end]);
    let mut n = src.as_bytes().to_vec();
    blank(&mut n[start.1.start..otherwise.1.end]);
    blank(&mut n[end.1.clone()]);
    let layout = parsed(parser, &y)?;
    let tops = children(layout.root_node());
    if tops.iter().any(|n| {
        !matches!(
            n.kind(),
            "preproc_function_def" | "type_definition" | "declaration" | "comment"
        )
    }) {
        return None;
    }
    let decls = tops
        .into_iter()
        .filter(|x| x.kind() == "declaration")
        .collect::<Vec<_>>();
    let [d] = decls.as_slice() else { return None };
    let t = field(*d, "type")?;
    if t.kind() != "struct_specifier" || field(t, "body").is_none() {
        return None;
    }
    let init = field(*d, "declarator")?;
    if field(init, "declarator")?.kind() != "array_declarator" {
        return None;
    }
    let rows = children(field(init, "value")?);
    if rows.is_empty() || rows.len() > 300 {
        return None;
    }
    let mut ypos = Vec::new();
    let mut npos = Vec::new();
    for row in rows {
        if row.kind() != "call_expression"
            || row.start_byte() < end.1.end
            || src[field(row, "function")?.byte_range()] != pos[1]
        {
            return None;
        }
        let vs = children(field(row, "arguments")?);
        if vs.len() != args.len()
            || vs[key].kind() != "identifier"
            || vs
                .iter()
                .any(|v| !matches!(v.kind(), "identifier" | "number_literal" | "string_literal"))
        {
            return None;
        }
        let body = projection
            .iter()
            .map(|&i| &src[vs[i].byte_range()])
            .collect::<Vec<_>>()
            .join(",");
        ypos.push((row.byte_range(), format!("{{{body}}}")));
        npos.push((row.byte_range(), src[vs[key].byte_range()].to_owned()));
    }
    parsed(parser, &replace(&y, &ypos)?)?;
    let et = parsed(parser, &replace(&n, &npos)?)?;
    let enums = children(et.root_node());
    if enums.iter().any(|e| {
        !matches!(
            e.kind(),
            "preproc_function_def" | "enum_specifier" | "comment"
        )
    }) || enums
        .iter()
        .filter(|e| e.kind() == "enum_specifier")
        .count()
        != 1
    {
        return None;
    }
    Some(Control {
        layout,
        switch: switch.into(),
        line: start.0 + 1,
        column: src[start.1.clone()].find('#')?,
    })
}
