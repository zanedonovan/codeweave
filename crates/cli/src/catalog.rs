//! Upstream tool names and argument casing; the descriptions reflect snapshot semantics.
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
pub const PREFIX: &str = "spannercg_";
pub const NAMES: &[&str] = &[
    "explore",
    "node",
    "callers",
    "callees",
    "impact",
    "search",
    "status",
    "files",
    "list_repos",
];
#[derive(Clone)]
pub struct Catalog {
    allowed: BTreeSet<&'static str>,
    explicit: bool,
    adaptive: bool,
    shared: bool,
}
impl Catalog {
    pub fn new(list: Option<&str>) -> Result<Self> {
        let explicit = list.is_some_and(|s| !s.trim().is_empty());
        let build = |allowed| Self {
            allowed,
            explicit,
            adaptive: false,
            shared: false,
        };
        let list = list
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("explore");
        if list == "all" {
            return Ok(build(NAMES.iter().copied().collect()));
        }
        let mut out = BTreeSet::new();
        for t in list.split(',') {
            let t = t.trim();
            let s = t.strip_prefix(PREFIX).unwrap_or(t);
            out.insert(
                NAMES
                    .iter()
                    .copied()
                    .find(|&n| n == s)
                    .with_context(|| format!("unknown tool {t}"))?,
            );
        }
        Ok(build(out))
    }
    pub fn authorize(&self, name: &str) -> Result<&'static str> {
        name.strip_prefix(PREFIX)
            .and_then(|n| self.allowed.get(n).copied())
            .context("unknown or disabled tool")
    }
    /// Compatibility affects discovery only. No configured allowlist is widened.
    pub fn enable_upstream_surface(&mut self, shared: bool) {
        self.adaptive = true;
        self.shared = shared;
        if shared && !self.explicit {
            self.allowed.insert("list_repos");
        }
    }
    pub fn needs_count(&self, repo: Option<&str>) -> bool {
        self.adaptive && (!self.shared || repo.is_some())
    }
    pub fn list(&self, files: Option<u64>) -> Vec<rmcp::model::Tool> {
        use rmcp::model::{Tool, ToolAnnotations};
        NAMES
            .iter()
            .filter(|n| self.allowed.contains(**n))
            .filter(|n| !self.adaptive || files.is_none_or(|f| f>=500) || matches!(**n,"explore"|"node"|"search"|"list_repos"))
            .map(|&name| {
                let (desc, properties, required) = schema(name);
                let desc=match (self.adaptive,name,files) {
                    (true,"explore",Some(f))=>format!("{desc} Budget: make at most {} call(s) for this project ({f} files indexed).",match f{0..500=>1,500..5000=>2,5000..15000=>3,15000..25000=>4,_=>5}),
                    _=>desc.to_owned()
                };
                let shape = Map::from_iter([
                    ("type".into(), json!("object")),
                    ("properties".into(), Value::Object(properties)),
                    ("required".into(), json!(required)),
                    ("additionalProperties".into(), Value::Bool(false)),
                ]);
                Tool::new(format!("{PREFIX}{name}"), desc, shape).with_annotations(
                    ToolAnnotations::new()
                        .read_only(true)
                        .destructive(false)
                        .idempotent(true)
                        .open_world(false),
                )
            })
            .collect()
    }
}
fn s() -> Value {
    json!({"type":"string","minLength":1,"maxLength":4096})
}
fn i(min: u64, max: u64) -> Value {
    json!({"type":"integer","minimum":min,"maximum":max})
}
fn b() -> Value {
    json!({"type":"boolean"})
}
fn schema(n: &str) -> (&'static str, Map<String, Value>, Vec<&'static str>) {
    let mut m = Map::new();
    let mut r = vec![];
    if n != "list_repos" {
        m.insert("repo".into(), s());
        m.insert("projectPath".into(), s());
    }
    if matches!(n, "explore" | "search") {
        m.insert("query".into(), s());
        r.push("query");
    }
    if matches!(n, "callers" | "callees" | "impact" | "node") {
        m.insert("symbol".into(), s());
        m.insert("file".into(), s());
        if n != "node" {
            r.push("symbol");
        }
    }
    let desc = match n {
        "explore" => {
            m.insert("maxFiles".into(), i(1, cg_core::MAX_EXPLORE_FILES as u64));
            "Explore matching symbols, relationships and available indexed source across files."
        }
        "search" => {
            m.insert("kind".into(), s());
            m.insert("limit".into(), i(1, 100));
            "Search the published symbols by name."
        }
        "callers" | "callees" => {
            m.insert("limit".into(), i(1, 100));
            if n == "callers" {
                "Show incoming indexed calls and related reference kinds. Inspect the edge type; a reference is not proof of a call."
            } else {
                "Show outgoing indexed calls and related reference kinds; inspect the edge type."
            }
        }
        "impact" => {
            m.insert("depth".into(), i(1, 10));
            "Bounded dependency traversal, not a dynamic proof of runtime impact."
        }
        "node" => {
            for k in ["includeCode", "symbolsOnly"] {
                m.insert(k.into(), b());
            }
            for k in ["line", "offset"] {
                m.insert(k.into(), i(1, u32::MAX.into()));
            }
            m.insert("limit".into(), i(1, 2000));
            "Read a symbol or indexed file snapshot, not the live filesystem."
        }
        "files" => {
            m.insert("path".into(),json!({"type":"string","maxLength":4096,"description":"Repository-relative prefix; empty, dot or slash denotes this indexed repository root."}));
            m.insert("pattern".into(), s());
            m.insert(
                "format".into(),
                json!({"type":"string","enum":["tree","flat","grouped"]}),
            );
            m.insert("maxDepth".into(), i(0, 128));
            m.insert("includeMetadata".into(), b());
            "List files in the published snapshot."
        }
        "status" => "Report indexed file, symbol and edge statistics.",
        "list_repos" => "List repositories in the code graph.",
        _ => unreachable!(),
    };
    (desc, m, r)
}
pub fn validate(n: &str, v: &Value) -> Result<()> {
    let (_, props, required) = schema(n);
    let obj = v.as_object().context("arguments must be an object")?;
    for k in required {
        ensure!(obj.contains_key(k), "missing argument {k}");
    }
    if n == "node" {
        ensure!(
            obj.contains_key("symbol") || obj.contains_key("file"),
            "node requires symbol or file"
        );
    }
    for (k, v) in obj {
        let spec = props
            .get(k)
            .with_context(|| format!("unknown argument {k}"))?;
        match spec["type"].as_str() {
            Some("string") => {
                let v = v
                    .as_str()
                    .with_context(|| format!("{k} must be a string"))?;
                ensure!(
                    (!v.trim().is_empty() || (n == "files" && k == "path" && v.is_empty()))
                        && v.len() <= 4096,
                    "invalid length for {k}"
                );
                if let Some(e) = spec["enum"].as_array() {
                    ensure!(e.iter().any(|x| x == v), "invalid value for {k}");
                }
            }
            Some("integer") => {
                let num = v
                    .as_u64()
                    .with_context(|| format!("{k} must be a nonnegative integer"))?;
                ensure!(
                    (spec["minimum"].as_u64().unwrap()..=spec["maximum"].as_u64().unwrap())
                        .contains(&num),
                    "{k} outside supported range"
                );
            }
            Some("boolean") => ensure!(v.is_boolean(), "{k} must be a boolean"),
            _ => bail!("unexpected catalog schema"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod surface_tests {
    use super::*;
    #[test]
    fn only_a_short_name_or_one_prefix_can_enable_a_tool() {
        for invalid in [
            "spannercg_spannercg_search",
            "explore,",
            "ALL",
            "search,,node",
        ] {
            assert!(Catalog::new(Some(invalid)).is_err(), "{invalid}");
        }
        let mixed = Catalog::new(Some("  spannercg_search , node ")).unwrap();
        assert_eq!(mixed.authorize("spannercg_search").unwrap(), "search");
        assert!(mixed.authorize("spannercg_spannercg_search").is_err());
        assert!(mixed.authorize("spannercg_status").is_err());
    }
    #[test]
    fn opt_in_visibility_does_not_change_permissions_or_fixed_mode() {
        let mut c = Catalog::new(Some("all")).unwrap();
        assert_eq!(c.list(Some(1)).len(), 9);
        assert!(
            !c.needs_count(None),
            "fixed catalogs never open a graph just to list tools"
        );
        c.enable_upstream_surface(false);
        assert!(
            c.needs_count(None),
            "one local graph may infer its repository"
        );
        assert!(c.needs_count(Some("repo")));
        for (f, n, budget) in [
            (0, 4, 1),
            (499, 4, 1),
            (500, 9, 2),
            (4999, 9, 2),
            (5000, 9, 3),
            (14999, 9, 3),
            (15000, 9, 4),
            (24999, 9, 4),
            (25000, 9, 5),
        ] {
            let tools = c.list(Some(f));
            assert_eq!(tools.len(), n);
            assert!(tools[0]
                .description
                .as_ref()
                .unwrap()
                .contains(&format!("at most {budget} call")));
        }
        let mut explicit = Catalog::new(Some("explore")).unwrap();
        explicit.enable_upstream_surface(true);
        assert!(explicit.authorize("spannercg_list_repos").is_err());
        let mut default = Catalog::new(None).unwrap();
        default.enable_upstream_surface(true);
        assert_eq!(default.list(None).len(), 2);
        assert!(default.authorize("spannercg_status").is_err());
        assert!(!default.needs_count(None));
        assert!(default.needs_count(Some("repo")));
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    #[test]
    fn published_arguments_enforce_type_bounds_required_keys_and_enums() {
        let c = Catalog::new(Some("spannercg_search, search, node,files")).unwrap();
        assert_eq!(c.list(None).len(), 3);
        assert!(c.authorize("search").is_err());
        assert!(c.authorize("spannercg_callers").is_err());
        assert_eq!(c.authorize("spannercg_search").unwrap(), "search");
        assert!(Catalog::new(Some("all,unlisted")).is_err());
        assert!(Catalog::new(Some("search,")).is_err());
        assert_eq!(Catalog::new(Some("  ")).unwrap().list(None).len(), 1);
        for (name, args) in [
            ("node", json!({})),
            ("node", json!([])),
            ("node", json!({"file":"f","symbolsOnly":1})),
            ("search", json!({"query":"  "})),
            ("search", json!({"query":9})),
            ("search", json!({"limit":3})),
            ("search", json!({"query":"x".repeat(4097)})),
            ("search", json!({"query":"x","extra":false})),
            ("search", json!({"query":"x","limit":0})),
            ("search", json!({"query":"x","limit":-1})),
            ("search", json!({"query":"x","limit":0.5})),
            ("search", json!({"query":"x","limit":101})),
            ("files", json!({"format":"json"})),
        ] {
            assert!(validate(name, &args).is_err(), "{name} {args}");
        }
        for (name, args) in [
            ("search", json!({"query":"x".repeat(4096),"limit":1})),
            ("search", json!({"query":"x","limit":100})),
            ("files", json!({"format":"flat","maxDepth":0})),
            ("files", json!({"format":"grouped","maxDepth":128})),
            (
                "node",
                json!({"symbol":"func","symbolsOnly":false,"includeCode":true}),
            ),
        ] {
            assert!(validate(name, &args).is_ok(), "{name} {args}");
        }
    }
}
