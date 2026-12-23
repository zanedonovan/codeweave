//! A source-only veto for bare JS/TS calls which have a competing same-file
//! callable. Does not manufacture a new target or evaluate callback values.
use super::{pattern, positioned_offsets, reference_positions};
use cg_core::GraphFile;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Exact permitted graph ID, or abstention. Absent entries do not authorize a target.
pub(crate) type Guard = BTreeMap<usize, Option<String>>;
use tree_sitter::{Node, Parser};

fn function_scope(k: &str) -> bool {
    matches!(
        k,
        "program"
            | "class_static_block"
            | "function_declaration"
            | "function_expression"
            | "generator_function_declaration"
            | "generator_function"
            | "arrow_function"
            | "method_definition"
    )
}

fn lexical_scope(k: &str) -> bool {
    super::scope(k) || matches!(k, "switch_body" | "class_static_block")
}

fn nearest(n: Node<'_>, var: bool) -> Option<Node<'_>> {
    let mut at = n.parent();
    while let Some(p) = at {
        if if var {
            function_scope(p.kind())
        } else {
            lexical_scope(p.kind())
        } {
            return Some(p);
        }
        at = p.parent();
    }
    None
}

struct Bindings<'s> {
    source: &'s str,
    wanted: HashSet<&'s str>,
    /// Exact graph declaration anchors, not a trailing-name match.
    anchors: HashMap<(&'s str, usize), Option<&'s str>>,
    scopes: HashMap<usize, HashMap<&'s str, Option<&'s str>>>,
}

impl<'s> Bindings<'s> {
    fn record(&mut self, owner: Node<'_>, binding: Node<'_>, callable: Option<Node<'_>>) {
        let mut names = BTreeSet::new();
        pattern(binding, self.source, &mut names);
        for name in names {
            if !self.wanted.contains(name) {
                continue;
            }
            // Only an ordinary identifier bound directly to an indexed
            // declaration can certify this binding; a destructured value
            // or assigned expression never supplies callable ownership.
            let certified = if binding.kind() == "identifier" {
                callable.and_then(|n| self.anchors.get(&(name, n.start_byte())).copied().flatten())
            } else {
                None
            };
            self.scopes
                .entry(owner.id())
                .or_default()
                .entry(name)
                .and_modify(|previous| *previous = None)
                .or_insert(certified);
        }
    }

    fn block_value_name(&mut self, owner: Node<'_>, mut name: Node<'_>) {
        // Dotted namespace declarations introduce their first value name
        // in the enclosing scope; string modules introduce no local name.
        while matches!(name.kind(), "nested_identifier" | "member_expression") {
            let Some(object) = name.child_by_field_name("object") else {
                return;
            };
            name = object;
        }
        if !matches!(name.kind(), "identifier" | "type_identifier") {
            return;
        }
        let name = &self.source[name.byte_range()];
        if self.wanted.contains(name) {
            self.scopes
                .entry(owner.id())
                .or_default()
                .insert(name, None);
        }
    }

    fn observe(&mut self, n: Node<'_>) {
        match n.kind() {
            "formal_parameters" => {
                if let Some(owner) = nearest(n, true) {
                    self.record(owner, n, None);
                }
            }
            "arrow_function" | "catch_clause" => {
                if let Some(p) = n.child_by_field_name("parameter") {
                    self.record(n, p, None);
                }
            }
            "function_declaration" | "generator_function_declaration" => {
                if let (Some(owner), Some(name)) =
                    (nearest(n, false), n.child_by_field_name("name"))
                {
                    self.record(owner, name, Some(n));
                }
            }
            "function_expression" | "generator_function" => {
                if let Some(name) = n.child_by_field_name("name") {
                    // The internal expression name belongs only to its own
                    // body, not the surrounding declaration.
                    self.record(n, name, Some(n));
                }
            }
            "class_declaration"
            | "abstract_class_declaration"
            | "enum_declaration"
            | "internal_module"
            | "module" => {
                if let (Some(owner), Some(name)) =
                    (nearest(n, false), n.child_by_field_name("name"))
                {
                    self.block_value_name(owner, name);
                }
            }
            "class" => {
                // A named class expression hides the enclosing value only
                // inside its own body, not at a sibling call.
                if let Some(name) = n.child_by_field_name("name") {
                    self.block_value_name(n, name);
                }
            }
            "variable_declarator" => {
                let var = n
                    .parent()
                    .is_some_and(|p| p.kind() == "variable_declaration");
                if let (Some(owner), Some(name)) = (nearest(n, var), n.child_by_field_name("name"))
                {
                    let callable = n.child_by_field_name("value").filter(|v| {
                        matches!(
                            v.kind(),
                            "arrow_function" | "function_expression" | "generator_function"
                        )
                    });
                    self.record(owner, name, callable);
                }
            }
            "for_in_statement" => {
                if let Some(kind) = n.child_by_field_name("kind").map(|k| k.kind()) {
                    let owner = if kind == "var" {
                        nearest(n, true)
                    } else {
                        Some(n)
                    };
                    if let (Some(owner), Some(left)) = (owner, n.child_by_field_name("left")) {
                        self.record(owner, left, None);
                    }
                }
            }
            _ => {}
        }
    }

    fn observe_write(&mut self, n: Node<'_>) {
        let Some(left) = n
            .child_by_field_name("left")
            .or_else(|| n.child_by_field_name("argument"))
        else {
            return;
        };
        let mut names = BTreeSet::new();
        pattern(left, self.source, &mut names);
        for name in names {
            if !self.wanted.contains(name) {
                continue;
            }
            // Resolve the modified lexical binding only after all declarations
            // are known, including hoisted var and TDZ-separated let/const.
            // If no binding is represented, conservatively veto within the
            // writing function instead of asserting an unrelated global target.
            let mut at = n.parent();
            let mut owner = nearest(n, true).map(|p| p.id());
            while let Some(p) = at {
                if self
                    .scopes
                    .get(&p.id())
                    .is_some_and(|m| m.contains_key(name))
                {
                    owner = Some(p.id());
                    break;
                }
                at = p.parent();
            }
            if let Some(owner) = owner {
                self.scopes.entry(owner).or_default().insert(name, None);
            }
        }
    }
}

fn candidates(file: &GraphFile) -> Vec<usize> {
    if !matches!(
        file.language.as_str(),
        "typescript" | "tsx" | "javascript" | "jsx"
    ) {
        return Vec::new();
    }
    let names: HashSet<_> = file
        .nodes
        .iter()
        .filter(|n| n.kind == "function")
        .map(|n| n.name.as_str())
        .collect();
    file.references
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r.reference_kind == "calls"
                && super::super::resolution::ident(&r.reference_name)
                && names.contains(r.reference_name.as_str())
        })
        .map(|(i, _)| i)
        .collect()
}

