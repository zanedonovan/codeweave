//! Exact source certificates for the observed ordinary Kotlin JVM SCIP forms.
//! Complete identities come from the compiler, never from a nearby spelling.
use crate::factory_sites::{children, exact_one, text, tree};
use cg_core::{GraphFile, Node as GraphNode};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

type Span = (usize, usize, usize);
type Bounds = (usize, usize);
type Group<'s> = (&'static str, &'s str, usize);
const JVM_LOCAL: &str = "scip-java maven . . ";

#[derive(Default)]
pub(super) struct Syntax {
    names: BTreeMap<Span, Name>,
    calls: BTreeMap<Span, String>,
}
struct Name {
    id: String,
    shape: &'static str,
    /// Actual producer path before the terminal Type or Method delimiter.
    raw_name: String,
    declaration: Bounds,
    /// Exact graph containment class; the class must survive its own census.
    owner: Option<String>,
}

impl Syntax {
    pub(super) fn definition(
        &self,
        span: Span,
        token: &str,
        name: &str,
        shape: &str,
        symbol: &str,
    ) -> Option<&str> {
        let d = self.names.get(&span)?;
        if token != name || d.shape != shape {
            return None;
        }
        // Observed official standalone emitter owns these package/type paths
        // with the local Maven placeholder. No guessed file facade, getter,
        // constructor, backtick translation or arbitrary package substitution.
        let terminal = symbol
            .strip_prefix(JVM_LOCAL)?
            .strip_prefix(d.raw_name.as_str())?;
        let compatible = if shape == "type" {
            terminal == "#"
        } else {
            terminal == "()."
                || terminal
                    .strip_prefix("(+")
                    .and_then(|s| s.strip_suffix(")."))
                    .is_some_and(|s| {
                        !s.is_empty()
                            && !s.starts_with('0')
                            && s.bytes().all(|c| c.is_ascii_digit())
                    })
        };
        compatible.then_some(d.id.as_str())
    }
    pub(super) fn invoked(
        &self,
        span: Span,
        token: &str,
        name: &str,
        shape: &str,
        caller: &str,
    ) -> bool {
        // The observed Function1.invoke reference is a value invocation, not
        // evidence for an ordinary chosen callee, even if written explicitly.
        shape == "method"
            && token == name
            && name != "invoke"
            && self.calls.get(&span).is_some_and(|owner| owner == caller)
    }
}

