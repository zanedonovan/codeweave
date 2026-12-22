//! Structural Spring config key identities. A source line is not a key.
use super::Writer;
use tree_sitter::{Node, Parser};

pub(super) fn extract(w: &mut Writer<'_>) {
    if w.lang == "properties" {
        properties(w);
    } else {
        yaml(w);
    }
}
fn record(w: &mut Writer<'_>, q: String, start: usize, end: usize) {
    let name = q.rsplit('.').next().unwrap_or(&q);
    let id = cg_kernel::node_id(w.path, "constant", &q, w.pos(start).0);
    let id = w.node("constant", name, q.clone(), id, start..end);
    let n = w.stored(&id);
    n.signature = Some(q);
    n.metadata["configKeyOrigin"] = "structural-v1".into();
}
/// Java Properties.load: a key ends at the first unescaped =, :, or whitespace.
/// Never reinterpret later physical lines of the same logical line as keys.
fn properties(w: &mut Writer<'_>) {
    let mut cont = false;
    let mut offset = 0;
    let mut last_cr = false;
    for physical in w.src.split_inclusive(['\r', '\n']) {
        let start = offset;
        offset += physical.len();
        let crlf = last_cr && physical == "\n";
        last_cr = physical.ends_with('\r');
        if crlf {
            continue;
        }
        let line = physical.trim_end_matches(['\r', '\n']);
        let t = line.trim_start_matches([' ', '\t', '\x0c']);
        if !cont && (t.is_empty() || t.starts_with(['#', '!'])) {
            continue;
        }
        let was_cont = cont;
        cont = t
            .as_bytes()
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count()
            % 2
            == 1;
        if was_cont {
            continue;
        }
        let mut key = String::new();
        let mut escaped = false;
        let mut separated = false;
        for c in t.chars() {
            if escaped {
                // Be conservative about unsupported escapes (including Unicode escapes).
                if !matches!(c, '=' | ':' | ' ' | '.' | '\\') {
                    key.clear();
                    break;
                }
                key.push(c);
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if matches!(c, '=' | ':' | ' ' | '\t' | '\x0c') {
                separated = true;
                break;
            } else {
                key.push(c);
            }
        }
        if !key.is_empty()
            && !escaped
            && separated
            && key.len() <= 1024
            && key.chars().all(|c| {
                c.is_alphanumeric()
                    || matches!(c, '.' | '-' | '_' | '[' | ']' | '=' | ':' | ' ' | '\\')
            })
        {
            record(w, key, start, start + line.len());
        }
    }
}
/// Descend only through mapping VALUE fields whose node is itself a mapping.
/// No traversal into scalars, sequences, aliases, directives, merges, tags or complex keys.
fn yaml(w: &mut Writer<'_>) {
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_yaml::LANGUAGE.into())
        .is_err()
    {
        return;
    }
    let Some(tree) = parser.parse(w.src, None) else {
        return;
    };
    if !tree.root_node().has_error() {
        documents(w, tree.root_node(), 0);
        return;
    }
    // Preserve independently complete earlier documents, never the malformed
    // document itself. A bare source-looking line inside an error is not proof.
    let mut start = 0;
    for at in document_boundaries(tree.root_node()) {
        if at <= start {
            continue;
        }
        let Some(t) = parser.parse(&w.src[start..at], None) else {
            return;
        };
        if t.root_node().has_error() {
            return;
        }
        documents(w, t.root_node(), start);
        start = at;
    }
}
// Only the grammar's explicit document-start TOKEN, never a substring in a scalar.
fn document_boundaries(root: Node<'_>) -> Vec<usize> {
    let mut out = Vec::new();
    let mut c = root.walk();
    loop {
        let n = c.node();
        if n.kind() == "---" && n.start_position().column == 0 {
            out.push(n.start_byte())
        }
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return out;
            }
        }
    }
}
fn documents(w: &mut Writer<'_>, root: Node<'_>, base: usize) {
    let mut cursor = root.walk();
    for doc in root
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "document")
    {
        let mut c = doc.walk();
        for n in doc.named_children(&mut c) {
            if let Some(map) = mapping(n) {
                visit(w, map, "", 0, base);
            }
        }
    }
}
fn single(n: Node<'_>) -> Option<Node<'_>> {
    let mut c = n.walk();
    let mut it = n.named_children(&mut c).filter(|n| !n.is_extra());
    let first = it.next()?;
    it.next().is_none().then_some(first)
}
fn mapping(n: Node<'_>) -> Option<Node<'_>> {
    let child = single(n)?;
    matches!(child.kind(), "block_mapping" | "flow_mapping").then_some(child)
}
fn simple_key<'a>(n: Node<'_>, source: &'a str) -> Option<&'a str> {
    let key = single(n)?;
    let raw = &source[key.byte_range()];
    let text = match key.kind() {
        "plain_scalar" => raw,
        "single_quote_scalar" | "double_quote_scalar" if raw.len() >= 2 => &raw[1..raw.len() - 1],
        _ => return None,
    };
    (!text.is_empty()
        && text.len() <= 256
        && text.chars().all(|c| {
            c.is_alphanumeric()
                || matches!(c, '.' | '-' | '_' | '[' | ']' | ':' | '\\' | '\"' | '\'')
        }))
    .then_some(text)
}
fn visit(w: &mut Writer<'_>, map: Node<'_>, prefix: &str, depth: usize, base: usize) {
    if depth >= 48 {
        return;
    }
    let mut c = map.walk();
    for pair in map
        .named_children(&mut c)
        .filter(|n| matches!(n.kind(), "flow_pair" | "block_mapping_pair"))
    {
        let Some(k) = pair.child_by_field_name("key") else {
            continue;
        };
        let Some(key) = simple_key(k, &w.src[base..]) else {
            continue;
        };
        let q = if prefix.is_empty() {
            key.to_owned()
        } else {
            format!("{prefix}.{key}")
        };
        if q.len() > 1024 {
            continue;
        }
        if let Some(m) = pair.child_by_field_name("value").and_then(mapping) {
            visit(w, m, &q, depth + 1, base)
        } else {
            // Location covers only the key's own source line, never a continuation.
            let line_start = w.src[..base + k.start_byte()]
                .rfind('\n')
                .map_or(0, |i| i + 1);
            let end = base + k.end_byte();
            let line_end = end + w.src[end..].find(['\r', '\n']).unwrap_or(w.src.len() - end);
            record(w, q, line_start, line_end);
        }
    }
}
