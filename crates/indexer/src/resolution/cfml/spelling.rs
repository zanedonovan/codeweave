//! Translate only bounded literal component names into admitted checkout keys.
//! No component is looked up by searching for the last segment of its name.
use std::path::Path;
pub(super) fn ident(s: &str) -> bool {
    let mut it = s.bytes();
    it.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && it.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
pub(super) fn file_key(from: &str, s: &str) -> Option<String> {
    if s.len() > 512 || from.contains('\\') {
        return None;
    }
    let mut dir = Path::new(from).parent()?;
    let path = if s.starts_with("./") || s.starts_with("../") {
        let mut tail = s;
        loop {
            if let Some(after) = tail.strip_prefix("../") {
                dir = dir.parent()?;
                tail = after
            } else if let Some(after) = tail.strip_prefix("./") {
                tail = after
            } else {
                break;
            }
        }
        if !tail.split('/').all(ident) {
            return None;
        }
        dir.join(format!("{tail}.cfc"))
    } else if s.contains('.') && s.split('.').all(ident) {
        format!("{}.cfc", s.replace('.', "/")).into()
    } else if ident(s) {
        dir.join(format!("{s}.cfc"))
    } else {
        return None;
    };
    Some(path.to_str()?.replace('\\', "/").to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relative_bare_and_qualified_do_not_share_a_search_path() {
        for (source, name, want) in [
            ("a/b/Run.cfc", "Model", "a/b/model.cfc"),
            ("a/b/Run.cfc", "../../UP/Model", "up/model.cfc"),
            ("a/b/Run.cfc", "./../UP/Model", "a/up/model.cfc"),
            ("a/b/Run.cfc", "Pkg.Model", "pkg/model.cfc"),
        ] {
            assert_eq!(file_key(source, name).as_deref(), Some(want), "{name}")
        }
    }
    #[test]
    fn no_dynamic_absolute_empty_or_postfixed_traversal() {
        for s in [
            "../Other",
            "./models/../admin",
            "a..B",
            "a/Model",
            "/a.b",
            "#a#",
            "file.cfc/extra",
            "1type",
            "./",
            "./odd%2fplace",
            "a\\B",
            "",
        ] {
            assert_eq!(file_key("Root.cfc", s), None, "{s}")
        }
        assert_eq!(file_key("Root.cfc", &"a".repeat(513)), None);
    }
}
