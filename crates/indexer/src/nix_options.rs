//! Repo-local, static Nix module option wiring. Derived from the MIT SpannerCG
//! nix-option-path synthesizer. Traverse returned attrsets, not unrelated let
//! bindings, descriptions, example values or nested submodule option namespaces.
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn attrpath(n: Node<'_>, src: &str) -> (Vec<String>, bool) {
    let mut segments = Vec::new();
    for a in children(n) {
        let static_atom = a.kind() == "identifier"
            || (a.kind() == "string_expression"
                && !children(a).any(|p| p.kind() == "interpolation"));
        if !static_atom {
            return (segments, false);
        }
        segments.push(src[a.byte_range()].into());
    }
    (segments, true)
}
#[derive(Clone, Default)]
enum Space {
    #[default]
    Root,
    Options(Vec<String>),
    Config(Vec<String>),
}
#[derive(Clone)]
struct Fact {
    path: String,
    id: String,
    line: u32,
}
type Path = Vec<String>;
#[derive(Default)]
pub(crate) struct Bridge {
    declarations: BTreeMap<Path, Vec<Fact>>,
    writes: Vec<(Path, Fact)>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, f: &GraphFile, src: &str) {
        if f.language != "nix" {
            return;
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for("nix")
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(src, None))
            .filter(|t| !t.root_node().has_error())
        else {
            return;
        };
        let mut symbols = BTreeMap::<(u32, u32, &str), Vec<&str>>::new();
        for n in &f.nodes {
            if matches!(n.kind.as_str(), "function" | "variable") {
                symbols
                    .entry((n.start_line, n.start_column, &n.name))
                    .or_default()
                    .push(&n.id);
            }
        }
        let mut stack = vec![(tree.root_node(), Space::Root)];
        while let Some((n, space)) = stack.pop() {
            match n.kind() {
                "function_expression" if matches!(space, Space::Root) => {
                    if let Some(body) = n.child_by_field_name("body") {
                        stack.push((body, space))
                    }
                }
                "source_code"
                | "parenthesized_expression"
                | "let_expression"
                | "with_expression" => {
                    if let Some(body) = n
                        .child_by_field_name("body")
                        .or_else(|| n.child_by_field_name("expression"))
                        .or_else(|| children(n).last())
                    {
                        stack.push((body, space))
                    }
                }
                "attrset_expression" | "rec_attrset_expression" | "binding_set" => {
                    stack.extend(children(n).map(|child| (child, space.clone())));
                }
                "apply_expression" if !matches!(space, Space::Options(_)) => {
                    // Only the result branch of known module combinators is a config
                    // attrset. Do not descend into arbitrary function arguments or conditions.
                    let Some(arg) = n.child_by_field_name("argument") else {
                        continue;
                    };
                    let mut head = n;
                    while let Some(next) = head.child_by_field_name("function") {
                        head = next
                    }
                    let fn_name = &src[head.byte_range()];
                    if matches!(
                        fn_name,
                        "lib.mkIf"
                            | "mkIf"
                            | "lib.mkDefault"
                            | "mkDefault"
                            | "lib.mkForce"
                            | "mkForce"
                    ) {
                        stack.push((arg, space))
                    } else if matches!(fn_name, "lib.mkMerge" | "mkMerge")
                        && arg.kind() == "list_expression"
                    {
                        stack.extend(children(arg).map(|child| (child, space.clone())));
                    }
                }
                "binding" => {
                    let (Some(key), Some(value)) = (
                        n.child_by_field_name("attrpath"),
                        n.child_by_field_name("expression"),
                    ) else {
                        continue;
                    };
                    let (mut parts, complete) = attrpath(key, src);
                    let Some(first) = parts.first().cloned() else {
                        continue;
                    };
                    let kind = match space {
                        Space::Root if first == "options" => {
                            parts.remove(0);
                            Space::Options(parts)
                        }
                        Space::Root if first == "config" => {
                            parts.remove(0);
                            Space::Config(parts)
                        }
                        Space::Root => Space::Config(parts),
                        Space::Options(_) if first == "options" => continue,
                        Space::Options(mut prefix) => {
                            prefix.extend(parts);
                            Space::Options(prefix)
                        }
                        Space::Config(mut prefix) => {
                            prefix.extend(parts);
                            Space::Config(prefix)
                        }
                    };
                    let pos = n.start_position();
                    let line = pos.row as u32 + 1;
                    let start = n.start_byte() - pos.column;
                    let col = src[start..n.start_byte()].encode_utf16().count() as u32;
                    if let Some([id]) = symbols
                        .get(&(line, col, &src[key.byte_range()]))
                        .map(Vec::as_slice)
                    {
                        let fact = Fact {
                            path: f.path.clone(),
                            id: (*id).into(),
                            line,
                        };
                        match &kind {
                            Space::Options(path) if complete && path.len() >= 2 => self
                                .declarations
                                .entry(path.clone())
                                .or_default()
                                .push(fact),
                            Space::Config(path) if path.len() >= 2 => {
                                self.writes.push((path.clone(), fact))
                            }
                            _ => (),
                        }
                    }
                    // A nonstatic suffix can still match a static ancestor, but its
                    // children cannot be given invented globally-addressable paths.
                    if complete {
                        stack.push((value, kind))
                    }
                }
                _ => (),
            }
        }
    }
    pub(crate) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for (path, write) in self.writes {
            if covered.contains(write.path.as_str()) {
                continue;
            }
            // Match upstream's six-segment maximum. An ambiguous longest
            // declaration never falls back to an apparently unambiguous parent.
            for n in (2..=path.len().min(6)).rev() {
                let Some(candidates) = self.declarations.get(&path[..n]) else {
                    continue;
                };
                if let [def] = candidates.as_slice() {
                    if write.id != def.id && !covered.contains(def.path.as_str()) {
                        out.entry(write.path.clone()).or_default().push(Edge{source:write.id,target:def.id.clone(),kind:"references".into(),line:Some(write.line),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"nix-option-path","optionPath":path[..n].join("."),"registeredAt":format!("{}:{}",def.path,def.line)}),..Default::default()});
                    }
                }
                break;
            }
        }
        out
    }
}
