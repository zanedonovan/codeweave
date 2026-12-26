//! Declared exact final-class payloads; non-nullness and delivery are not proved.
use super::{children, field, is_type, legacy, name, only, Member, Node, Unit};
use cg_core::GraphFile;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Types {
    declarations: BTreeMap<String, usize>,
    finals: BTreeMap<String, String>,
    records: BTreeSet<String>,
    incomplete: bool,
}
#[derive(Clone, Copy)]
pub(super) enum Form {
    Parameter,
    FinalLocal,
}
impl Form {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Parameter => "declared-final-parameter",
            Self::FinalLocal => "direct-final-local",
        }
    }
}
#[derive(Clone)]
pub(super) struct Binding {
    event: String,
    qualified_prefixes: Vec<String>,
    pub(super) form: Form,
}
impl Binding {
    fn typed(ty: Node<'_>, u: &Unit<'_>, form: Form) -> Option<Self> {
        let spelling = &u.src[ty.byte_range()];
        let event = u.resolve(ty)?;
        let mut qualified_prefixes = Vec::new();
        if matches!(ty.kind(), "scoped_type_identifier" | "scoped_identifier") {
            // A package-qualified spelling cannot begin with an imported type.
            let first = spelling.split('.').next()?;
            if u.imports.contains_key(first) {
                return None;
            }
            qualified_prefixes.push(format!("{}.{}", u.package, first));
            // Nor may an admitted type occupy a prefix of that package path.
            for (i, _) in spelling.match_indices('.') {
                qualified_prefixes.push(spelling[..i].into());
            }
        } else if !matches!(ty.kind(), "type_identifier" | "identifier")
            || !u.imports.contains_key(spelling)
        {
            return None;
        } else if !event.starts_with(&format!("{}.", u.package)) {
            qualified_prefixes.push(format!("{}.{}", u.package, spelling));
        }
        Some(Self {
            event,
            qualified_prefixes,
            form,
        })
    }
    pub(super) fn with_receiver(&self, receiver: &Self) -> Self {
        let mut result = self.clone();
        result
            .qualified_prefixes
            .extend(receiver.qualified_prefixes.iter().cloned());
        result
    }
    pub(super) fn event(&self) -> &str {
        &self.event
    }
}

pub(super) fn parameter(p: Node<'_>, u: &Unit<'_>) -> Option<Binding> {
    if p.kind() != "formal_parameter" || field(p, "dimensions").is_some() {
        return None;
    }
    Binding::typed(field(p, "type")?, u, Form::Parameter)
}

/// The new typed profile is deliberately narrower than the inline bridge.
/// A marker annotation and one exact scalar parameter establish its dispatch
/// contract; class-literal and inherited annotation forms remain inline-only.
pub(super) fn annotated_listener(
    class: Node<'_>,
    method: Node<'_>,
    u: &Unit<'_>,
    event: &str,
) -> Option<Binding> {
    if field(class, "interfaces").is_some() {
        return None;
    }
    let mut binding = parameter(only(field(method, "parameters")?)?, u)?;
    if binding.event != event {
        return None;
    }
    let mods = children(method).find(|n| n.kind() == "modifiers")?;
    let mut annotations = children(mods)
        .filter(|n| matches!(n.kind(), "annotation" | "marker_annotation"))
        .filter_map(|a| {
            let ty = field(a, "name")?;
            let fqn = u.resolve(ty)?;
            matches!(fqn.as_str(), super::ANNOTATION | super::TRANSACTIONAL).then_some((a, ty))
        });
    let (a, ty) = annotations.next()?;
    if annotations.next().is_some() || a.kind() != "marker_annotation" {
        return None;
    }
    let annotation = Binding::typed(ty, u, Form::Parameter)?;
    binding
        .qualified_prefixes
        .extend(annotation.qualified_prefixes);
    Some(binding)
}

/// The only permitted inherited contract is the existing canonical Spring
/// ApplicationListener<E> alone. Extra interfaces can introduce member types.
pub(super) fn legacy_listener(
    class: Node<'_>,
    method: Node<'_>,
    u: &Unit<'_>,
    event: &str,
) -> Option<Binding> {
    let mut binding = parameter(only(field(method, "parameters")?)?, u)?;
    if binding.event != event {
        return None;
    }
    let g = only(only(field(class, "interfaces")?)?)?;
    if g.kind() != "generic_type" {
        return None;
    }
    let mut kids = children(g);
    let interface = Binding::typed(kids.next()?, u, Form::Parameter)?;
    if interface.event != super::INTERFACE {
        return None;
    }
    let arg = Binding::typed(only(kids.next()?)?, u, Form::Parameter)?;
    if kids.next().is_some() || arg.event != event {
        return None;
    }
    binding
        .qualified_prefixes
        .extend(interface.qualified_prefixes);
    binding.qualified_prefixes.extend(arg.qualified_prefixes);
    Some(binding)
}

pub(super) fn field_receiver(field_node: Node<'_>, var: Node<'_>, u: &Unit<'_>) -> Option<Binding> {
    if field(var, "dimensions").is_some() {
        return None;
    }
    let binding = Binding::typed(field(field_node, "type")?, u, Form::Parameter)?;
    (binding.event == super::PUBLISHER).then_some(binding)
}

