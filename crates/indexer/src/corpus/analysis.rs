//! Corpus roles are path hints. Neither a role nor a preview changes file admission.
use super::{matcher, scan, Census};
use anyhow::{ensure, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::Path;

pub fn is_runtime_directory(name: &OsStr) -> bool {
    matches!(
        name.to_str(),
        Some(".spannercg" | ".spannercg-win" | ".spannercg-wsl")
    )
}

#[derive(Debug, PartialEq, Eq)]
pub enum Role {
    Fixture(String),
    Generated,
    Test,
    Code,
}

pub fn classify(path: &str) -> Role {
    let mut parts = path.rsplit('/');
    let file = parts.next().unwrap_or("");
    if let Some(dir) = parts.clone().find(|p| {
        matches!(
            *p,
            "__fixtures__" | "__snapshots__" | "__mocks__" | "fixtures"
        ) || p.eq_ignore_ascii_case("testdata")
            || p.eq_ignore_ascii_case("testfixtures")
    }) {
        return Role::Fixture(format!("**/{dir}/"));
    }
    if cg_core::looks_generated(path) {
        return Role::Generated;
    }
    if file.contains(".test.")
        || file.contains(".spec.")
        || file.ends_with("_test.go")
        || file.starts_with("test_")
        || file.ends_with("_test.py")
        || file.ends_with("Test.java")
        || parts.any(|p| matches!(p, "tests" | "__tests__"))
    {
        return Role::Test;
    }
    Role::Code
}

/// Shared by the scanner and SDK. Pass only canonical validated ProjectPolicy extension keys.
pub fn source_language<'a>(
    path: &str,
    sample: &str,
    overrides: &'a BTreeMap<String, String>,
) -> Option<&'a str> {
    let ext = Path::new(path)
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    overrides
        .get(&format!(".{ext}"))
        .map(String::as_str)
        .or_else(|| cg_extract::detect_language(path, sample))
}

#[derive(Default, Debug, Serialize)]
pub struct RoleCounts {
    pub code: usize,
    pub fixture: usize,
    pub generated: usize,
    pub test: usize,
}
impl RoleCounts {
    pub(super) fn observe(&mut self, role: &Role) {
        match role {
            Role::Code => self.code += 1,
            Role::Fixture(_) => self.fixture += 1,
            Role::Generated => self.generated += 1,
            Role::Test => self.test += 1,
        }
    }
}

/// Slash-separated canonical repository paths, not host paths.
pub fn major_dir(path: &str) -> &str {
    let Some((parent, _)) = path.rsplit_once('/') else {
        return "(root)";
    };
    parent
        .match_indices('/')
        .nth(1)
        .map_or(parent, |(i, _)| &parent[..i])
}

#[derive(Debug, Serialize)]
pub struct DirectoryCount {
    pub dir: String,
    pub files: usize,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub admitted_files: usize,
    pub projected_files: usize,
    pub top_dirs: Vec<DirectoryCount>,
    pub total_directories: usize,
}

/// Compute only on previously admitted logical paths. No filesystem calls or context widening.
/// Ancestor directories are matched separately: a pruned parent cannot be re-included by a file rule.
pub fn preview<'a>(paths: impl IntoIterator<Item = &'a str>, rules: &[String]) -> Result<Preview> {
    let policy = preview_rules(rules)?;
    project(paths, &policy)
}

fn preview_rules(rules: &[String]) -> Result<ignore::gitignore::Gitignore> {
    ensure!(
        rules.len() <= 128
            && rules
                .iter()
                .all(|r| r.len() <= 1024 && !r.contains(['\n', '\r', '\0'])),
        "census preview rule limit exceeded"
    );
    matcher(Path::new("."), rules)
}

