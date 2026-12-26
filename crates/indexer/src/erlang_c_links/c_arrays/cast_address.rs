//! C's pinned CST parses a typedef-name cast followed by &identifier as a
//! binary expression. Reinterpret only a certified same-unit static slot;
//! ordinary binary expressions, calls and other cast shapes remain untouched.
use super::*;

const MAX_NODES: usize = 16_384;
const MAX_DEPTH: usize = 96;
const MAX_PROOFS: usize = 32;

fn exact_nodes(n: Node<'_>, named: &[Node<'_>], punctuation: &[&str]) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .filter(|c| !c.is_extra() && c.is_named())
        .eq(named.iter().copied())
        && (0..n.child_count())
            .filter_map(|i| n.child(i))
            .filter(|c| !c.is_extra() && !c.is_named())
            .map(|c| c.kind())
            .eq(punctuation.iter().copied())
}
fn binary_parts<'t>(n: Node<'t>) -> Option<(Node<'t>, Node<'t>)> {
    if n.kind() != "binary_expression" || n.has_error() {
        return None;
    }
    let left = field(n, "left")?;
    let op = field(n, "operator")?;
    let right = field(n, "right")?;
    if left.kind() != "parenthesized_expression"
        || op.kind() != "&"
        || right.kind() != "identifier"
        || !exact_nodes(n, &[left, right], &["&"])
    {
        return None;
    }
    let id = left.named_child(0)?;
    (id.kind() == "identifier" && exact_nodes(left, &[id], &["(", ")"])).then_some((id, right))
}
pub(super) fn candidate(n: Node<'_>) -> bool {
    binary_parts(n).is_some()
}
fn ascii_ident(s: &str) -> bool {
    let mut b = s.bytes();
    b.next()
        .is_some_and(|v| v.is_ascii_alphabetic() || v == b'_')
        && b.all(|v| v.is_ascii_alphanumeric() || v == b'_')
}

pub(super) struct CastProof<'t> {
    namespace: Vec<Node<'t>>,
    attempts: usize,
}
impl<'t> CastProof<'t> {
    pub(super) fn new(top: &[Node<'t>], s: &str) -> Option<Self> {
        if s.len() > 256 * 1024 || top.len() > 128 {
            return None;
        }
        let root = top.first()?.parent()?;
        if root.kind() != "translation_unit" || root.has_error() {
            return None;
        }
        let mut namespace = Vec::new();
        let mut stack = vec![(root, 0usize, false)];
        let mut visited = 0;
        while let Some((n, depth, in_body)) = stack.pop() {
            visited += 1;
            if depth > MAX_DEPTH
                || visited > MAX_NODES
                || n.is_missing()
                || n.is_error()
                || n.kind().starts_with("preproc_")
            {
                return None;
            }
            if !in_body
                && matches!(
                    n.kind(),
                    "identifier" | "type_identifier" | "field_identifier"
                )
            {
                namespace.push(n);
            }
            let body = if n.kind() == "function_definition" && n.parent() == Some(root) {
                field(n, "body")
            } else {
                None
            };
            if n.child_count() > MAX_NODES.saturating_sub(visited + stack.len()) {
                return None;
            }
            for i in 0..n.child_count() {
                let child = n.child(i)?;
                stack.push((child, depth + 1, in_body || Some(child) == body));
            }
        }
        Some(Self {
            namespace,
            attempts: 0,
        })
    }
    pub(super) fn recover<'s>(
        &mut self,
        top: &[Node<'t>],
        s: &'s str,
        ty: &str,
        d: Node<'t>,
        init: Node<'t>,
        list: Node<'t>,
        value: Node<'t>,
    ) -> Option<&'s str> {
        let (cast_id, target_id) = binary_parts(value)?;
        if self.attempts >= MAX_PROOFS {
            return None;
        }
        self.attempts += 1;
        let alias = text(s, cast_id);
        let target = text(s, target_id);
        if alias != ty || alias == target || !ascii_ident(alias) || !ascii_ident(target) {
            return None;
        }
        let t = field(d, "type")?;
        let st = children(d)
            .into_iter()
            .find(|x| x.kind() == "storage_class_specifier")?;
        let array = field(init, "declarator")?;
        let id = field(array, "declarator")?;
        let size = field(array, "size")?;
        let count = decimal(text(s, size))?;
        let array_name = text(s, id);
        if d.kind() != "declaration"
            || t.kind() != "type_identifier"
            || text(s, t) != ty
            || text(s, st) != "static"
            || !exact_nodes(d, &[st, t, init], &[";"])
            || init.kind() != "init_declarator"
            || !exact_nodes(init, &[array, list], &["="])
            || array.kind() != "array_declarator"
            || id.kind() != "identifier"
            || !ascii_ident(array_name)
            || array_name == alias
            || array_name == target
            || size.kind() != "number_literal"
            || count == 0
            || count > 32
            || !exact_nodes(array, &[id, size], &["[", "]"])
            || list.kind() != "initializer_list"
            || value.parent() != Some(list)
        {
            return None;
        }
        let rows = children(list)
            .into_iter()
            .filter(|n| !n.is_extra())
            .collect::<Vec<_>>();
        if rows.len() > count || rows.iter().any(|r| r.kind() == "initializer_pair") {
            return None;
        }

        let mut aliases = top.iter().copied().filter_map(|n| {
            if n.kind() != "type_definition" {
                return None;
            }
            let aid = declarator(field(n, "declarator")?)?;
            (text(s, aid) == alias).then_some((n, aid))
        });
        let (alias_decl, alias_decl_id) = aliases.next()?;
        if aliases.next().is_some() || alias_decl.end_byte() > d.start_byte() {
            return None;
        }
        let mut providers = top.iter().copied().filter_map(|n| {
            if n.kind() != "function_definition" {
                return None;
            }
            let pid = declarator(field(n, "declarator")?)?;
            (text(s, pid) == target).then_some((n, pid))
        });
        let (provider, provider_id) = providers.next()?;
        if providers.next().is_some()
            || provider.end_byte() > d.start_byte()
            || !crate::import_evidence::same_tu_c_cast_types(alias_decl, provider, s, alias, target)
        {
            return None;
        }
        // Every matching ordinary spelling outside actual function bodies
        // must be the selected declaration or an exact non-declaration use.
        for &n in &self.namespace {
            let spelling = text(s, n);
            if spelling != alias && spelling != target {
                continue;
            }
            if n == alias_decl_id || n == provider_id {
                continue;
            }
            let p = n.parent()?;
            if spelling == alias {
                if n.kind() == "type_identifier"
                    && p.kind() == "declaration"
                    && field(p, "type") == Some(n)
                {
                    continue;
                }
                if p.parent().is_some_and(|b| {
                    binary_parts(b).is_some_and(|(a, _)| a == n)
                        && b.parent().is_some_and(|l| l.kind() == "initializer_list")
                }) {
                    continue;
                }
            } else if n.kind() == "identifier" {
                if p.kind() == "initializer_list" {
                    continue;
                }
                if p.kind() == "pointer_expression"
                    && field(p, "argument") == Some(n)
                    && field(p, "operator").is_some_and(|op| op.kind() == "&")
                    && exact_nodes(p, &[n], &["&"])
                    && p.parent().is_some_and(|l| l.kind() == "initializer_list")
                {
                    continue;
                }
                if binary_parts(p).is_some_and(|(_, b)| b == n)
                    && p.parent().is_some_and(|l| l.kind() == "initializer_list")
                {
                    continue;
                }
            }
            return None;
        }
        Some(target)
    }
}
