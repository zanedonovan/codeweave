//! Upstream tool names and argument casing; the descriptions reflect snapshot semantics.
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
pub const MAX_TEXT_BYTES: usize = 4096;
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
    response_format: crate::navigation_markdown::ResponseFormat,
}
impl Catalog {
    pub fn new(list: Option<&str>) -> Result<Self> {
        let explicit = list.is_some_and(|s| !s.trim().is_empty());
        let build = |allowed| Self {
            allowed,
            explicit,
            adaptive: false,
            shared: false,
            response_format: Default::default(),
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
    pub(crate) fn set_response_format(
        &mut self,
        format: crate::navigation_markdown::ResponseFormat,
    ) {
        self.response_format = format;
    }
    pub(crate) fn response_format(&self) -> crate::navigation_markdown::ResponseFormat {
        self.response_format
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
    #[cfg(test)]
    pub fn list(&self, files: Option<u64>) -> Vec<rmcp::model::Tool> {
        self.list_scoped(files, false, false, false)
    }
    pub fn list_scoped(
        &self,
        files: Option<u64>,
        path_alias: bool,
        exact_alias: bool,
        verified_source: bool,
    ) -> Vec<rmcp::model::Tool> {
        use rmcp::model::{Tool, ToolAnnotations};
        NAMES
            .iter()
            .filter(|n| self.allowed.contains(**n))
            .filter(|n| !self.adaptive || files.is_none_or(|f| f>=500) || matches!(**n,"explore"|"node"|"search"|"list_repos"))
            .map(|&name| {
                let (desc, mut properties, required) = schema(name);
                if (verified_source && matches!(name, "node" | "explore")) || (!path_alias && !exact_alias) {
                    properties.remove("projectPath");
                } else if exact_alias {
                    if let Some(alias) = properties.get_mut("projectPath") {
                        alias["description"] = json!("Exact operator-configured absolute lexical alias to a published repository, never a checkout. Maximum 4096 UTF-8 bytes.");
                    }
                }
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
    json!({"type":"string","minLength":1,"maxLength":MAX_TEXT_BYTES,"description":"Nonblank text, at most 4096 UTF-8 bytes."})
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
        let mut alias = s();
        alias["description"] = json!("Optional absolute path within the configured root; selects its bound repository, never a new checkout. Maximum 4096 UTF-8 bytes.");
        m.insert("projectPath".into(), alias);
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
            let mut kind = s();
            kind["description"] = json!(
                "Indexed symbol kind; type also matches type_alias. Maximum 4096 UTF-8 bytes."
            );
            m.insert("kind".into(), kind);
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
            m.insert("path".into(),json!({"type":"string","maxLength":MAX_TEXT_BYTES,"description":"Repository-relative prefix; empty, dot or slash denotes this indexed repository root. Maximum 4096 UTF-8 bytes."}));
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
    validate_impl(n, v, false)
}
/// Local opt-in presentation only; the validation rules stay shared.
pub(crate) fn validate_tool_result(n: &str, v: &Value) -> Result<()> {
    validate_impl(n, v, true)
}
fn validate_impl(n: &str, v: &Value, tool_result: bool) -> Result<()> {
    let (_, props, required) = schema(n);
    let required_text =
        |k: &str| tool_result && required.contains(&k) && matches!(k, "query" | "symbol");
    let obj = v.as_object().context("arguments must be an object")?;
    for &k in &required {
        if required_text(k) {
            ensure!(obj.contains_key(k), "{k} must be a non-empty string");
        } else {
            ensure!(obj.contains_key(k), "missing argument {k}");
        }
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
            .context("unknown argument; consult tools/list")?;
        match spec["type"].as_str() {
            Some("string") => {
                let v = v.as_str().with_context(|| {
                    if required_text(k) {
                        format!("{k} must be a non-empty string")
                    } else {
                        format!("{k} must be a string")
                    }
                })?;
                ensure!(
                    v.len() <= MAX_TEXT_BYTES,
                    "{k} exceeds the maximum length of {MAX_TEXT_BYTES} UTF-8 bytes"
                );
                ensure!(
                    !v.trim().is_empty() || (n == "files" && k == "path" && v.is_empty()),
                    "{}",
                    if required_text(k) {
                        format!("{k} must be a non-empty string")
                    } else {
                        format!("{k} must not be blank")
                    }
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
    fn tool_result_validation_changes_only_required_text_diagnostics() {
        for (name, args, ordinary, compatible) in [
            (
                "search",
                json!({}),
                "missing argument query",
                "query must be a non-empty string",
            ),
            (
                "search",
                json!({"query":null}),
                "query must be a string",
                "query must be a non-empty string",
            ),
            (
                "explore",
                json!({"query":" "}),
                "query must not be blank",
                "query must be a non-empty string",
            ),
            (
                "callers",
                json!({"symbol":0}),
                "symbol must be a string",
                "symbol must be a non-empty string",
            ),
            (
                "node",
                json!({"symbol":false}),
                "symbol must be a string",
                "symbol must be a string",
            ),
            (
                "node",
                json!({}),
                "node requires symbol or file",
                "node requires symbol or file",
            ),
        ] {
            assert_eq!(validate(name, &args).unwrap_err().to_string(), ordinary);
            assert_eq!(
                validate_tool_result(name, &args).unwrap_err().to_string(),
                compatible
            );
        }
        let exactly = "界".repeat(1365) + "a";
        for value in [
            json!({"query":exactly}),
            json!({"query":exactly+"b"}),
            json!({"query":"q","limit":-1}),
            json!({"query":"q","extra":0}),
            json!({"query":"q","projectPath":false}),
        ] {
            let legacy = validate("search", &value).map_err(|e| e.to_string());
            let compatible = validate_tool_result("search", &value).map_err(|e| e.to_string());
            assert_eq!(legacy, compatible);
        }
    }

    #[test]
    fn text_errors_identify_the_field_and_bound_without_reflecting_input() {
        let exactly = "界".repeat(1365) + "a";
        assert_eq!(exactly.len(), MAX_TEXT_BYTES);
        assert!(validate("search", &json!({"query": exactly})).is_ok());
        let err = validate("search", &json!({"query": exactly + "b"})).unwrap_err();
        assert_eq!(
            err.to_string(),
            "query exceeds the maximum length of 4096 UTF-8 bytes"
        );
        assert_eq!(
            validate("search", &json!({"query":"  "}))
                .unwrap_err()
                .to_string(),
            "query must not be blank"
        );
        assert_eq!(
            validate("search", &json!({"query":"x", "private-unknown-key":0}))
                .unwrap_err()
                .to_string(),
            "unknown argument; consult tools/list"
        );
        assert!(validate("files", &json!({"path":""})).is_ok());
        assert!(validate("files", &json!({"path":"  "})).is_err());
    }
    #[test]
    fn project_path_visibility_is_a_per_session_projection_not_a_shared_grant() {
        let catalog = Catalog::new(Some("search,list_repos")).unwrap();
        for bound in [true, false, true] {
            let tools = catalog.list_scoped(None, bound, false, false);
            assert_eq!(tools.len(), 2);
            let graph = serde_json::to_value(&tools[0]).unwrap();
            let registry = serde_json::to_value(&tools[1]).unwrap();
            assert_eq!(
                graph["inputSchema"]["properties"]
                    .get("projectPath")
                    .is_some(),
                bound
            );
            assert_eq!(graph["inputSchema"]["required"], json!(["query"]));
            assert!(registry["inputSchema"]["properties"]
                .get("projectPath")
                .is_none());
        }
    }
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
