//! Direct source-module behavior probe for isolated, selected mutations.
//! Links *only* the original prebuilt grammar through cg_kernel, not its certifiers.
#![allow(dead_code)]
extern crate self as tree_sitter;
pub use cg_kernel::{
    grammar_for,
    ts::{Node, Parser, Tree},
};
mod limits;
mod member_operator;
mod terminal_member;
mod textutil;

fn cpp(expr: &str) -> bool {
    let source = format!("V f(V a,V b){{return {expr};}}");
    let mut p = Parser::new();
    p.set_language(&grammar_for("cpp").unwrap()).unwrap();
    let raw = p.parse(&source, None).unwrap();
    limits::validate_tree(&raw).unwrap();
    member_operator::certify(&mut p, &raw, &source).is_some()
}
fn main() {
    assert!(cpp("a.operator ==(b)"), "EQ spelling");
    assert!(!cpp("a.operator                 ==(b)"), "gap cap");
    assert!(cpp("w.obj()->operator+(b)"), "inner zero-arg receiver");
    assert!(!cpp("w.obj(b)->operator+(b)"), "nonempty inner call");
    let k = |x: &str| {
        terminal_member::certified_kotlin_member_tree(&format!("class Full {{ {x} }}\n")).is_some()
    };
    assert!(k("val x = 1"), "valid val wrapper");
    assert!(!k("var x = 1"), "mutable property refusal");
    assert!(!k("val x = f()"), "literal guard");
    assert!(!k("val x = 1L"), "suffix refusal");
    assert!(!k("val x = 1; val y = 2"), "single member only");
}
