// A single-dash word is not a clap long option. Translate only an entire
// standalone invocation; never reinterpret an option belonging to a subcommand.
pub(super) fn normalize(mut argv: Vec<std::ffi::OsString>) -> Vec<std::ffi::OsString> {
    if let [_, flag] = argv.as_mut_slice() {
        if flag == "-v" || flag == "-version" {
            *flag = "version".into();
        }
    }
    argv
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn args(s: &[&str]) -> Vec<OsString> {
        s.iter().map(OsString::from).collect()
    }

    #[test]
    fn both_legacy_version_spellings_are_standalone_aliases() {
        for alias in ["-v", "-version"] {
            assert_eq!(
                normalize(args(&["codeweave", alias])),
                args(&["codeweave", "version"])
            );
        }
    }

    #[test]
    fn embedded_options_are_not_global_aliases() {
        for v in [
            vec!["codeweave", "index", "-v"],
            vec!["codeweave", "query", "--", "-version"],
            vec!["codeweave", "-v", "index"],
            vec!["codeweave", "serve", "--mcp", "-version"],
        ] {
            assert_eq!(normalize(args(&v)), args(&v));
        }
    }

    #[test]
    fn native_options_and_operands_are_untouched() {
        for v in [
            vec![],
            vec!["cw"],
            vec!["cw", "-V"],
            vec!["cw", "--version"],
            vec!["cw", "-verbose"],
            vec!["cw", "versioned"],
        ] {
            assert_eq!(normalize(args(&v)), args(&v));
        }
    }
}
