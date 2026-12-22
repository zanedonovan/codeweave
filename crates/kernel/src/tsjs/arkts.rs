// MIT, adapted from the ArkTS visitor in SpannerCG. Uses the actual ArkTS grammar.
use super::{Extra, Node, Scope, Walker};
impl<'t> Walker<'t> {
    pub(super) fn ark_decorator_names(&self, n: Node) -> Vec<String> {
        if !matches!(
            n.kind(),
            "struct_declaration"
                | "public_field_definition"
                | "method_definition"
                | "function_declaration"
        ) {
            return Vec::new();
        }
        let name = |d: Node| -> Option<String> {
            (0..d.named_child_count())
                .filter_map(|i| d.named_child(i))
                .find_map(|c| {
                    let id = match c.kind() {
                        "identifier" => Some(c),
                        "call_expression" => c
                            .child_by_field_name("function")
                            .filter(|f| f.kind() == "identifier"),
                        _ => None,
                    };
                    id.map(|i| self.text(i).into())
                })
        };
        let mut out = Vec::new();
        let mut sib = n.prev_named_sibling();
        while let Some(d) = sib.filter(|d| d.kind() == "decorator") {
            if let Some(s) = name(d) {
                out.push(s)
            }
            sib = d.prev_named_sibling()
        }
        out.reverse();
        for d in (0..n.named_child_count())
            .filter_map(|i| n.named_child(i))
            .filter(|n| n.kind() == "decorator")
        {
            if let Some(s) = name(d) {
                out.push(s)
            }
        }
        out
    }
    pub(super) fn ark_struct(&mut self, n: Node<'t>) {
        let Some(body) = n.child_by_field_name("body") else {
            return;
        };
        let name = self.extract_name(n);
        let attrs = Extra {
            docstring: crate::docstring::preceding_docstring(n, self.src),
            visibility: self.visibility_of(n),
            is_exported: Some(self.is_exported(n)),
            ..Extra::default()
        };
        if let Some(row) = self.create_node("struct", &name, n, attrs) {
            self.extract_inheritance(n, row);
            self.stack.push(Scope {
                row,
                kind: "struct",
                name,
            });
            for i in 0..body.named_child_count() {
                if let Some(c) = body.named_child(i) {
                    self.visit_node(c)
                }
            }
            self.stack.pop();
        }
    }
    fn ark_attr(&mut self, name: Node<'t>, args: Option<Node<'t>>) {
        let text = self.text(name);
        self.push_call_ref(&format!(".{text}"), name);
        if !text
            .as_bytes()
            .get(2)
            .is_some_and(|c| c.is_ascii_uppercase())
            || !text.starts_with("on")
        {
            return;
        }
        if let Some(args) = args {
            for c in (0..args.named_child_count())
                .filter_map(|i| args.named_child(i))
                .filter(|c| c.kind() == "member_expression")
            {
                if c.child_by_field_name("object")
                    .is_some_and(|x| x.kind() == "this")
                {
                    if let Some(p) = c.child_by_field_name("property") {
                        self.push_call_ref(self.text(p), c)
                    }
                }
            }
        }
    }
    pub(super) fn ark_call(&mut self, n: Node<'t>) -> bool {
        match n.kind() {
            "arkui_component_expression" => {
                if let Some(f) = n
                    .child_by_field_name("function")
                    .filter(|f| f.kind() == "identifier")
                {
                    self.push_call_ref(self.text(f), n)
                }
                for i in 0..n.child_count() {
                    if let Some(attr) = n.child(i).filter(|c| c.kind() == "property_identifier") {
                        let args = (i + 1..n.child_count())
                            .filter_map(|j| n.child(j))
                            .take_while(|a| a.kind() != "property_identifier")
                            .find(|a| a.kind() == "arguments");
                        self.ark_attr(attr, args)
                    }
                }
                true
            }
            "call_expression" => {
                let Some(f) = n.child_by_field_name("function") else {
                    return false;
                };
                if matches!(
                    f.kind(),
                    "arkui_dsl_decorator_member_expression" | "member_expression"
                ) && (f.kind() == "arkui_dsl_decorator_member_expression"
                    || f.child_by_field_name("object").is_some_and(|o| {
                        matches!(o.kind(), "arkui_component_expression" | "call_expression")
                    }))
                {
                    if let Some(p) = f.child_by_field_name("property") {
                        self.ark_attr(p, n.child_by_field_name("arguments"));
                        return true;
                    }
                }
                if f.kind() == "identifier" {
                    let mut p = n.parent();
                    while let Some(v) =
                        p.filter(|v| matches!(v.kind(), "call_expression" | "member_expression"))
                    {
                        p = v.parent()
                    }
                    if p.is_some_and(|a| a.kind() == "leading_dot_expression") {
                        self.ark_attr(f, n.child_by_field_name("arguments"));
                        return true;
                    }
                }
                false
            }
            "leading_dot_expression" => {
                if let Some(id) = n
                    .named_child(0)
                    .filter(|a| n.named_child_count() == 1 && a.kind() == "identifier")
                {
                    let args = n
                        .parent()
                        .and_then(|p| p.next_named_sibling())
                        .and_then(|s| s.named_child(0))
                        .filter(|a| a.kind() == "parenthesized_expression");
                    self.ark_attr(id, args)
                }
                true
            }
            _ => false,
        }
    }
}
