// Minimal mutation host. It compiles the ACTUAL production guard against the
// pinned native grammar; only the selected source expression changes per run.
pub use cg_kernel::grammar_for;
mod limits;
mod terminal_member;

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Parser;
    fn sites(s: &str) -> Option<Vec<(usize, usize)>> {
        let mut p = Parser::new();
        p.set_language(&grammar_for("kotlin")?).ok()?;
        let tree = p.parse(s, None)?;
        limits::validate_tree(&tree).ok()?;
        terminal_member::certify(&mut p, &tree, s).map(|v| v.sites)
    }

    #[test]
    fn thirty_third_class_is_not_certified() {
        let source = (0..32)
            .map(|i| format!("class C{i} {{ fun f() = {i} }}\n"))
            .collect::<String>();
        assert_eq!(sites(&source).unwrap().len(), 32);
        assert!(sites(&format!("{source}class Last {{ fun f() = 0 }}")).is_none());
    }
    #[test]
    fn supplementary_scalar_counts_as_two_utf16_units() {
        let source = "class Sample { fun word() = \"🎵\" }";
        let anchor = source.rfind(" }").unwrap();
        assert_eq!(
            sites(source).unwrap(),
            vec![(1, source[..anchor].encode_utf16().count())]
        );
    }
    #[test]
    fn unsupported_block_body_is_not_an_expression_body() {
        assert!(sites("class T { fun f() = work() }").is_some());
        assert!(sites("/*🙂*/ class A { fun bar() {} }\r\nclass Friend\r\n").is_some());
        assert!(sites("class T { fun f() { work() } }").is_none());
    }
}