/// One direct, final local statement, one variable and an ordinary `new T`.
/// The caller checks declaration order and that no other binding shadows it.
pub(super) fn local<'s>(n: Node<'_>, u: &Unit<'s>) -> Option<(&'s str, Binding)> {
    if n.kind() != "local_variable_declaration" {
        return None;
    }
    let modifiers = children(n).find(|n| n.kind() == "modifiers")?;
    if modifiers.child_count() != 1 || modifiers.child(0)?.kind() != "final" {
        return None;
    }
    let mut vars = children(n).filter(|n| n.kind() == "variable_declarator");
    let var = vars.next()?;
    if vars.next().is_some() || field(var, "dimensions").is_some() {
        return None;
    }
    let mut binding = Binding::typed(field(n, "type")?, u, Form::FinalLocal)?;
    let init = field(var, "value")?;
    if init.kind() != "object_creation_expression"
        || init.child(0)?.kind() != "new"
        || children(init).any(|n| n.kind() == "class_body")
    {
        return None;
    }
    let created = Binding::typed(field(init, "type")?, u, Form::FinalLocal)?;
    if binding.event != created.event {
        return None;
    }
    binding
        .qualified_prefixes
        .extend(created.qualified_prefixes);
    Some((name(var, u.src)?, binding))
}

impl Types {
    pub(super) fn invalidate(&mut self) {
        self.incomplete = true;
    }
    /// Record declaration indexing is independent of Spring event inference.
    /// A recovered record can have a published class row even when the file's
    /// Java tree has errors. Check its exact source declaration against the
    /// same qualified node inventory before the normal clean-tree gate.
    pub(super) fn observe_records(&mut self, root: Node<'_>, f: &GraphFile, src: &str) {
        let mut pending = children(root).collect::<Vec<_>>();
        while let Some(n) = pending.pop() {
            if n.kind() == "ERROR" {
                pending.extend(children(n));
                continue;
            }
            if n.kind() != "record_declaration" {
                continue;
            }
            let Some(short) = name(n, src) else { continue };
            for row in f.nodes.iter().filter(|row| {
                row.kind == "class"
                    && row.name == short
                    && row.start_line == n.start_position().row as u32 + 1
                    && row.end_line == n.end_position().row as u32 + 1
            }) {
                if let Some((package, ty)) = row.qualified_name.split_once("::") {
                    if ty == short && super::path_name(package) && crate::resolution::ident(ty) {
                        self.records.insert(format!("{package}.{ty}"));
                    }
                }
            }
        }
    }
    pub(super) fn record_event(&self, event: &str) -> bool {
        self.records.contains(event)
    }
    pub(super) fn observe(&mut self, root: Node<'_>, f: &GraphFile, src: &str) {
        // Observe top-level names even if imports are unsupported. A competing
        // admitted record or annotation may lack a kernel declaration row.
        let package = children(root)
            .find(|n| n.kind() == "package_declaration")
            .and_then(|n| {
                children(n).find(|p| matches!(p.kind(), "identifier" | "scoped_identifier"))
            })
            .map(|p| &src[p.byte_range()]);
        let Some(package) = package.filter(|p| super::path_name(p)) else {
            // Default package cannot supply a qualified named-package class.
            if children(root).any(|n| n.kind() == "package_declaration") {
                self.invalidate();
            }
            return;
        };
        for c in children(root).filter(|n| is_type(*n)) {
            let Some(short) = name(c, src) else {
                self.invalidate();
                continue;
            };
            let key = format!("{package}.{short}");
            *self.declarations.entry(key.clone()).or_default() += 1;
            if c.kind() != "class_declaration"
                || !legacy::has(c, "final")
                || !legacy::has(c, "public")
                || legacy::has(c, "abstract")
                || field(c, "type_parameters").is_some()
                || field(c, "body").is_none_or(|b| children(b).any(is_type))
                || f.path.rsplit('/').next() != Some(format!("{short}.java").as_str())
                || legacy::root(&f.path, &key).is_none()
            {
                continue;
            }
            let qname = format!("{package}::{short}");
            let mut rows = f.nodes.iter().filter(|n| {
                n.kind == "class"
                    && n.qualified_name == qname
                    && n.start_line == c.start_position().row as u32 + 1
                    && n.end_line == c.end_position().row as u32 + 1
                    && n.scip_symbol.is_none()
            });
            if rows.next().is_some() && rows.next().is_none() {
                self.finals.insert(key, f.path.clone());
            }
        }
    }
    pub(super) fn proves(
        &self,
        binding: &Binding,
        source: &Member,
        target: &Member,
        target_binding: &Binding,
        covered: &BTreeSet<&str>,
        omissions: &crate::corpus::JavaOmissions,
        scopes: (&BTreeMap<String, String>, &BTreeSet<String>),
    ) -> bool {
        if self.incomplete
            || target_binding.event != binding.event
            || self.declarations.get(&binding.event) != Some(&1)
            || binding
                .qualified_prefixes
                .iter()
                .chain(target_binding.qualified_prefixes.iter())
                .any(|name| self.declarations.contains_key(name))
            || [
                super::PUBLISHER,
                super::ANNOTATION,
                super::TRANSACTIONAL,
                super::INTERFACE,
            ]
            .iter()
            .any(|name| self.declarations.contains_key(*name))
        {
            return false;
        }
        let Some(path) = self.finals.get(&binding.event) else {
            return false;
        };
        let Some(root) = legacy::root(&source.path, &source.owner) else {
            return false;
        };
        let same_scope = if let Some(scope) = scopes.0.get(&source.path) {
            scopes.0.get(path) == Some(scope) && scopes.0.get(&target.path) == Some(scope)
        } else {
            scopes.1.contains(&source.path)
                && scopes.1.contains(path)
                && scopes.1.contains(&target.path)
        };
        same_scope
            && legacy::root(path, &binding.event) == Some(root)
            && legacy::root(&target.path, &target.owner) == Some(root)
            && !omissions.affects(root)
            && !covered.contains(path.as_str())
    }
}