fn project<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    policy: &ignore::gitignore::Gitignore,
) -> Result<Preview> {
    let (mut admitted, mut projected, mut bytes) = (0usize, 0usize, 0usize);
    let mut dirs = BTreeMap::<&str, usize>::new();
    for path in paths {
        admitted += 1;
        ensure!(
            admitted <= 100_000
                && path.len() <= 4096
                && path.split('/').count() <= 256
                && !path.is_empty()
                && !path.contains(['\\', '\0'])
                && path.as_bytes().get(1) != Some(&b':')
                && !path.split('/').any(|p| matches!(p, "" | "." | "..")),
            "census preview path limit or invalid path"
        );
        bytes += path.len();
        ensure!(
            bytes <= 16 * 1024 * 1024,
            "census preview path byte limit exceeded"
        );
        if !policy.is_empty()
            && (path
                .match_indices('/')
                .any(|(i, _)| policy.matched(&path[..i], true).is_ignore())
                || policy.matched(path, false).is_ignore())
        {
            continue;
        }
        projected += 1;
        *dirs.entry(major_dir(path)).or_default() += 1;
        ensure!(
            dirs.len() <= 4096,
            "census preview directory limit exceeded"
        );
    }
    let total_directories = dirs.len();
    let mut top: Vec<_> = dirs.into_iter().collect();
    top.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    Ok(Preview {
        admitted_files: admitted,
        projected_files: projected,
        total_directories,
        top_dirs: top
            .into_iter()
            .take(10)
            .map(|(dir, files)| DirectoryCount {
                dir: dir.to_owned(),
                files,
            })
            .collect(),
    })
}

pub fn census_preview(
    root: &Path,
    active_excludes: &[String],
    prospective: &[String],
) -> Result<(Census, Preview)> {
    let policy = preview_rules(prospective)?;
    let corpus = scan(root, active_excludes)?;
    let projection = project(corpus.files.iter().map(|f| f.path.as_str()), &policy)?;
    Ok((corpus.report, projection))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hints_do_not_claim_generated_provenance_or_prune_ordinary_siblings() {
        assert_eq!(
            classify("sdk/testFixtures/mock_ledger.go"),
            Role::Fixture("**/testFixtures/".into())
        );
        assert_eq!(classify("nested/mock_Foo.go"), Role::Generated);
        assert_eq!(classify("mock_dir/Foo.go"), Role::Code);
        assert_eq!(classify("foo.generated.notes.py"), Role::Code);
        assert_eq!(classify("app/ordinaryTest.java"), Role::Test);
        for n in [".spannercg", ".spannercg-win", ".spannercg-wsl"] {
            assert!(is_runtime_directory(n.as_ref()));
        }
        for n in [
            "notes",
            ".spannercg-notes",
            ".spannercg-win-old",
            ".SPANNERCG-WIN",
        ] {
            assert!(!is_runtime_directory(n.as_ref()));
        }
    }
    #[test]
    fn explicit_preview_uses_parent_ignores_and_bounded_directory_counts() {
        let files = [
            "top.ts",
            "src/code.ts",
            "src/test/drop.ts",
            "sdk/app/A.ts",
            "sdk/app/B.ts",
        ];
        let p = preview(files, &["src/".into(), "!src/code.ts".into()]).unwrap();
        assert_eq!(
            (p.admitted_files, p.projected_files, p.total_directories),
            (5, 3, 2)
        );
        assert_eq!((&*p.top_dirs[0].dir, p.top_dirs[0].files), ("sdk/app", 2));
        let p = preview(files, &["src/".into(), "!src/".into(), "src/test/".into()]).unwrap();
        assert_eq!(p.projected_files, 4);
        let many = (0..4097).map(|i| format!("d{i}/f.js")).collect::<Vec<_>>();
        assert!(preview(many.iter().map(String::as_str), &[]).is_err());
        for invalid in ["p/q/r/../f.ts", "bad\0name", r"a\b.c", "C:/r/x"] {
            assert!(preview([invalid], &[]).is_err());
        }
        assert!(preview(["ok"], &["*".repeat(1025)]).is_err());
        assert!(preview(std::iter::repeat_n("a.ts", 100_001), &[]).is_err());
        let big = "x".repeat(4000);
        assert!(preview(std::iter::repeat_n(big.as_str(), 4500), &[]).is_err());
    }
}