pub(crate) fn vetoes(file: &GraphFile, source: &str) -> Guard {
    let selected = candidates(file);
    if selected.is_empty() {
        return Guard::new();
    }
    let mut parser = Parser::new();
    let Some(tree) = cg_kernel::grammar_for(&file.language)
        .and_then(|g| parser.set_language(&g).ok())
        .and_then(|_| parser.parse(source, None))
    else {
        return selected.into_iter().map(|i| (i, None)).collect();
    };
    from_tree(file, source, tree.root_node(), selected)
}

pub(crate) fn from_parsed(file: &GraphFile, source: &str, root: Node<'_>) -> Guard {
    from_tree(file, source, root, candidates(file))
}

// Reuse the same lexical census for explicit imported call sites.
pub(crate) fn from_tree(
    file: &GraphFile,
    source: &str,
    root: Node<'_>,
    selected: Vec<usize>,
) -> Guard {
    if selected.is_empty() {
        return Guard::new();
    }
    // A degraded syntax tree cannot certify lexical ownership. Preserve the
    // raw occurrences and parser diagnostics, not speculative graph targets.
    if root.has_error() {
        return selected.into_iter().map(|i| (i, None)).collect();
    }
    let mut anchors = HashMap::new();
    for (i, at) in positioned_offsets(
        source,
        file.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind == "function")
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &file.nodes[i];
        anchors
            .entry((n.name.as_str(), at))
            .and_modify(|old| *old = None)
            .or_insert(Some(n.id.as_str()));
    }
    let mut bindings = Bindings {
        source,
        wanted: selected
            .iter()
            .map(|&i| file.references[i].reference_name.as_str())
            .collect(),
        anchors,
        scopes: HashMap::new(),
    };
    let mut cursor = root.walk();
    let mut writes = Vec::new();
    'walk: loop {
        let n = cursor.node();
        bindings.observe(n);
        if matches!(
            n.kind(),
            "assignment_expression" | "augmented_assignment_expression" | "update_expression"
        ) || n.kind() == "for_in_statement" && n.child_by_field_name("kind").is_none()
        {
            writes.push(n);
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'walk;
            }
        }
    }
    for n in writes {
        bindings.observe_write(n);
    }
    let mut out = Guard::new();
    for (i, off) in reference_positions(source, selected.iter().map(|&i| (i, &file.references[i])))
    {
        let r = &file.references[i];
        let Some(site) = root.descendant_for_byte_range(off, off.saturating_add(1)) else {
            continue;
        };
        if site.kind() != "identifier"
            || site.start_byte() != off
            || source.get(site.byte_range()) != Some(r.reference_name.as_str())
            || !site.parent().is_some_and(|p| {
                p.kind() == "call_expression" && p.child_by_field_name("function") == Some(site)
            })
        {
            continue;
        }
        let mut at = site.parent();
        while let Some(n) = at {
            if let Some(certified) = bindings
                .scopes
                .get(&n.id())
                .and_then(|m| m.get(r.reference_name.as_str()))
            {
                out.insert(i, certified.map(str::to_owned));
                break;
            }
            at = n.parent();
        }
    }
    out
}