fn bounds(n: Node<'_>) -> Bounds {
    (n.start_byte(), n.end_byte())
}
fn span(n: Node<'_>) -> Option<Span> {
    let (a, z) = (n.start_position(), n.end_position());
    (a.row == z.row && a.column < z.column).then_some((a.row, a.column, z.column))
}
fn plain(s: &str) -> bool {
    let mut b = s.bytes();
    b.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn identifier(n: Node<'_>) -> Option<Node<'_>> {
    exact_one(children(n).filter(|c| matches!(c.kind(), "simple_identifier" | "type_identifier")))
}
fn type_decl(n: Node<'_>) -> bool {
    matches!(
        n.kind(),
        "class_declaration" | "object_declaration" | "type_alias"
    )
}
fn group<'s>(n: Node<'_>, src: &'s str) -> Option<Group<'s>> {
    let family = if n.kind() == "function_declaration" {
        "function"
    } else if type_decl(n) {
        "type"
    } else {
        return None;
    };
    let name = text(identifier(n)?, src);
    // Unsupported backticks still count as a competitor for the same plain
    // spelling. Likewise local/nested declarations count before eligibility.
    let name = name
        .strip_prefix('`')
        .and_then(|s| s.strip_suffix('`'))
        .unwrap_or(name);
    Some((family, name, n.start_position().row))
}
fn ordinary_class(n: Node<'_>) -> bool {
    n.kind() == "class_declaration"
        && n.child(0).is_some_and(|c| c.kind() == "class")
        && children(n).all(|c| {
            matches!(
                c.kind(),
                "type_identifier" | "primary_constructor" | "class_body"
            )
        })
}
fn ordinary_function(n: Node<'_>) -> bool {
    if n.kind() != "function_declaration" {
        return false;
    }
    let kids: Vec<_> = children(n).collect();
    // Ordinary direct function only. A receiver/type parameter/modifier
    // before the name is not this profile. No unsupported signature suffix,
    // anonymous/generated accessor, or missing body can certify the owner.
    kids.first()
        .is_some_and(|x| x.kind() == "simple_identifier")
        && kids
            .get(1)
            .is_some_and(|x| x.kind() == "function_value_parameters")
        && kids.last().is_some_and(|x| x.kind() == "function_body")
        && matches!(kids.len(), 3 | 4)
        && (kids.len() == 3
            || matches!(
                kids[2].kind(),
                "user_type" | "nullable_type" | "function_type"
            ))
}

struct Anchors<'a> {
    path: &'a str,
    ids: BTreeMap<&'a str, usize>,
    coords: BTreeMap<(usize, &'a str), Vec<(&'a GraphNode, Option<usize>)>>,
    parents: BTreeMap<&'a str, Vec<&'a str>>,
    file: Option<&'a GraphNode>,
}
impl<'a> Anchors<'a> {
    fn new(f: &'a GraphFile, src: &str) -> Self {
        let mut ids = BTreeMap::<_, usize>::new();
        let mut parents = BTreeMap::<_, Vec<_>>::new();
        for n in &f.nodes {
            *ids.entry(n.id.as_str()).or_default() += 1;
        }
        for e in f.edges.iter().filter(|e| e.kind == "contains") {
            parents
                .entry(e.target.as_str())
                .or_default()
                .push(e.source.as_str());
        }
        // Coordinate-only sentinel makes the real EOF boundary available,
        // without changing the source passed to the pinned CST.
        let s = if src.ends_with('\n') {
            std::borrow::Cow::Borrowed(src)
        } else {
            std::borrow::Cow::Owned(format!("{src}\n"))
        };
        let positions: BTreeMap<_, _> = crate::lexical::positioned_offsets(
            &s,
            f.nodes.iter().enumerate().flat_map(|(i, n)| {
                [
                    (2 * i, n.start_line, n.start_column),
                    (2 * i + 1, n.end_line, n.end_column),
                ]
            }),
        )
        .into_iter()
        .collect();
        let mut coords = BTreeMap::<_, Vec<_>>::new();
        for (i, n) in f.nodes.iter().enumerate() {
            if !matches!(n.kind.as_str(), "file" | "import") {
                if let Some(&start) = positions.get(&(2 * i)) {
                    coords
                        .entry((start, n.name.as_str()))
                        .or_default()
                        .push((n, positions.get(&(2 * i + 1)).copied()));
                }
            }
        }
        let file = exact_one(f.nodes.iter().filter(|n| n.kind == "file")).filter(|n| {
            n.file_path == f.path && n.language == "kotlin" && ids.get(n.id.as_str()) == Some(&1)
        });
        Self {
            path: &f.path,
            ids,
            coords,
            parents,
            file,
        }
    }
    fn row(
        &self,
        n: Node<'_>,
        name: &str,
        kind: &str,
        qualified: &str,
        parent: &str,
    ) -> Option<&'a GraphNode> {
        let [(row, end)] = self.coords.get(&(n.start_byte(), name))?.as_slice() else {
            return None;
        };
        (row.kind == kind
            && row.qualified_name == qualified
            && self.ids.get(row.id.as_str()) == Some(&1)
            && row.file_path == self.path
            && row.language == "kotlin"
            && *end == Some(n.end_byte())
            && matches!(self.parents.get(row.id.as_str()).map(Vec::as_slice), Some([p]) if *p == parent))
            .then_some(*row)
    }
}

struct Package<'a> {
    path: String,
    qualified: String,
    parent: &'a str,
}
fn package<'a>(root: Node<'_>, src: &str, a: &Anchors<'a>) -> Option<Package<'a>> {
    let file = a.file?;
    let headers: Vec<_> = children(root)
        .filter(|c| c.kind() == "package_header")
        .collect();
    match headers.as_slice() {
        [] => Some(Package {
            path: String::new(),
            qualified: String::new(),
            parent: &file.id,
        }),
        [header] => {
            let id = exact_one(children(*header).filter(|x| x.kind() == "identifier"))?;
            let name = text(id, src);
            if !name.split('.').all(plain) {
                return None;
            }
            let parent = a.row(*header, name, "namespace", name, &file.id)?;
            Some(Package {
                path: format!("{}/", name.replace('.', "/")),
                qualified: format!("{name}::"),
                parent: &parent.id,
            })
        }
        _ => None,
    }
}

