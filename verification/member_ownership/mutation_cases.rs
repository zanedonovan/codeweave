mod lombok;
#[test]
fn provider_identity_is_not_the_annotation_suffix() {
    let source = "import audit.Getter; import lombok.Setter; class X { @Getter int x; @Setter int y; }";
    assert!(!has(source, "Getter"));
    assert!(has(source, "Setter"));
    assert!(!has(source, "audit.Getter"));
}
#[test]
fn a_local_annotation_declaration_blocks_a_simple_name() {
    let source = "import lombok.Getter; @interface Getter {} class X { @Getter int x; }";
    assert!(!has(source, "Getter"));
}
#[test]
fn the_qualifier_cannot_be_a_locally_declared_type() {
    let source = "class lombok { @interface Getter {} } class X { @lombok.Getter int x; }";
    assert!(!has(source, "lombok.Getter"));
    assert!(has("class X { @lombok.Getter int x; }", "lombok.Getter"));
}
fn has(src: &str, spelling: &str) -> bool {
    let mut p = tree_sitter::Parser::new();
    p.set_language(&tree_sitter_java::LANGUAGE.into()).unwrap();
    let t = p.parse(src, None).unwrap(); let root = t.root_node();
    assert!(!root.has_error());
    lombok::Bindings::from_source(root, src).provider(spelling, root).is_some()
}
