//! Static include navigation for ordinary project-local translation units.
//! Compilation database entries are untrusted data. No command is ever executed.
mod commands;
mod held;
use cap_std::fs::Dir;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

const MAX_ROOTS: usize = 64;
pub(crate) const MAX_PROBES: usize = 16_384;
fn relative(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 1024
        && s.split('/').count() <= 32
        && s.split('/').all(|c| {
            !c.is_empty()
                && !c.starts_with('.')
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'+'))
        })
}
fn joined(dir: &str, tail: &str) -> String {
    if dir.is_empty() {
        tail.into()
    } else {
        format!("{dir}/{tail}")
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Include {
    pub spelling: String,
    pub quoted: bool,
    pub line: u32,
    pub column: u32,
}
pub(super) fn directive(n: Node<'_>, src: &str) -> Option<Include> {
    if n.kind() != "preproc_include" {
        return None;
    }
    let path = n.child_by_field_name("path")?;
    let raw = src.get(path.byte_range())?;
    let (quoted, name) = match path.kind() {
        "string_literal" => (true, raw.strip_prefix('"')?.strip_suffix('"')?),
        "system_lib_string" => (false, raw.strip_prefix('<')?.strip_suffix('>')?),
        _ => return None,
    };
    if !relative(name) {
        return None;
    }
    let pos = n.start_position();
    let line = src.get(n.start_byte().checked_sub(pos.column)?..n.start_byte())?;
    Some(Include {
        spelling: name.into(),
        quoted,
        line: pos.row as u32 + 1,
        column: line.encode_utf16().count() as u32,
    })
}
/// Return unconditional ordinary literal directives, not directories guessed from header names.
pub fn source_directives(language: &str, src: &str) -> Vec<Include> {
    if !matches!(language, "cpp" | "c") || src.len() > 4 * 1024 * 1024 {
        return vec![];
    }
    let mut p = tree_sitter::Parser::new();
    let Some(t) = cg_kernel::grammar_for(language)
        .and_then(|l| p.set_language(&l).ok())
        .and_then(|()| p.parse(src, None))
    else {
        return vec![];
    };
    if t.root_node().has_error() && cg_kernel::certified_include_eof(&mut p, &t, src).is_none() {
        return vec![];
    }
    let root = t.root_node();
    let mut c = root.walk();
    let result = root
        .named_children(&mut c)
        .filter_map(|n| directive(n, src))
        .collect();
    result
}
/// A query-oriented wildcard import label; it does not assert that a target file exists.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMapping {
    pub local_name: String,
    pub exported_name: &'static str,
    pub source: String,
    pub is_default: bool,
    pub is_namespace: bool,
}
pub fn source_mappings(language: &str, src: &str) -> Vec<ImportMapping> {
    source_directives(language, src)
        .into_iter()
        .filter_map(|inc| {
            Some(ImportMapping {
                local_name: Path::new(&inc.spelling).file_stem()?.to_str()?.into(),
                exported_name: "*",
                source: inc.spelling,
                is_default: false,
                is_namespace: true,
            })
        })
        .collect()
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Search {
    quote: Vec<Option<String>>,
    normal: Vec<Option<String>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    system: Vec<Option<String>>,
}
impl Search {
    /// Normalize an explicitly supplied repository-relative -I list. No host paths are inspected.
    pub fn from_normal(dirs: &[String]) -> Option<Self> {
        if dirs.len() > MAX_ROOTS {
            return None;
        }
        let roots: Option<Vec<_>> = dirs
            .iter()
            .map(|d| {
                if d == "." || d.is_empty() {
                    Some(Some(String::new()))
                } else {
                    relative(d).then(|| Some(d.clone()))
                }
            })
            .collect();
        Some(Self {
            quote: vec![],
            normal: roots?,
            system: vec![],
        })
    }
    fn select(&self, tu: &str, i: &Include, mut file: impl FnMut(&str) -> State) -> Option<String> {
        if !relative(tu) || !relative(&i.spelling) {
            return None;
        }
        let sibling = tu.rsplit_once('/').map_or("", |(d, _)| d);
        let start = i.quoted.then_some(Some(sibling));
        let mut seen = BTreeSet::new();
        for dir in start
            .into_iter()
            .chain(self.quote.iter().filter(|_| i.quoted).map(Option::as_deref))
            .chain(self.normal.iter().map(Option::as_deref))
            .chain(self.system.iter().map(Option::as_deref))
        {
            let p = joined(dir?, &i.spelling);
            if !seen.insert(p.clone()) {
                continue;
            }
            match file(&p) {
                State::Absent => (),
                State::Known => return Some(p),
                State::Blocked => return None,
            }
        }
        None
    }
    /// Resolve over an explicit complete logical header inventory. Only literal names participate.
    pub fn in_inventory(
        &self,
        tu: &str,
        name: &str,
        quoted: bool,
        files: &BTreeSet<String>,
    ) -> Option<String> {
        self.select(
            tu,
            &Include {
                spelling: name.into(),
                quoted,
                line: 0,
                column: 0,
            },
            |p| {
                if files.contains(p) {
                    State::Known
                } else {
                    State::Absent
                }
            },
        )
    }
}
#[derive(Clone, Copy, Debug)]
enum State {
    Known,
    Absent,
    Blocked,
}
#[derive(Debug, Default, Serialize)]
pub struct Configuration {
    opaque: bool,
    entries: BTreeMap<String, Option<Search>>,
}
impl Configuration {
    pub(super) fn load(root: &Dir, abs: &Path) -> Self {
        match held::config(root) {
            Ok(None) => Self::default(),
            Ok(Some(b)) => commands::parse(&b, abs, root).unwrap_or_else(Self::opaque),
            Err(()) => Self::opaque(),
        }
    }
    fn opaque() -> Self {
        Self {
            opaque: true,
            entries: BTreeMap::new(),
        }
    }
    /// Header search alone cannot certify language dialect, forced defines or overload behavior.
    pub(crate) fn has_explicit_tu(&self, tu: &str) -> bool {
        self.opaque || self.entries.contains_key(tu)
    }
    fn search(&self, tu: &str) -> Option<Search> {
        if self.opaque {
            None
        } else {
            self.entries
                .get(tu)
                .cloned()
                .unwrap_or_else(|| Some(Search::default()))
        }
    }
    /// Distinct declared project search paths for inspection only; do not combine TUs when resolving an include.
    pub fn declared_roots(&self) -> BTreeSet<&str> {
        self.entries
            .values()
            .flatten()
            .flat_map(|s| {
                s.quote
                    .iter()
                    .chain(&s.normal)
                    .chain(&s.system)
                    .filter_map(Option::as_deref)
            })
            .collect()
    }
    pub(super) fn resolve(
        &self,
        tu: &str,
        inc: &Include,
        indexed: &BTreeSet<&str>,
        dir: &Dir,
        cache: &mut Metadata,
    ) -> Option<String> {
        self.search(tu)?.select(tu, inc, |p| {
            if let Some(s) = cache.0.get(p) {
                return *s;
            }
            if cache.0.len() >= MAX_PROBES {
                return State::Blocked;
            }
            let mut s = held::candidate(dir, p);
            if matches!(s, State::Known) && !indexed.contains(p) {
                s = State::Blocked
            }
            cache.0.insert(p.into(), s);
            s
        })
    }
}
#[derive(Default)]
pub(super) struct Metadata(BTreeMap<String, State>);
/// Inspect only the bounded root-level compilation database on the caller's checkout.
pub fn configuration(root: &Path) -> anyhow::Result<Configuration> {
    let abs = root.canonicalize()?;
    let dir = Dir::open_ambient_dir(&abs, cap_std::ambient_authority())?;
    Ok(Configuration::load(&dir, &abs))
}
