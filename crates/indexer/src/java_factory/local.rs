//! Package-private methods are accessible between two top-level classes in one
//! compilation unit. Resolve the emitted invokevirtual declaration, not a run.
use super::*;
fn typed_class(n: Node) -> bool {
    n.kind() == "class_declaration"
        && !has(n, "abstract")
        && !has(n, "private")
        && children(n).all(|c| matches!(c.kind(), "identifier" | "class_body" | "modifiers"))
}
fn bare_modifiers(n: Node) -> bool {
    children(n)
        .filter(|c| c.kind() == "modifiers")
        .all(|c| children(c).next().is_none())
}
impl<'t> Unit<'t> {
    pub(super) fn local(&self, call: Node<'t>, r: &Reference) -> Option<Proposal> {
        if call.kind() != "method_invocation"
            || call.child_by_field_name("type_arguments").is_some()
            || children(call.child_by_field_name("arguments")?)
                .next()
                .is_some()
        {
            return None;
        }
        let local = call.child_by_field_name("object")?;
        let memb = field(call, "name", self.source)?;
        if local.kind() != "identifier"
            || r.reference_name != format!("{}.{memb}", text(local, self.source))
        {
            return None;
        }
        let stmt = call.parent()?;
        let body = stmt.parent()?;
        let fun = body.parent()?;
        if stmt.kind() != "expression_statement"
            || children(stmt).count() != 1
            || fun.kind() != "method_declaration"
            || body != fun.child_by_field_name("body")?
            || children(fun.child_by_field_name("parameters")?)
                .next()
                .is_some()
            || fun.child_by_field_name("type_parameters").is_some()
        {
            return None;
        }
        let statements: Vec<_> = children(body).collect();
        let [decl, last] = statements.as_slice() else {
            return None;
        };
        if *last != stmt
            || decl.kind() != "local_variable_declaration"
            || children(*decl).count() != 2
        {
            return None;
        }
        let ty = decl.child_by_field_name("type")?;
        let name = text(ty, self.source);
        if ty.kind() != "type_identifier" {
            return None;
        }
        let item = decl.child_by_field_name("declarator")?;
        let make = item.child_by_field_name("value")?;
        if item.kind() != "variable_declarator"
            || children(item).count() != 2
            || field(item, "name", self.source)? != text(local, self.source)
            || make.kind() != "object_creation_expression"
            || children(make).count() != 2
            || field(make, "type", self.source)? != name
            || children(make.child_by_field_name("arguments")?)
                .next()
                .is_some()
        {
            return None;
        }
        let mut required = BTreeSet::new();
        let caller = raw(fun, self.source, &self.anchors)?;
        let enclosing = fun.parent()?.parent()?;
        let origin = self.record_type(field(enclosing, "name", self.source)?, &mut required)?;
        let t = self.record_type(name, &mut required)?;
        if caller.id != r.from_node_id
            || origin != enclosing
            || !typed_class(origin)
            || !typed_class(t)
            || !bare_modifiers(t)
            || !bare_modifiers(origin)
            || children(t.child_by_field_name("body")?)
                .any(|n| !matches!(n.kind(), "method_declaration"))
        {
            return None;
        }
        // No superclass/interfaces, annotations, declared constructor or initializer.
        // A constructor from elsewhere is not evidence to guess a namesake.
        let method = self.member(t, memb, &mut required)?;
        if method.parent()?.parent()? != t
            || !bare_modifiers(method)
            || children(method).any(|n| n.kind() == "throws")
        {
            return None;
        }
        let target = raw(method, self.source, &self.anchors)?;
        Some(Proposal {
            edge: Edge {
                source: caller.id.clone(),
                target: target.id.clone(),
                kind: "calls".into(),
                line: Some(r.line),
                column: Some(r.column),
                provenance: "heuristic".into(),
                metadata: serde_json::json!({"basis":"java-constructed-local-member","dispatch":"possible-virtual","runtimeVerified":false}),
            },
            required,
            pending: None,
        })
    }
}