fn enclosing_function(mut call: Node<'_>) -> Option<Bounds> {
    while let Some(p) = call.parent() {
        if p.kind() == "function_declaration" {
            return Some(bounds(p));
        }
        if matches!(
            p.kind(),
            "class_declaration"
                | "object_declaration"
                | "object_literal"
                | "companion_object"
                | "secondary_constructor"
                | "anonymous_initializer"
                | "getter"
                | "setter"
                | "lambda_literal"
                | "anonymous_function"
                | "function_literal"
        ) {
            return None;
        }
        call = p;
    }
    None
}
fn callee<'t>(n: Node<'t>, src: &str) -> Option<Node<'t>> {
    if n.kind() != "call_expression" {
        return None;
    }
    let [base, suffix]: [Node<'_>; 2] = children(n).collect::<Vec<_>>().try_into().ok()?;
    if suffix.kind() != "call_suffix"
        || !matches!(children(suffix).collect::<Vec<_>>().as_slice(), [a] if a.kind() == "value_arguments")
    {
        return None;
    }
    let name = if base.kind() == "simple_identifier" {
        base
    } else if base.kind() == "navigation_expression" {
        let [_, tail]: [Node<'_>; 2] = children(base).collect::<Vec<_>>().try_into().ok()?;
        if tail.kind() != "navigation_suffix" || !tail.child(0).is_some_and(|c| c.kind() == ".") {
            return None;
        }
        exact_one(children(tail).filter(|c| c.kind() == "simple_identifier"))?
    } else {
        return None;
    };
    plain(text(name, src)).then_some(name)
}

pub(super) fn inspect(f: &GraphFile, src: &str) -> Syntax {
    let Some(t) = tree("kotlin", src) else {
        return Syntax::default();
    };
    let root = t.root_node();
    let a = Anchors::new(f, src);
    let Some(pkg) = package(root, src, &a) else {
        return Syntax::default();
    };
    let mut proposed = BTreeMap::<Span, Vec<(Group<'_>, Name)>>::new();
    let mut add = |decl: Node<'_>,
                   id: Node<'_>,
                   kind: &str,
                   shape,
                   raw_name: String,
                   qualified: String,
                   parent: &str,
                   owner: Option<String>| {
        let name = text(id, src);
        if !plain(name) {
            return;
        }
        if let (Some(s), Some(g), Some(row)) = (
            span(id),
            group(decl, src),
            a.row(decl, name, kind, &qualified, parent),
        ) {
            proposed.entry(s).or_default().push((
                g,
                Name {
                    id: row.id.clone(),
                    shape,
                    raw_name,
                    declaration: bounds(decl),
                    owner,
                },
            ));
        }
    };
    for decl in children(root) {
        let Some(id) = identifier(decl) else { continue };
        let name = text(id, src);
        if !plain(name) {
            continue;
        }
        if ordinary_class(decl) {
            let qualified = format!("{}{name}", pkg.qualified);
            let Some(row) = a.row(decl, name, "class", &qualified, pkg.parent) else {
                continue;
            };
            let raw = format!("{}{name}", pkg.path);
            add(
                decl,
                id,
                "class",
                "type",
                raw.clone(),
                qualified.clone(),
                pkg.parent,
                None,
            );
            if let Some(body) = exact_one(children(decl).filter(|c| c.kind() == "class_body")) {
                for member in children(body).filter(|n| ordinary_function(*n)) {
                    let Some(mid) = identifier(member) else {
                        continue;
                    };
                    let mn = text(mid, src);
                    add(
                        member,
                        mid,
                        "method",
                        "method",
                        format!("{raw}#{mn}"),
                        format!("{qualified}::{mn}"),
                        &row.id,
                        Some(row.id.clone()),
                    );
                }
            }
        } else if ordinary_function(decl) {
            add(
                decl,
                id,
                "function",
                "method",
                format!("{}{name}", pkg.path),
                format!("{}{name}", pkg.qualified),
                pkg.parent,
                None,
            );
        }
    }
    let mut counts = BTreeMap::<Group<'_>, usize>::new();
    let mut call_nodes = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        stack.extend(children(n));
        if let Some(g) = group(n, src) {
            *counts.entry(g).or_default() += 1;
        }
        if n.kind() == "call_expression" {
            call_nodes.push(n);
        }
    }
    let mut unique: Vec<_> = proposed
        .into_iter()
        .filter_map(|(s, mut rows)| (rows.len() == 1).then(|| (s, rows.pop().unwrap())))
        .collect();
    fn complete<'s>(
        items: &[(Span, (Group<'s>, Name))],
        all: &BTreeMap<Group<'s>, usize>,
    ) -> BTreeSet<Group<'s>> {
        let mut counts = BTreeMap::<_, usize>::new();
        for (_, (g, _)) in items {
            *counts.entry(*g).or_default() += 1;
        }
        counts
            .into_iter()
            .filter_map(|(g, n)| (all.get(&g) == Some(&n)).then_some(g))
            .collect()
    }
    let groups = complete(&unique, &counts);
    unique.retain(|(_, (g, _))| groups.contains(g));
    let types: BTreeSet<_> = unique
        .iter()
        .filter(|(_, (_, d))| d.shape == "type")
        .map(|(_, (_, d))| d.id.clone())
        .collect();
    unique.retain(|(_, (_, d))| d.owner.as_ref().is_none_or(|id| types.contains(id)));
    let groups = complete(&unique, &counts);
    let names: BTreeMap<_, _> = unique
        .into_iter()
        .filter_map(|(s, (g, d))| groups.contains(&g).then_some((s, d)))
        .collect();
    let owners: BTreeMap<_, _> = names
        .values()
        .filter(|d| d.shape == "method")
        .map(|d| (d.declaration, d.id.as_str()))
        .collect();
    let mut sites = BTreeMap::<Span, Vec<String>>::new();
    for n in call_nodes {
        if let Some((s, id)) = callee(n, src)
            .and_then(span)
            .zip(enclosing_function(n).and_then(|b| owners.get(&b)))
        {
            sites.entry(s).or_default().push((*id).into());
        }
    }
    let calls = sites
        .into_iter()
        .filter_map(|(s, mut ids)| (ids.len() == 1).then(|| (s, ids.pop().unwrap())))
        .collect();
    Syntax { names, calls }
}

/// The same certified full compiler identity cannot identify two distinct
/// declarations, even when one occurrence was not individually publishable
/// after a conflicting second symbol at that node. Include existing accepted
/// foreign-language pins for the same key; clear only the actually ambiguous
/// key, leaving all unrelated compiler symbols untouched. The observed local
/// Maven placeholder joins only within this repository.
#[derive(Default)]
pub(super) struct Claims {
    kotlin: BTreeSet<String>,
    admitted: BTreeMap<String, BTreeSet<(String, String)>>,
}
impl Claims {
    pub(super) fn kotlin(&mut self, symbol: &str) {
        self.kotlin.insert(symbol.into());
    }
    /// Capture accepted source candidates before each node's competing
    /// symbol set is collapsed. A legitimate competing Java declaration
    /// that failed its own per-node publication still vetoes a unique
    /// Kotlin join for this exact same raw key.
    pub(super) fn candidates(&mut self, path: &str, pins: &BTreeMap<String, BTreeSet<String>>) {
        for (id, symbols) in pins {
            for symbol in symbols {
                self.admitted
                    .entry(symbol.clone())
                    .or_default()
                    .insert((path.into(), id.clone()));
            }
        }
    }
    pub(super) fn retract(
        self,
        files: &mut [GraphFile],
        applied: &BTreeSet<(String, String)>,
    ) -> (usize, usize) {
        let mut all = self.admitted;
        all.retain(|key, _| self.kotlin.contains(key));
        if all.is_empty() {
            return (0, 0);
        }
        for f in files.iter() {
            for n in &f.nodes {
                if let Some(set) = n.scip_symbol.as_ref().and_then(|s| all.get_mut(s)) {
                    set.insert((f.path.clone(), n.id.clone()));
                }
            }
        }
        let ambiguous: BTreeSet<_> = all
            .into_iter()
            .filter_map(|(sym, d)| (d.len() > 1).then_some(sym))
            .collect();
        let mut removed = 0;
        let mut total = 0;
        for f in files {
            for n in &mut f.nodes {
                if n.scip_symbol
                    .as_ref()
                    .is_some_and(|sym| ambiguous.contains(sym))
                {
                    n.scip_symbol = None;
                    total += 1;
                    removed += usize::from(applied.contains(&(f.path.clone(), n.id.clone())));
                }
            }
        }
        (removed, total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{apply, Docs};
    use crate::wire::{Document, Occurrence};
    const WALLET: &str =
        include_str!("../../tests/fixtures/kotlin_scip_authority_v2/ledger/Wallet.kt");
    const CART: &str = include_str!("../../tests/fixtures/kotlin_scip_authority_v2/ledger/Cart.kt");
    const PEER: &str = include_str!("../../tests/fixtures/kotlin_scip_authority_v2/ledger/Peer.kt");
    const COLLISION: &str =
        include_str!("../../tests/fixtures/kotlin_scip_authority_v2/ledger/Collision.kt");
    const CRLF: &str = include_str!("../../tests/fixtures/kotlin_scip_authority_v2/ledger/CrLf.kt");
    const PAY: &str = "scip-java maven . . ledger/Wallet#pay().";
    const PEER_PAY: &str = "scip-java maven . . ledger/Peer#pay().";

    fn source_span(s: &str, row: usize, token: &str, occurrence: usize) -> Span {
        let line = s.split('\n').nth(row).unwrap();
        let (start, _) = line.match_indices(token).nth(occurrence).unwrap();
        (row, start, start + token.len())
    }
    /// Authored fixture anchors are independent of the subject CST/graph.
    /// Require exactly one literal line, then a complete identifier token.
    fn fixture_span(s: &str, line_prefix: &str, token: &str, occurrence: usize) -> Span {
        let mut lines = s
            .split('\n')
            .enumerate()
            .filter(|(_, l)| l.trim_start().starts_with(line_prefix));
        let (row, line) = lines.next().expect("authored fixture line exists");
        assert!(
            lines.next().is_none(),
            "ambiguous authored line {line_prefix}"
        );
        let ident_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        let (start, _) = line
            .match_indices(token)
            .filter(|(at, _)| {
                let at = *at;
                (at == 0 || !ident_byte(line.as_bytes()[at - 1]))
                    && line
                        .as_bytes()
                        .get(at + token.len())
                        .is_none_or(|b| !ident_byte(*b))
            })
            .nth(occurrence)
            .expect("authored identifier occurrence exists");
        (row, start, start + token.len())
    }
    fn wallet_pay(occurrence: usize) -> Span {
        fixture_span(WALLET, "fun pay(value: Int)", "pay", occurrence)
    }
    fn wallet_label() -> Span {
        fixture_span(WALLET, "fun pay(label: String)", "pay", 0)
    }
    fn peer_pay() -> Span {
        fixture_span(PEER, "fun pay(value: Int)", "pay", 0)
    }
    fn cart_span(name: &str, token: &str) -> Span {
        fixture_span(CART, &format!("fun {name}("), token, 0)
    }
    fn fixture_occ(source: &str, (row, start, end): Span, symbol: &str, roles: i32) -> Occurrence {
        // For ASCII lines byte and UTF-16 columns agree. For non-ASCII we
        // supply the same numeric *UTF-16* range to explicit and unknown
        // encoding cases; unknown must abstain, not guess this encoding.
        let line = source.split('\n').nth(row).unwrap();
        let col = |b| i32::try_from(line[..b].encode_utf16().count()).unwrap();
        occ(
            i32::try_from(row).unwrap(),
            col(start),
            col(end),
            symbol,
            roles,
        )
    }

    fn graph(path: &str, src: &str, lang: &str) -> GraphFile {
        let mut f = cg_extract::extract(path, src, lang).unwrap();
        f.source = Some(src.into());
        f
    }
    fn symbol(tail: &str) -> String {
        format!("{JVM_LOCAL}{tail}")
    }
    fn node_id<'a>(f: &'a GraphFile, name: &str) -> &'a str {
        exact_one(f.nodes.iter().filter(|n| n.name == name))
            .unwrap()
            .id
            .as_str()
    }
    fn occ(row: i32, a: i32, b: i32, symbol: &str, roles: i32) -> Occurrence {
        Occurrence {
            range: vec![row, a, b],
            symbol: symbol.into(),
            roles,
            ..Default::default()
        }
    }
    fn doc(f: &GraphFile, source: &str, encoding: i32, occurrences: Vec<Occurrence>) -> Document {
        Document {
            path: f.path.clone(),
            text: source.into(),
            encoding,
            occurrences,
            ..Default::default()
        }
    }

    #[test]
    fn exact_kotlin_declarations_owner_terminal_and_canonical_collision() {
        let f = graph("ledger/Wallet.kt", WALLET, "kotlin");
        let s = inspect(&f, WALLET);
        let class = fixture_span(WALLET, "class Wallet(", "Wallet", 0);
        assert_eq!(
            s.definition(class, "Wallet", "Wallet", "type", &symbol("ledger/Wallet#")),
            Some(node_id(&f, "Wallet"))
        );
        assert!(s
            .definition(
                class,
                "Wallet",
                "<init>",
                "method",
                &symbol("ledger/Wallet#`<init>`().")
            )
            .is_none());
        let decl = wallet_pay(0);
        let use_at = wallet_pay(1);
        assert_eq!(decl.0, use_at.0);
        assert_ne!(decl, use_at);
        assert!(WALLET
            .split('\n')
            .nth(use_at.0)
            .unwrap()
            .contains("else pay("));
        let p = s.definition(decl, "pay", "pay", "method", PAY).unwrap();
        assert!(s.definition(use_at, "pay", "pay", "method", PAY).is_none());
        for wrong in [
            "ledger/Peer#pay().",
            "other/Wallet#pay().",
            "ledger/Wallet#pay.",
            "ledger/Wallet#pay(+0).",
            "ledger/Wallet#pay(bad).",
        ] {
            assert!(
                s.definition(decl, "pay", "pay", "method", &symbol(wrong))
                    .is_none(),
                "{wrong}"
            );
        }
        assert!(s
            .definition(
                decl,
                "pay",
                "pay",
                "method",
                "scip-java maven artifact version ledger/Wallet#pay()."
            )
            .is_none());
        let p2 = s
            .definition(
                wallet_label(),
                "pay",
                "pay",
                "method",
                &symbol("ledger/Wallet#pay(+1)."),
            )
            .unwrap();
        assert_ne!(p, p2);
        assert!(s
            .definition(
                fixture_span(WALLET, "class Wallet(", "seed", 0),
                "seed",
                "seed",
                "term",
                &symbol("ledger/Wallet#seed.")
            )
            .is_none());
        let mut malformed = f.clone();
        let mut duplicate = malformed.nodes.iter().find(|n| n.id == p).unwrap().clone();
        duplicate.id.push_str("-other");
        duplicate.end_line = u32::MAX;
        malformed.nodes.push(duplicate);
        assert!(inspect(&malformed, WALLET)
            .definition(decl, "pay", "pay", "method", PAY)
            .is_none());
        let mut wrong_owner = f.clone();
        let method = wrong_owner.nodes.iter_mut().find(|n| n.id == p).unwrap();
        method.qualified_name = "ledger::Peer::pay".into();
        assert!(inspect(&wrong_owner, WALLET)
            .definition(decl, "pay", "pay", "method", PAY)
            .is_none());
        let mut wrong_contains = f.clone();
        wrong_contains
            .edges
            .retain(|e| e.target != p || e.kind != "contains");
        assert!(inspect(&wrong_contains, WALLET)
            .definition(decl, "pay", "pay", "method", PAY)
            .is_none());
        let c = graph("ledger/Collision.kt", COLLISION, "kotlin");
        let cs = inspect(&c, COLLISION);
        let a = fixture_span(COLLISION, "fun echo(value: Int)", "echo", 0);
        let b = fixture_span(COLLISION, "fun echo(value: Int)", "echo", 1);
        assert_eq!(a.0, b.0);
        assert_ne!(a, b);
        assert!(COLLISION
            .split('\n')
            .nth(a.0)
            .unwrap()
            .contains("; fun echo("));
        let e1 = cs
            .definition(
                a,
                "echo",
                "echo",
                "method",
                &symbol("ledger/Collision#echo()."),
            )
            .unwrap();
        let e2 = cs
            .definition(
                b,
                "echo",
                "echo",
                "method",
                &symbol("ledger/Collision#echo(+1)."),
            )
            .unwrap();
        assert_ne!(e1, e2);
        let raw = cg_extract::extract_raw("ledger/Collision.kt", COLLISION, "kotlin").unwrap();
        let mut partial = c.clone();
        partial.nodes.retain(|n| n.id != e2);
        for bad in [&raw, &partial] {
            let bad = inspect(bad, COLLISION);
            assert!(bad
                .definition(
                    a,
                    "echo",
                    "echo",
                    "method",
                    &symbol("ledger/Collision#echo().")
                )
                .is_none());
            assert!(bad
                .definition(
                    b,
                    "echo",
                    "echo",
                    "method",
                    &symbol("ledger/Collision#echo(+1).")
                )
                .is_none());
        }
    }

    #[test]
    fn explicit_kotlin_call_exact_terminal_and_containing_owner() {
        let f = graph("ledger/Cart.kt", CART, "kotlin");
        let s = inspect(&f, CART);
        let call = cart_span("fromWallet", "pay");
        assert!(s.invoked(call, "pay", "pay", "method", node_id(&f, "fromWallet")));
        assert!(!s.invoked(call, "pay", "pay", "method", node_id(&f, "fromPeer")));
        assert!(!s.invoked(call, "pay", "pay", "term", node_id(&f, "fromWallet")));
        assert!(!s.invoked(call, "pay", "other", "method", node_id(&f, "fromWallet")));
        let held = cart_span("held", "pay");
        assert!(!s.invoked(held, "pay", "pay", "method", node_id(&f, "held")));
        let getter = cart_span("fields", "seed");
        assert!(!s.invoked(getter, "seed", "getSeed", "method", node_id(&f, "fields")));
        let ctor = cart_span("fromNew", "Wallet");
        assert!(CART.split('\n').nth(ctor.0).unwrap()[ctor.2..].starts_with('('));
        assert!(!s.invoked(ctor, "Wallet", "<init>", "method", node_id(&f, "fromNew")));
        let top = cart_span("top", "top");
        assert_eq!(
            s.definition(top, "top", "top", "method", &symbol("ledger/top().")),
            Some(node_id(&f, "top"))
        );
        assert!(s
            .definition(top, "top", "top", "method", &symbol("ledger/CartKt#top()."))
            .is_none());
        let unicode = cart_span("unicode", "pay");
        assert!(s.invoked(unicode, "pay", "pay", "method", node_id(&f, "unicode")));
        assert!(CRLF.contains("\r\n"));
        assert_eq!(CRLF.matches('\n').count(), CRLF.matches("\r\n").count());
        let crlf = graph("ledger/CrLf.kt", CRLF, "kotlin");
        let cs = inspect(&crlf, CRLF);
        assert!(cs.invoked(
            fixture_span(CRLF, "fun ordinary(", "pay", 0),
            "pay",
            "pay",
            "method",
            node_id(&crlf, "ordinary")
        ));
        let local="package ledger\n\nfun outer(): Int {\n    fun local(): Int = top(1)\n    return local()\n}\n";
        let g = graph("ledger/Local.kt", local, "kotlin");
        let s = inspect(&g, local);
        assert!(!s.invoked(
            source_span(local, 3, "top", 0),
            "top",
            "top",
            "method",
            node_id(&g, "local")
        ));
        assert!(s
            .definition(
                source_span(local, 3, "local", 0),
                "local",
                "local",
                "method",
                &symbol("ledger/local().")
            )
            .is_none());
    }

    fn fixture_docs(f: &[GraphFile], shifted: bool, encoding: i32, import: bool) -> Docs {
        let wallet = &f[0];
        let cart = &f[1];
        let peer = &f[2];
        let class_decl = fixture_span(WALLET, "class Wallet(", "Wallet", 0);
        let true_decl = wallet_pay(0);
        let recursive_site = wallet_pay(1);
        assert_ne!(true_decl, recursive_site);
        let claimed_decl = if shifted { recursive_site } else { true_decl };
        [
            doc(
                wallet,
                WALLET,
                0,
                vec![
                    fixture_occ(WALLET, class_decl, &symbol("ledger/Wallet#"), 1),
                    fixture_occ(WALLET, class_decl, &symbol("ledger/Wallet#`<init>`()."), 1),
                    fixture_occ(WALLET, claimed_decl, PAY, 1),
                    fixture_occ(WALLET, recursive_site, PAY, 0),
                    fixture_occ(WALLET, wallet_label(), &symbol("ledger/Wallet#pay(+1)."), 1),
                ],
            ),
            doc(
                cart,
                CART,
                encoding,
                vec![
                    fixture_occ(CART, cart_span("top", "top"), &symbol("ledger/top()."), 1),
                    fixture_occ(
                        CART,
                        cart_span("fromWallet", "pay"),
                        PAY,
                        if import { 2 } else { 0 },
                    ),
                    fixture_occ(CART, cart_span("fromPeer", "pay"), PEER_PAY, 0),
                    fixture_occ(CART, cart_span("held", "pay"), PAY, 0),
                    fixture_occ(CART, cart_span("unicode", "pay"), PAY, 0),
                ],
            ),
            doc(
                peer,
                PEER,
                0,
                vec![fixture_occ(PEER, peer_pay(), PEER_PAY, 1)],
            ),
        ]
        .into_iter()
        .map(|d| (d.path.clone(), d))
        .collect()
    }
    #[test]
    fn kotlin_overlay_role1_shift_import_precedence_and_unknown_unicode() {
        let files = vec![
            graph("ledger/Wallet.kt", WALLET, "kotlin"),
            graph("ledger/Cart.kt", CART, "kotlin"),
            graph("ledger/Peer.kt", PEER, "kotlin"),
        ];
        let unicode_span = cart_span("unicode", "pay");
        let text = CART.split('\n').nth(unicode_span.0).unwrap();
        assert!(text[..unicode_span.1].contains('😀'));
        let actual_range = fixture_occ(CART, unicode_span, PAY, 0).range;
        assert_ne!(usize::try_from(actual_range[1]).unwrap(), unicode_span.1);
        for encoding in [0, 2] {
            let docs = fixture_docs(&files, false, encoding, false);
            let occurrence = docs["ledger/Cart.kt"]
                .occurrences
                .iter()
                .find(|o| o.symbol == PAY && o.range[0] == actual_range[0])
                .unwrap();
            assert_eq!(occurrence.range, actual_range);
        }
        for (shifted, encoding, import) in [(false, 0, false), (true, 0, false), (false, 2, true)] {
            let mut f = files.clone();
            let docs = fixture_docs(&f, shifted, encoding, import);
            apply(&mut f, &docs, None, 0).unwrap();
            assert_eq!(
                f[0].nodes
                    .iter()
                    .any(|n| n.scip_symbol.as_deref() == Some(PAY)),
                !shifted
            );
            assert!(f[0]
                .nodes
                .iter()
                .any(|n| n.scip_symbol.as_deref() == Some("scip-java maven . . ledger/Wallet#")));
            assert!(f[2]
                .nodes
                .iter()
                .any(|n| n.scip_symbol.as_deref() == Some(PEER_PAY)));
            let from = node_id(&f[1], "fromWallet");
            assert!(f[1].references.iter().any(|r| r.from_node_id == from
                && r.scip_symbol.as_deref() == Some(PAY)
                && r.reference_kind == if import { "imports" } else { "calls" }));
            let held = node_id(&f[1], "held");
            assert!(f[1].references.iter().any(|r| r.from_node_id == held
                && r.scip_symbol.as_deref() == Some(PAY)
                && r.reference_kind == "references"));
            let unicode = node_id(&f[1], "unicode");
            assert_eq!(
                f[1].references.iter().any(|r| r.from_node_id == unicode
                    && r.scip_symbol.as_deref() == Some(PAY)
                    && r.reference_kind == "calls"),
                encoding == 2
            );
        }
        // Explicit UTF-16 counterfactual, independently located inside the
        // actual non-BMP source scalar. No unknown encoding guess is used.
        let mut f = files.clone();
        let mut d = fixture_docs(&f, false, 2, false);
        let line = CART.split('\n').nth(unicode_span.0).unwrap();
        let mut scalars = line.match_indices('😀');
        let (at, scalar) = scalars.next().unwrap();
        assert!(scalars.next().is_none());
        assert_eq!(scalar.encode_utf16().count(), 2);
        let split = i32::try_from(line[..at].encode_utf16().count()).unwrap() + 1;
        d.get_mut("ledger/Cart.kt").unwrap().occurrences.push(occ(
            i32::try_from(unicode_span.0).unwrap(),
            split,
            split + 1,
            PAY,
            0,
        ));
        assert!(apply(&mut f, &d, None, 0).is_err());
    }

    #[test]
    fn kotlin_duplicate_full_key_abstains_without_unrelated_authority_loss() {
        let java="package ledger; public class Wallet { public int pay(int x) { return x; } public int other() { return 1; } }\n";
        let mut f = vec![
            graph("ledger/Wallet.kt", WALLET, "kotlin"),
            graph("other/Wallet.kt", WALLET, "kotlin"),
            graph("ledger/Wallet.java", java, "java"),
            graph("ledger/Peer.kt", PEER, "kotlin"),
        ];
        let j = source_span(java, 0, "pay", 0);
        let j2 = source_span(java, 0, "other", 0);
        let other = symbol("ledger/Wallet#other().");
        let docs: Docs = [
            doc(
                &f[0],
                WALLET,
                0,
                vec![
                    fixture_occ(WALLET, wallet_pay(0), PAY, 1),
                    fixture_occ(WALLET, wallet_label(), &symbol("ledger/Wallet#pay(+1)."), 1),
                ],
            ),
            doc(
                &f[1],
                WALLET,
                0,
                vec![
                    fixture_occ(WALLET, wallet_pay(0), PAY, 1),
                    fixture_occ(WALLET, wallet_pay(0), PAY, 1),
                ],
            ),
            doc(
                &f[2],
                java,
                0,
                vec![
                    occ(0, j.1 as i32, j.2 as i32, PAY, 1),
                    occ(0, j2.1 as i32, j2.2 as i32, &other, 1),
                ],
            ),
            doc(
                &f[3],
                PEER,
                0,
                vec![fixture_occ(PEER, peer_pay(), PEER_PAY, 1)],
            ),
        ]
        .into_iter()
        .map(|d| (d.path.clone(), d))
        .collect();
        let stats = apply(&mut f, &docs, None, 0).unwrap();
        assert_eq!(stats.definitions, 3);
        assert!(f
            .iter()
            .flat_map(|x| &x.nodes)
            .all(|n| n.scip_symbol.as_deref() != Some(PAY)));
        assert!(f[3]
            .nodes
            .iter()
            .any(|n| n.scip_symbol.as_deref() == Some(PEER_PAY)));
        assert!(f[2]
            .nodes
            .iter()
            .any(|n| n.scip_symbol.as_deref() == Some(other.as_str())));
        assert!(f[0].nodes.iter().any(
            |n| n.scip_symbol.as_deref() == Some("scip-java maven . . ledger/Wallet#pay(+1).")
        ));
    }
    #[test]
    fn kotlin_mixed_unpublished_competing_java_claim_still_vetoes_key() {
        let java = "package ledger; public class Wallet { public int pay(int x) { return x; } public int other() { return 1; } }\n";
        let mut f = vec![
            graph("ledger/Wallet.kt", WALLET, "kotlin"),
            graph("ledger/Wallet.java", java, "java"),
            graph("ledger/Peer.kt", PEER, "kotlin"),
        ];
        let j = source_span(java, 0, "pay", 0);
        let oth = source_span(java, 0, "other", 0);
        let other = symbol("ledger/Wallet#other().");
        let competing = symbol("ledger/Wallet#pay(+99).");
        let docs: Docs = [
            doc(
                &f[0],
                WALLET,
                0,
                vec![
                    fixture_occ(WALLET, wallet_pay(0), PAY, 1),
                    fixture_occ(WALLET, wallet_label(), &symbol("ledger/Wallet#pay(+1)."), 1),
                ],
            ),
            doc(
                &f[1],
                java,
                0,
                vec![
                    occ(0, j.1 as i32, j.2 as i32, PAY, 1),
                    occ(0, j.1 as i32, j.2 as i32, &competing, 1),
                    occ(0, oth.1 as i32, oth.2 as i32, &other, 1),
                ],
            ),
            doc(
                &f[2],
                PEER,
                0,
                vec![fixture_occ(PEER, peer_pay(), PEER_PAY, 1)],
            ),
        ]
        .into_iter()
        .map(|d| (d.path.clone(), d))
        .collect();
        let stats = apply(&mut f, &docs, None, 0).unwrap();
        assert_eq!(stats.definitions, 3);
        assert!(f
            .iter()
            .flat_map(|x| &x.nodes)
            .all(|n| n.scip_symbol.as_deref() != Some(PAY)));
        assert!(f[1]
            .nodes
            .iter()
            .any(|n| n.scip_symbol.as_deref() == Some(other.as_str())));
        assert!(f[2]
            .nodes
            .iter()
            .any(|n| n.scip_symbol.as_deref() == Some(PEER_PAY)));
        assert!(f[0].nodes.iter().any(
            |n| n.scip_symbol.as_deref() == Some("scip-java maven . . ledger/Wallet#pay(+1).")
        ));
    }
}
