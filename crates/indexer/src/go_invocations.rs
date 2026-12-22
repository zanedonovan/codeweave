//! On its own, Go syntax cannot distinguish `Mapper[T](x)` as a call or
//! conversion. Combine the exact CST callee-name span with the compiler
//! symbol's Method descriptor. Never count type arguments, indices, function
//! values or variables of function type as calls to their declarations.
use std::collections::BTreeSet;
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub struct Callees(BTreeSet<(usize, usize, usize)>);
impl Callees {
    pub fn from_source(src: &str) -> Self {
        let mut parser = Parser::new();
        let Some(tree) = cg_kernel::grammar_for("go")
            .and_then(|grammar| parser.set_language(&grammar).ok())
            .and_then(|_| parser.parse(src, None))
        else {
            return Self::default();
        };
        let mut result = Self::default();
        let mut cursor = tree.walk();
        loop {
            let call = cursor.node();
            let expr = match call.kind() {
                "call_expression" => call.child_by_field_name("function"),
                "type_conversion_expression" => call.child_by_field_name("type"),
                _ => None,
            };
            if let Some(id) = expr.and_then(callee_name) {
                let (s, e) = (id.start_position(), id.end_position());
                if s.row == e.row {
                    result.0.insert((s.row, s.column, e.column));
                }
            }
            if cursor.goto_first_child() {
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return result;
                }
            }
        }
    }
    /// In SCIP the terminal `name(disambiguator).` descriptor is a method or
    /// free function; `name#` is a type and plain `name.` is a value.
    pub fn contains(&self, symbol: &str, row: usize, start: usize, end: usize) -> bool {
        symbol.ends_with(").") && self.0.contains(&(row, start, end))
    }
}
fn callee_name(mut expr: Node<'_>) -> Option<Node<'_>> {
    for _ in 0..96 {
        expr = match expr.kind() {
            "identifier" | "field_identifier" | "type_identifier" => return Some(expr),
            "selector_expression" => expr.child_by_field_name("field")?,
            "qualified_type" => expr.child_by_field_name("name")?,
            "generic_type" | "type_instantiation_expression" => expr.child_by_field_name("type")?,
            "index_expression" => expr.child_by_field_name("operand")?,
            "parenthesized_expression" | "parenthesized_type" => {
                let mut c = expr.walk();
                let mut semantic = expr.named_children(&mut c).filter(|n| !n.is_extra());
                let child = semantic.next()?;
                if semantic.next().is_some() {
                    return None;
                }
                child
            }
            // In factory()(x), only the *inner* invocation names the factory.
            // No target declaration is known for the returned callable.
            _ => return None,
        };
    }
    None
}
