use crate::{
    explore_budget::Budget,
    graph::{walk, Key},
    search::{definitions, search},
    Node, Store,
};
use anyhow::{anyhow, bail, ensure, Context, Result};
use globset::Glob;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) const SOURCE_BYTES: usize = 48 * 1024;

/// Internal inputs from the original ranked Explore pass, never serialized or
/// reconstructed from adjacent/result names.
#[derive(Default)]
pub(crate) struct DynamicInputs {
    #[cfg(feature = "syntax-hints")]
    pub(crate) hits: Vec<Node>,
    #[cfg(feature = "syntax-hints")]
    pub(crate) words: Vec<String>,
}
#[cfg(feature = "syntax-hints")]
fn capture_dynamic_inputs(inputs: &mut DynamicInputs, hits: &[Node], words: &[&str]) {
    inputs.words = words.iter().map(|word| (*word).to_owned()).collect();
    inputs.hits.clear();
    // Two executable candidates per word retain the existing ambiguity veto.
    // Declaration-only rows must not consume this budget before actual peers.
    if words.len() == 2 && words[0] != words[1] {
        for word in words {
            inputs.hits.extend(
                hits.iter()
                    .filter(|n| {
                        n.name == **word
                            && matches!(n.kind.as_str(), "function" | "method")
                            && !n.is_ts_interface_signature()
                    })
                    .take(2)
                    .cloned(),
            );
        }
    }
}

#[cfg(all(test, feature = "syntax-hints"))]
#[test]
fn dynamic_capture_excludes_declarations_before_candidate_limit() {
    let candidate = |id: &str, name: &str, declaration: bool| Node {
        id: id.into(),
        name: name.into(),
        kind: "method".into(),
        metadata: if declaration {
            json!({"model":"ts-interface-method-signature","declarationOnly":true,"runtimeVerified":false})
        } else {
            Value::Null
        },
        ..Default::default()
    };
    let hits = vec![
        candidate("decl1", "save", true),
        candidate("decl2", "save", true),
        candidate("owner", "route", false),
        candidate("peer", "save", false),
        candidate("second", "save", false),
        candidate("third", "save", false),
    ];
    let mut inputs = DynamicInputs::default();
    capture_dynamic_inputs(&mut inputs, &hits, &["route", "save"]);
    assert_eq!(inputs.words, vec!["route", "save"]);
    assert_eq!(
        inputs.hits.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
        vec!["owner", "peer", "second"]
    );
}

pub(crate) fn string<'a>(a: &'a Value, k: &str) -> Result<Option<&'a str>> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| anyhow!("{k} must be a string"))?;
            ensure!(s.len() <= 4096, "{k} exceeds 4096 bytes");
            Ok(Some(s))
        }
    }
}
fn req<'a>(a: &'a Value, k: &str) -> Result<&'a str> {
    string(a, k)?
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| anyhow!("{k} is required"))
}
fn number(a: &Value, k: &str, default: usize, max: usize) -> Result<usize> {
    match a.get(k) {
        None => Ok(default),
        Some(v) => Ok(v
            .as_u64()
            .ok_or_else(|| anyhow!("{k} must be a nonnegative integer"))?
            .min(max as u64) as usize),
    }
}
fn boolean(a: &Value, k: &str, default: bool) -> Result<bool> {
    match a.get(k) {
        None => Ok(default),
        Some(v) => v.as_bool().ok_or_else(|| anyhow!("{k} must be a boolean")),
    }
}
fn crop(s: &str, bytes: usize) -> &str {
    let mut n = bytes.min(s.len());
    while !s.is_char_boundary(n) {
        n -= 1
    }
    &s[..n]
}
fn brief(repo: &str, n: &Node) -> Value {
    let protected = !display_source_allowed(&n.file_path, &n.language);
    let name = crop(&n.name, 512);
    let qname = crop(&n.qualified_name, 1024);
    let signature = (!protected)
        .then(|| n.signature.as_deref().map(|s| crop(s, 800)))
        .flatten();
    let mut row = json!({"repo":repo,"id":n.id,"name":name,"qualifiedName":qname,"kind":n.kind,"filePath":n.file_path,"language":n.language,"startLine":n.start_line,"endLine":n.end_line,"signature":signature});
    if n.is_ts_interface_signature() && n.metadata["declarationOnly"] == true && n.metadata["runtimeVerified"] == false {
        row["declarationOnly"] = json!(true);
        row["runtimeVerified"] = json!(false);
    }
    row
}
pub(crate) fn slice(source: Option<&str>, offset: usize, limit: usize, bytes: usize) -> Value {
    let Some(s) = source else {
        return json!({"available":false,"reason":"source was not retained when indexing"});
    };
    let mut out = String::new();
    let mut end = None;
    let mut shortened = false;
    for (i, line) in s
        .lines()
        .enumerate()
        .skip(offset.saturating_sub(1))
        .take(limit)
    {
        let prefix = format!("{}\t", i + 1);
        let left = bytes.saturating_sub(out.len());
        if left <= prefix.len() {
            shortened = true;
            break;
        }
        out.push_str(&prefix);
        let chunk = crop(line, left - prefix.len() - 1);
        out.push_str(chunk);
        out.push('\n');
        end = Some(i + 1);
        if chunk.len() != line.len() {
            shortened = true;
            break;
        }
    }
    json!({"available":true,"text":out,"startLine":offset,"endLine":end,"byteTruncated":shortened,"origin":"indexedSnapshot"})
}
/// Line-numbered, bounded text for the local CLI's already digest-verified bytes.
pub fn numbered_source(text: &str, offset: u64, limit: u64) -> Value {
    crate::file_window::render(
        text,
        usize::try_from(offset).unwrap_or(usize::MAX),
        usize::try_from(limit).unwrap_or(usize::MAX),
        SOURCE_BYTES,
    )
}
/// Configuration bytes are restricted on navigation surfaces irrespective of retention.
pub fn display_source_allowed(path: &str, language: &str) -> bool {
    let protected = |s: &str| {
        ["yml", "yaml", "properties"]
            .iter()
            .any(|e| s.eq_ignore_ascii_case(e))
    };
    !protected(language)
        && !path
            .rsplit('/')
            .next()
            .unwrap_or("")
            .rsplit_once('.')
            .is_some_and(|(_, ext)| protected(ext))
}
fn protected_display() -> Value {
    json!({"available":false,"withheld":true,"reason":"configuration values withheld; only indexed keys are displayed"})
}
fn file_display_allowed(db: &Connection, repo: &str, path: &str) -> Result<bool> {
    let language: String = db.query_row(
        "SELECT language FROM file WHERE repo=? AND path=?",
        params![repo, path],
        |row| row.get(0),
    )?;
    Ok(display_source_allowed(path, &language))
}
fn display_slice(db: &Connection, repo: &str, n: &Node, budget: usize) -> Result<Value> {
    if !display_source_allowed(&n.file_path, &n.language)
        || !file_display_allowed(db, repo, &n.file_path)?
    {
        return Ok(protected_display());
    }
    Ok(slice(
        source(db, repo, &n.file_path)?.as_deref(),
        n.start_line as usize,
        (n.end_line - n.start_line + 1) as usize,
        budget,
    ))
}
fn source(db: &Connection, repo: &str, path: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT source FROM file WHERE repo=? AND path=?",
            params![repo, path],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}
/// A consistent view of all repositories at one SQLite WAL snapshot.
pub struct ReadView<'a> {
    store: &'a Store,
    pub(crate) transaction: rusqlite::Transaction<'a>,
}
impl Store {
    pub fn read_view(&self) -> Result<ReadView<'_>> {
        let transaction = self.db.unchecked_transaction()?;
        // A deferred transaction does not pin a WAL end mark until its first real read.
        transaction.query_row("SELECT EXISTS(SELECT 1 FROM repo)", [], |r| {
            r.get::<_, bool>(0)
        })?;
        Ok(ReadView {
            store: self,
            transaction,
        })
    }
    pub fn query(&self, repo: Option<&str>, tool: &str, args: &Value) -> Result<Value> {
        self.read_view()?.query(repo, tool, args)
    }
}
impl ReadView<'_> {
    /// Verification-only snapshot witness; not a public query or MCP field.
    #[cfg(feature = "verification-probes")]
    pub fn project_rank_tokens(&self, repo: &str) -> Result<BTreeSet<String>> {
        self.snapshot_revision(repo)?;
        crate::context_rank::snapshot_tokens(&self.transaction, repo)
    }
    /// Local CLI only: return the one repository bound to this checkout, at this same WAL snapshot.
    /// No filesystem paths or read-through flags are accepted through the graph query surface.
    pub fn checkout_repo(&self, requested: Option<&str>, binding: &str) -> Result<String> {
        let mut q = self.transaction.prepare("SELECT repo FROM provenance WHERE json_extract(data,'$._localCliRoot')=?1 AND (?2 IS NULL OR repo=?2) ORDER BY repo LIMIT 2")?;
        let ids = q
            .query_map(params![binding, requested], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ensure!(ids.len()==1,"checkout is not uniquely bound to this indexed repository; sync the requested checkout first or select --repo");
        let repo = ids.into_iter().next().unwrap();
        ensure!(
            !self.unindexed(&repo)?,
            "unindexed repository has no checkout authority"
        );
        Ok(repo)
    }
    pub fn snapshot_revision(&self, repo: &str) -> Result<String> {
        Ok(crate::repository::read_state(&self.transaction, repo)?
            .context("unknown repository")?
            .revision)
    }
    /// All file signatures from the same WAL snapshot as checkout authorization.
    pub fn source_manifest(&self, repo: &str) -> Result<crate::SourceManifest> {
        let revision = self.snapshot_revision(repo)?;
        let mut q = self.transaction.prepare(
            "SELECT path,language,json_extract(data,'$.contentHash') FROM file WHERE repo=?",
        )?;
        let files = q
            .query_map([repo], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(crate::SourceManifest { revision, files })
    }
    /// Indexed raw-file digest, not a local filepath. Consumers must read only from an explicitly bound checkout.
    pub fn file_digest(&self, repo: &str, path: &str) -> Result<String> {
        self.snapshot_revision(repo)?;
        Ok(self.transaction.query_row(
            "SELECT json_extract(data,'$.contentHash') FROM file WHERE repo=? AND path=?",
            [repo, path],
            |r| r.get(0),
        )?)
    }
    /// Original CLI result shape. The Rust searcher's own raw scores are not calibrated probabilities.
    pub fn scored_hits(
        &self,
        repo: &str,
        query: &str,
        kind: Option<&str>,
        limit: usize,
    ) -> Result<Value> {
        ensure!(limit <= 128, "search limit exceeds 128");
        self.snapshot_revision(repo)?;
        crate::config_guard::allow_navigation(&self.transaction)?;
        let hits = crate::search::search_scored(&self.transaction, repo, query, kind, limit)?;
        Ok(Value::Array(
            hits.into_iter()
                .map(|(n, score)| json!({"node":brief(repo,&n),"score":score}))
                .collect(),
        ))
    }

    /// Local library projection with caller-owned source authority. This is not a
    /// query option and does not open any host path. The returned bytes are checked
    /// against the exact selected file's digest in this same pinned read view.
    pub fn task_context_from_checkout(
        &self,
        repo: &str,
        args: &Value,
        mut read: impl FnMut(&str, &str) -> Result<crate::task_context::CheckoutSample>,
    ) -> Result<Value> {
        crate::config_guard::allow_navigation(&self.transaction)?;
        ensure!(args.get("repo").is_none(), "repository is selected by the local caller");
        ensure!(!self.unindexed(repo)?, "unindexed repository has no checkout authority");
        let rev = self.snapshot_revision(repo)?;
        let (opts, query) = crate::task_context::arguments(args)?;
        let budget = Budget::for_repo(&self.transaction, repo)?;
        let mut res = if query.trim().is_empty() {
            crate::task_context::project(query, vec![], vec![], false, opts.include_code)
        } else {
            explore_mode(&self.transaction, repo, args, budget, Some(&opts), Some(&mut read), None)?
        };
        res["repo"] = json!(repo);
        res["revision"] = json!(rev);
        res["revisions"] = json!({ (repo): rev });
        self.append_parse_failures(&mut res)?;
        crate::task_context::fit(&mut res)?;
        Ok(res)
    }

    // An actual partial publication must remain visible to the agent even
    // when it only asks for search or Explore rather than status.
    fn append_parse_failures(&self, result: &mut Value) -> Result<()> {
        let mut partial = BTreeMap::new();
        if let Some(revisions) = result["revisions"].as_object() {
            for (repo, revision) in revisions {
                if revision.is_null() { continue; }
                if let Some(scan) = self.published_scan(repo)? {
                    if scan.parse_failures != 0 {
                        partial.insert(repo.clone(), scan.parse_failures);
                    }
                }
            }
        }
        if !partial.is_empty() {
            result["indexParseFailures"] = json!(partial);
        }
        Ok(())
    }

    pub fn query(&self, repo: Option<&str>, tool: &str, args: &Value) -> Result<Value> {
        self.query_with_dynamic_inputs(repo, tool, args, None)
    }

    /// Only the explicit, checkout-bound CLI invokes this typed local profile.
    /// The caller validates and pins its checkout and normalizes changed identifiers.
    /// Use the same read view, configuration guard, repository and revision envelope.
    pub fn affected_local_compat(&self, repo: &str, args: &Value) -> Result<Value> {
        self.query_impl(
            Some(repo),
            "affected",
            args,
            None,
            crate::affected::FilterMode::LocalCompatibility,
        )
    }

    pub(crate) fn query_with_dynamic_inputs(
        &self,
        repo: Option<&str>,
        tool: &str,
        args: &Value,
        dynamic: Option<&mut DynamicInputs>,
    ) -> Result<Value> {
        self.query_impl(repo, tool, args, dynamic, crate::affected::FilterMode::Native)
    }

    fn query_impl(
        &self,
        repo: Option<&str>,
        tool: &str,
        args: &Value,
        dynamic: Option<&mut DynamicInputs>,
        affected_filter: crate::affected::FilterMode,
    ) -> Result<Value> {
        ensure!(args.is_object(), "tool arguments must be an object");
        let tx: &Connection = &self.transaction;
        let ordinary_explore = dynamic.is_none();
        let name = tool.strip_prefix("spannercg_").unwrap_or(tool);
        if matches!(
            name,
            "node"
                | "search"
                | "explore"
                | "callers"
                | "callees"
                | "impact"
                | "affected"
                | "symbol_uses"
                | "task_context"
        ) {
            crate::config_guard::allow_navigation(tx)?;
        }
        if name == "list_repos" {
            let mut q=tx.prepare("SELECT id,revision,indexed_at,(SELECT count(*) FROM file f WHERE f.repo=r.id) FROM repo r ORDER BY id")?;
            let rows = q
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, u64>(3)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let a=rows.into_iter().map(|(repo,rev,ts,files)|->Result<Value>{
                let state=crate::repository::state_from_row(tx,&repo,rev.clone(),ts)?;
                Ok(json!({"repo":repo,"revision":rev,"indexedAtUnix":state.indexed_at,"files":files,"repositoryState":if state.indexed_at.is_none(){"unindexed"}else{"published"}}))
            }).collect::<Result<Vec<_>>>()?;
            return Ok(json!({"repos":a}));
        }
        let repo = repo.or(string(args, "repo")?);
        let repo = match repo {
            Some(s) => s.to_string(),
            None => {
                let ids = self.store.repos()?;
                ensure!(
                    ids.len() == 1,
                    "select a repo explicitly ({} available)",
                    ids.len()
                );
                ids[0].clone()
            }
        };
        let rev = self
            .store
            .revision(&repo)?
            .ok_or_else(|| anyhow!("unknown repository: {repo}"))?;
        let mut explore_budget = None;
        let mut res = match name {
            "search" => {
                let limit = number(args, "limit", 10, 128)?;
                let mut ns = search(
                    tx,
                    &repo,
                    req(args, "query")?,
                    string(args, "kind")?,
                    limit + 1,
                )?;
                let truncated = ns.len() > limit;
                ns.truncate(limit);
                json!({"nodes":ns.iter().map(|n|brief(&repo,n)).collect::<Vec<_>>(),"truncated":truncated})
            }
            "task_context" => {
                let (opts, query) = crate::task_context::arguments(args)?;
                let budget = Budget::for_repo(tx, &repo)?;
                if query.trim().is_empty() {
                    crate::task_context::project(query, vec![], vec![], false, opts.include_code)
                } else {
                    explore_mode(tx, &repo, args, budget, Some(&opts), None, None)?
                }
            }
            "symbol_uses" => crate::portal::sql::query(tx, &repo, &rev, args)?,
            "text_search" => crate::source_text::query(tx, &repo, args)?,
            "affected" => crate::affected::affected(tx, &repo, args, affected_filter)?,
            "files" => file_list(tx, &repo, args)?,
            "status" => status(tx, &repo)?,
            "node" => node(tx, &repo, args)?,
            "callers" | "callees" | "impact" => traversal(tx, &repo, name, args)?,
            "explore" => {
                let b = Budget::for_repo(tx, &repo)?;
                explore_budget = Some(b);
                if dynamic.is_some() {
                    explore_mode(tx, &repo, args, b, None, None, dynamic)?
                } else {
                    explore(tx, &repo, args, b)?
                }
            }
            _ => bail!("unknown graph tool: {tool}"),
        };
        res["repo"] = json!(repo);
        res["revision"] = json!(rev);
        let mut ids = BTreeSet::new();
        collect_repos(&res, &mut ids);
        let revisions = ids
            .into_iter()
            .map(|r| Ok((r.clone(), self.store.revision(&r)?)))
            .collect::<Result<BTreeMap<_, _>>>()?;
        res["revisions"] = json!(revisions);
        if name != "status" {
            self.append_parse_failures(&mut res)?;
        }
        if name == "task_context" {
            crate::task_context::fit(&mut res)?;
        }
        if name == "symbol_uses" {
            crate::portal::fit(&mut res)?;
        }
        if let Some(b) = explore_budget {
            let high = |v: &Value| {
                v["nodes"].as_array().into_iter().flatten().any(|n| {
                    matches!(
                        n["entryEvidence"].as_str(),
                        Some("distinctiveExact" | "multipleNameTerms")
                    )
                })
            };
            // Reserve enough room for the longer low-evidence disposition up front.
            res["confidence"] = json!("low");
            res["nextAction"] = json!("Refine the symbol name or indexed file path.");
            b.fit(&mut res)?;
            if high(&res) {
                res["confidence"] = json!("high");
                res["nextAction"] = Value::Null;
            }
            if ordinary_explore && std::env::var("SPANNERCG_ADAPTIVE_EXPLORE").as_deref() != Ok("0") {
                crate::adaptive_context::adapt(tx, &repo, req(args, "query")?, &mut res, b.total)?;
            }
            crate::static_flow::append(tx, &repo, req(args, "query")?, &mut res, b.total)?;
            crate::event_dispatch::append(tx, &repo, req(args, "query")?, &mut res, b.total)?;
            if ordinary_explore {
                self.append_interface_family(&repo, req(args, "query")?, &mut res, b.total)?;
            }
        }
        Ok(res)
    }
}
fn collect_repos(v: &Value, ids: &mut BTreeSet<String>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| collect_repos(x, ids)),
        Value::Object(o) => {
            if let Some(r) = o.get("repo").and_then(Value::as_str) {
                ids.insert(r.to_string());
            }
            o.values().for_each(|x| collect_repos(x, ids));
        }
        _ => {}
    }
}
fn status(db: &Connection, repo: &str) -> Result<Value> {
    let mut c = BTreeMap::new();
    for (label, t) in [
        ("files", "file"),
        ("nodes", "node"),
        ("explicitEdges", "edge"),
        ("referenceSites", "ref"),
    ] {
        c.insert(
            label,
            db.query_row(
                &format!("SELECT count(*) FROM {t} WHERE repo=?"),
                [repo],
                |r| r.get::<_, u64>(0),
            )?,
        );
    }
    let repo_state = crate::repository::read_state(db, repo)?.context("unknown repository")?;
    let ts = repo_state.indexed_at;
    let scan = crate::repository::scan(db, repo)?;
    let state = if ts.is_none() {
        "unindexed"
    } else if let Some(s) = &scan {
        if s.complete() {
            "complete"
        } else {
            "partial"
        }
    } else {
        "publishedUnqualified"
    };
    let provenance: Option<Value> = db
        .query_row(
            "SELECT json_remove(data, '$._localCliRoot') FROM provenance WHERE repo=?",
            [repo],
            |r| crate::store::decode(r.get(0)?),
        )
        .optional()?;
    // Expose the small, completed-pass receipt, never internal binding data or local paths.
    let health: Option<Value> = if crate::store::has_evidence(db)? {
        db.query_row(
            "SELECT json_extract(data,'$.health') FROM derivation_evidence WHERE repo=?",
            [repo],
            |r| crate::store::decode(r.get(0)?),
        )
        .optional()?
    } else {
        None
    };
    // Whitelist the declaration schema; never expose arbitrary internal evidence.
    let mut frameworks = Vec::new();
    if crate::store::has_evidence(db)? {
        let mut stmt = db.prepare("SELECT json_extract(e.value,'$.manifest') FROM derivation_evidence d, json_each(d.data,'$.frameworkEvidence') e WHERE d.repo=? AND e.type='object' AND json_extract(e.value,'$.name')='react' AND json_extract(e.value,'$.basis')='declaredDependency' AND json_type(e.value,'$.manifest')='text' AND length(json_extract(e.value,'$.manifest'))<=4096 ORDER BY 1 LIMIT 1025")?;
        for p in stmt.query_map([repo], |r| r.get::<_, String>(0))? {
            let p = p?;
            if !p.contains(['\\', ':'])
                && !p.chars().any(char::is_control)
                && p.split('/').all(|c| !matches!(c, "" | "." | ".."))
                && p.rsplit('/').next() == Some("package.json")
            {
                anyhow::ensure!(
                    frameworks.len() < 1024,
                    "declared framework evidence exceeds package budget"
                );
                frameworks.push(json!({"name":"react","basis":"declaredDependency","manifest":p}));
            }
        }
    }
    let files_count = c["files"];
    let mut result = json!({"counts":c,"resolutionHealth":health,"frameworkEvidence":frameworks,"indexedAtUnix":ts,"provenance":provenance,"repositoryState":if ts.is_none(){"unindexed"}else{"published"},"index":{"state":state,"scan":scan},"sourceState":if ts.is_none(){"initialized; no indexed snapshot"}else{"indexed snapshot; current checkout not inspected"}});
    if let Some(scope)=crate::selected_file_local::reported_scope(db,repo,&repo_state.revision,files_count)? {result["index"]["scope"]=scope;}
    Ok(result)
}
/// Canonical prefix in the indexed namespace, never an operating-system path.
fn indexed_prefix(input: &str) -> Result<String> {
    ensure!(
        !input.chars().any(char::is_control),
        "control characters are not valid in an indexed path"
    );
    let path = input.replace('\\', "/");
    ensure!(
        !path.starts_with("//") || path.bytes().all(|b| b == b'/'),
        "network and device paths are not indexed prefixes"
    );
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => continue,
            ".." => bail!("parent traversal is not an indexed prefix"),
            _ => {}
        }
        let bytes = part.as_bytes();
        ensure!(
            !(bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'),
            "host drive paths are not indexed prefixes"
        );
        if parts.is_empty() {
            if let Some((scheme, _)) = part.split_once(':') {
                let mut chars = scheme.bytes();
                ensure!(
                    !(chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                        && chars
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))),
                    "URIs are not indexed prefixes"
                );
            }
        }
        parts.push(part);
    }
    Ok(parts.join("/"))
}
fn file_list(db: &Connection, repo: &str, a: &Value) -> Result<Value> {
    let prefix = indexed_prefix(string(a, "path")?.unwrap_or(""))?;
    let pattern = string(a, "pattern")?
        .map(Glob::new)
        .transpose()?
        .map(|g| g.compile_matcher());
    let meta = boolean(a, "includeMetadata", true)?;
    let depth = number(a, "maxDepth", usize::MAX, 256)?;
    let limit = number(a, "limit", 1000, 2000)?;
    let format = string(a, "format")?.unwrap_or("tree");
    ensure!(
        ["tree", "flat", "grouped"].contains(&format),
        "invalid files format"
    );
    let mut st=db.prepare("SELECT f.path,f.language,(SELECT count(*) FROM node n WHERE n.repo=f.repo AND n.path=f.path) FROM file f WHERE f.repo=?1 AND (?2='' OR f.path=?2 OR substr(f.path,1,length(?2)+1)=?2||'/') ORDER BY f.path")?;
    let mut files = Vec::new();
    let mut groups = BTreeMap::<String, Vec<Value>>::new();
    let mut truncated = false;
    for row in st.query_map(params![repo, prefix], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, u64>(2)?,
        ))
    })? {
        let (path, lang, n) = row?;
        let sub = path
            .strip_prefix(prefix.as_str())
            .unwrap_or(&path)
            .trim_start_matches('/');
        if sub.matches('/').count() > depth
            || pattern.as_ref().is_some_and(|p| {
                !p.is_match(&path)
                    && !(a["pattern"].as_str().is_some_and(|s| !s.contains('/'))
                        && p.is_match(path.rsplit('/').next().unwrap_or(&path)))
            })
        {
            continue;
        }
        if files.len() == limit {
            truncated = true;
            break;
        }
        let entry = if meta {
            json!({"path":path,"language":lang,"nodeCount":n})
        } else {
            json!(path)
        };
        match format {
            "grouped" => {
                groups.entry(lang).or_default().push(entry.clone());
            }
            "tree" => {
                groups
                    .entry(path.rsplit_once('/').map_or("", |x| x.0).into())
                    .or_default()
                    .push(entry.clone());
            }
            _ => {}
        }
        files.push(entry)
    }
    let mut v = json!({"files":files,"format":format,"truncated":truncated});
    if format == "tree" {
        v["directories"] = json!(groups)
    } else if format == "grouped" {
        v["groups"] = json!(groups)
    }
    Ok(v)
}
fn traversal(db: &Connection, repo: &str, tool: &str, a: &Value) -> Result<Value> {
    let file = string(a, "file")?;
    let ds = definitions(db, repo, req(a, "symbol")?, file, None)?;
    if ds.is_empty() {
        return Ok(
            json!({"ambiguous":false,"found":false,"matches":[],"truncated":false,
          "reason":if file.is_some() {"no definition matched the selected file"}else{"symbol not found"}}),
        );
    }
    let depth = if tool == "impact" {
        number(a, "depth", 2, 12)?
    } else {
        1
    };
    let limit = number(a, "limit", if tool == "impact" { 100 } else { 20 }, 256)?;
    if ds.len() == 1 {
        return traversal_group(db, repo, tool, &ds[0], depth, limit);
    }
    // One deterministic shared result budget, rather than a full traversal budget per homonym.
    const MAX_GROUPS: usize = 8;
    let count = ds.len().min(MAX_GROUPS).min(limit);
    let mut groups = Vec::with_capacity(count);
    let mut truncated = count < ds.len();
    for (i, n) in ds.iter().take(count).enumerate() {
        let share = limit / count + usize::from(i < limit % count);
        let group = traversal_group(db, repo, tool, n, depth, share)?;
        truncated |= group["truncated"] == true;
        groups.push(group);
    }
    Ok(
        json!({"ambiguous":true,"found":true,"matches":ds.iter().take(64).map(|d|brief(repo,d)).collect::<Vec<_>>(),
        "groups":groups,"groupLimit":MAX_GROUPS,"nodeBudget":limit,"truncated":truncated,
        "matchesTruncated":ds.len()>64,"groupsTruncated":count<ds.len()}),
    )
}
fn traversal_group(
    db: &Connection,
    repo: &str,
    tool: &str,
    n: &Node,
    depth: usize,
    limit: usize,
) -> Result<Value> {
    let w = walk(
        db,
        &Key::of(repo, &n.id),
        n,
        tool != "callees",
        tool == "impact",
        depth,
        limit,
    )?;
    let nodes = w
        .nodes
        .into_iter()
        .map(|(k, (n, d))| {
            let mut v = brief(&k.repo, &n);
            v["depth"] = json!(d);
            v
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"root":brief(repo,n),"nodes":nodes,"edges":w.edges,"truncated":w.truncated,"meaning":"static indexed evidence; absence is not proof of no runtime dependency"}),
    )
}
fn node(db: &Connection, repo: &str, a: &Value) -> Result<Value> {
    let file = string(a, "file")?;
    if let Some(symbol) = string(a, "symbol")? {
        let line = a
            .get("line")
            .map(|_| number(a, "line", 0, u32::MAX as usize).map(|x| x as u32))
            .transpose()?;
        let ds = definitions(db, repo, symbol, file, line)?;
        let include = boolean(a, "includeCode", false)?;
        let per = SOURCE_BYTES / ds.len().clamp(1, 64);
        let mut details = Vec::new();
        for n in ds.iter().take(64) {
            let mut info = brief(repo, n);
            if n.kind == "route"
                && n.metadata["framework"] == "nestjs"
                && display_source_allowed(&n.file_path, &n.language)
            {
                let mount = &n.metadata["declaredMount"];
                // Never pass through arbitrary stored metadata or claim a deployed URL.
                if let (Some(path), Some(file), Some(line), Some(column)) = (
                    mount["path"].as_str(),
                    mount["sourceFile"].as_str(),
                    mount["line"].as_u64(),
                    mount["column"].as_u64(),
                ) {
                    if mount["runtimeVerified"] == false
                        && path.starts_with('/')
                        && path.len() <= 2048
                        && path
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"/:_~-.".contains(&c))
                        && file.len() <= 4096
                        && !file
                            .chars()
                            .any(|c| c.is_control() || matches!(c, '\\' | ':'))
                        && !file.split('/').any(|s| matches!(s, "" | "." | ".."))
                        && line > 0
                        && line <= u32::MAX as u64
                        && column <= u32::MAX as u64
                    {
                        info["declaredMount"] = json!({"path":path,"sourceFile":file,"line":line,"column":column,"runtimeVerified":false});
                    }
                }
            }
            if let Some(path) = n.metadata["declaredRustPath"].as_str() {
                info["declaredRustPath"] = json!(path);
            }
            if include {
                info["code"] = display_slice(db, repo, n, per)?;
            }
            if ds.len() == 1 {
                for (k, dir) in [("callers", true), ("callees", false)] {
                    let w = walk(db, &Key::of(repo, &n.id), n, dir, false, 1, 16)?;
                    info[k] = json!({"nodes":w.nodes.iter().map(|(k,(n,_))|brief(&k.repo,n)).collect::<Vec<_>>(),"edges":w.edges,"truncated":w.truncated});
                }
            }
            details.push(info)
        }
        let mut result = json!({"nodes":details,"ambiguous":ds.len()>1,"truncated":ds.len()>64});
        if ds.len() > 1 {
            result["note"] = json!(format!(
                "Multiple symbols named {symbol:?}; pass a file or line to select a definition."
            ));
        }
        return Ok(result);
    }
    let f = file.context("symbol or file is required")?;
    let f = f.strip_prefix("./").unwrap_or(f);
    let mut s=db.prepare("SELECT path FROM file WHERE repo=?1 AND (path=?2 OR substr(path,-length(?2)-1)='/'||?2) ORDER BY (path=?2) DESC,path LIMIT 65")?;
    let ps = s
        .query_map(params![repo, f], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let path = if ps.first().is_some_and(|p| p == f) || ps.len() == 1 {
        ps.first()
    } else {
        None
    };
    let Some(path) = path else {
        return Ok(
            json!({"files":ps.iter().take(64).collect::<Vec<_>>(),"found":!ps.is_empty(),"ambiguous":ps.len()>1,"truncated":ps.len()>64}),
        );
    };
    let mut v = json!({"file":path});
    let permitted = file_display_allowed(db, repo, path)?;
    let symbols = boolean(a, "symbolsOnly", false)?;
    if !permitted {
        v["code"] = protected_display();
    }
    if symbols || !permitted {
        let mut stmt=db.prepare("SELECT data FROM node WHERE repo=? AND path=? AND kind NOT IN ('file','import','export') ORDER BY start_line,id LIMIT 257")?;
        let ns = stmt
            .query_map(params![repo, path], |row| {
                crate::store::decode::<Node>(row.get(0)?)
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        v["nodes"] = json!(ns
            .iter()
            .take(256)
            .map(|n| {
                let mut row = brief(repo, n);
                if !permitted {
                    row.as_object_mut()
                        .expect("brief object")
                        .remove("signature");
                }
                row
            })
            .collect::<Vec<_>>());
        v["truncated"] = json!(ns.len() > 256);
    } else {
        let off = number(a, "offset", 1, usize::MAX)?.max(1);
        let limit = number(a, "limit", 2000, 2000)?;
        v["code"] = match source(db, repo, path)? {
            Some(src) => {
                let mut code = crate::file_window::render(&src, off, limit, SOURCE_BYTES);
                code["origin"] = json!("indexedSnapshot");
                code
            }
            None => json!({"available":false,"reason":"source was not retained when indexing"}),
        };
    }
    let mut s = db.prepare_cached(crate::affected::DEPENDENTS)?;
    let d = s
        .query_map(params![repo, path, 65i64], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    v["localDependentFiles"] = json!(d.iter().take(64).collect::<Vec<_>>());
    v["dependentFilesTruncated"] = json!(d.len() > 64);
    let mut possible = db.prepare_cached(crate::affected::POSSIBLE_PHP_DEPENDENTS)?;
    let paths = possible.query_map(params![repo, path, 65i64], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !paths.is_empty() {
        v["possibleLocalDependentFiles"] = json!(paths.iter().take(64).collect::<Vec<_>>());
        v["possibleDependentFilesTruncated"] = json!(paths.len() > 64);
        v["possibleDependentFilesMeaning"] = json!("PHP script-directory fallback candidates only; runtime include target unverified");
    }

    Ok(v)
}
// Match the existing static test classifier and the additional Ruby/Dart
// suffixes used by upstream Explore. Do not change affected-test semantics.
fn explore_test_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    crate::affected::test_name(path)
        || ["_spec.rb", "_test.rb", "_test.dart"]
            .iter()
            .any(|suffix| lower.ends_with(suffix))
}

fn explicit_test_context(raw: &str, words: &[&str], candidates: &[(Key, &Node)]) -> bool {
    let mentions = raw.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|word| {
        matches!(word.to_ascii_lowercase().as_str(), "test" | "tests" | "testing" | "spec" | "verify" | "verifies")
    });
    mentions || candidates.iter().any(|(_, node)| {
        if !explore_test_file(&node.file_path) { return false; }
        let basename = node.file_path.rsplit('/').next().unwrap_or(&node.file_path);
        words.iter().any(|word| {
            *word == node.file_path || (word.contains('.') && *word == basename)
                || (words.len() == 1 || crate::context_rank::distinctive(word))
                    && (node.name.eq_ignore_ascii_case(word)
                        || node.qualified_name.eq_ignore_ascii_case(word)
                        || (word.contains('.') && node.qualified_name.eq_ignore_ascii_case(&word.replace('.', "::"))))
        })
    })
}

fn explore(db: &Connection, repo: &str, a: &Value, budget: Budget) -> Result<Value> {
    explore_mode(db, repo, a, budget, None, None, None)
}
fn explore_mode(
    db: &Connection,
    repo: &str,
    a: &Value,
    budget: Budget,
    task: Option<&crate::task_context::Options>,
    mut checkout: Option<&mut crate::task_context::CheckoutReader<'_>>,
    dynamic: Option<&mut DynamicInputs>,
) -> Result<Value> {
    let max = number(a, "maxFiles", budget.files, crate::MAX_EXPLORE_FILES)?;
    let raw = req(a, "query")?;
    let query = crate::query_syntax::normalize_query_spelling(raw);
    let mut hits = if task.is_none() {
        crate::search::search_for_explore(db, repo, raw, &query, 25)?
    } else {
        search(db, repo, &query, None, 25)?
    };
    // A named definition in a multi-term query outranks a coincidental path or
    // substring match, even if an alphabetically earlier file also matched.
    // Preserve the established database ordering for ties.
    let parsed = crate::query_syntax::parse_native_query(&query);
    let mut lexical = crate::lexical_retrieval::lookup(db, repo, &parsed)?;
    let mut seen_ids: BTreeSet<_> = hits.iter().map(|n| n.id.clone()).collect();
    hits.extend(
        lexical
            .nodes
            .drain(..)
            .filter(|n| seen_ids.insert(n.id.clone())),
    );
    let words: Vec<_> = parsed
        .text
        .split_whitespace()
        .map(|w| w.trim_matches('"'))
        .collect();
    let policy = crate::context_rank::Ranking::new(
        &parsed.text,
        &crate::context_rank::snapshot_tokens(db, repo)?,
    );
    let sibling_files = crate::lexical_retrieval::named_siblings(&words, &hits);
    let legacy_rank = |n: &Node| {
        if words.iter().any(|w| {
            n.name.eq_ignore_ascii_case(w)
                || n.qualified_name.eq_ignore_ascii_case(w)
                || (w.contains('.') && n.qualified_name.eq_ignore_ascii_case(&w.replace('.', "::")))
        }) {
            return 0;
        }
        let basename = n.file_path.rsplit('/').next().unwrap_or(&n.file_path);
        if words
            .iter()
            .any(|w| *w == n.file_path || (w.contains('.') && *w == basename))
        {
            let public = n.metadata["isExported"] == true || n.metadata["visibility"] == "public";
            let implementation = matches!(
                n.kind.as_str(),
                "function" | "class" | "struct" | "trait" | "enum"
            );
            return match (public, implementation) {
                (true, true) => 1,
                (true, false) => 2,
                (false, true) => 3,
                _ => 4,
            };
        }
        5
    };
    let rank = |n: &Node, local: bool, rank_policy: &crate::context_rank::Ranking| {
        let (exact, count) = rank_policy.evidence(n);
        let legacy = legacy_rank(n);
        // Keep explicit symbol and file choices ahead of prose. A dictionary
        // word like "flat" alone is not confirmation of a prose intent.
        let tier = if exact || words.len() == 1 && legacy == 0 {
            0
        } else if (1..=4).contains(&legacy) {
            1
        } else if local && legacy == 0 && sibling_files.contains(n.file_path.as_str()) {
            1
        } else if count >= 2 || local && lexical.scores.contains_key(&n.id) {
            2
        } else if legacy == 0 {
            3
        } else {
            4
        };
        (
            tier,
            legacy.min(4).max(1),
            std::cmp::Reverse(count),
            std::cmp::Reverse(rank_policy.path_score(&n.file_path)),
        )
    };
    hits.sort_by_cached_key(|n| rank(n, true, &policy));
    let mut truncated = hits.len() > 24 || lexical.limited;
    hits.truncate(24);
    #[cfg(feature = "syntax-hints")]
    if let Some(inputs) = dynamic {
        capture_dynamic_inputs(inputs, &hits, &words);
    }
    #[cfg(not(feature = "syntax-hints"))]
    let _ = dynamic;
    let mut keys = BTreeSet::new();
    let mut files = BTreeMap::new();
    let mut selected = Vec::new();
    let mut edges = BTreeSet::new();
    let mut adjacent = Vec::new();
    for n in hits.iter().take(8) {
        if task.is_some() && !crate::task_context::bounded_identity(n) {
            truncated = true;
            continue;
        }
        for dir in [true, false] {
            let w = crate::graph::walk_scoped(
                db,
                &Key::of(repo, &n.id),
                n,
                dir,
                false,
                task.map_or(1, |t| t.depth),
                8,
                task.is_some(),
            )?;
            truncated |= w.truncated;
            edges.extend(w.edges);
            adjacent.extend(w.nodes.into_iter().map(|(k, (n, _))| (k, n)));
        }
    }
    let mut remaining = budget.source;
    let mut candidates: Vec<_> = hits
        .iter()
        .map(|n| (Key::of(repo, &n.id), n))
        .chain(adjacent.iter().map(|(key, n)| (key.clone(), n)))
        .collect();
    // Public entry points in explicitly named files may have arrived through a
    // reference, not the initial symbol lookup. Keep them ahead of boilerplate.
    let mut scoped_policies = BTreeMap::new();
    for (key, _) in &candidates {
        if key.repo != repo && !scoped_policies.contains_key(&key.repo) {
            scoped_policies.insert(key.repo.clone(), crate::context_rank::Ranking::new(
                &parsed.text, &crate::context_rank::snapshot_tokens(db, &key.repo)?));
        }
    }
    candidates.sort_by_cached_key(|(k, n)| rank(n, k.repo == repo,
        scoped_policies.get(&k.repo).unwrap_or(&policy)));
    // Upstream's non-test Explore excludes incidental test source groups only
    // when at least two implementation file groups remain (tools.ts:3458–3476).
    // Keep exact test intent and the independent reverse-call witness path.
    if task.is_none() && parsed.name_filters.is_empty() && parsed.path_filters.is_empty()
        && !explicit_test_context(raw, &words, &candidates) {
        let implementation_files: BTreeSet<_> = candidates.iter()
            .filter(|(_, n)| !explore_test_file(&n.file_path)
                && !matches!(n.kind.as_str(), "file" | "import" | "export" | "config_key"))
            .map(|(key,n)| (&key.repo, &n.file_path))
            .collect();
        if implementation_files.len() >= 2 {
            let before = candidates.len();
            candidates.retain(|(_, n)| !explore_test_file(&n.file_path));
            truncated |= candidates.len() < before;
        }
    }
    let mut blocks = 0;
    for (k, n) in candidates {
        if task.is_some() && !crate::task_context::bounded_identity(n) {
            truncated = true;
            continue;
        }
        if keys.contains(&k) {
            continue;
        }
        if keys.len() >= task.map_or(32, |t| t.nodes) {
            truncated = true;
            break;
        }
        let f = (k.repo.clone(), n.file_path.clone());
        if !files.contains_key(&f) && files.len() >= max {
            truncated = true;
            continue;
        }
        keys.insert(k.clone());
        let used = files.entry(f).or_insert(0usize);
        let mut item = brief(&k.repo, n);
        if k.repo == repo && hits.iter().any(|root| root.id == n.id) {
            let (exact, count) = policy.evidence(n);
            item["entryEvidence"] = json!(if exact {
                "distinctiveExact"
            } else if count >= 2 || lexical.scores.get(&n.id).is_some_and(|v| *v >= 2) {
                "multipleNameTerms"
            } else if lexical.scores.contains_key(&n.id) {
                "nameSegment"
            } else {
                "weakLexical"
            });
        }
        if let Some(t) = task {
            if t.include_code && blocks < t.blocks && remaining > 0 {
                let room = remaining.min(t.block_bytes);
                let block = if let Some(read) = checkout.as_deref_mut() {
                    ensure!(k.repo == repo, "checkout context cannot cross repository scope");
                    if room == 0 {
                        json!({"available":false,"reason":"context source byte budget"})
                    } else {
                        crate::task_context::checkout_source(db, repo, n, room, read)?
                    }
                } else {
                    crate::task_context::source(db, repo, n, room)?
                };
                let bytes = block["text"].as_str().map_or(0, str::len);
                remaining -= bytes;
                if bytes > 0 {
                    blocks += 1;
                }
                truncated |= block["byteTruncated"] == true;
                item["code"] = block;
            }
        } else if remaining > 16 {
            let room = budget.per_file - *used;
            if room > 16 {
                let snippet = display_slice(db, &k.repo, n, room.min(remaining).min(3200))?;
                let charged = snippet["text"].as_str().map_or(0, str::len);
                *used += charged;
                remaining -= charged;
                truncated |= snippet["byteTruncated"] == true;
                item["code"] = snippet;
            } else {
                truncated = true;
                item["code"] = json!({"available":false,"reason":"file source byte budget"});
            }
        } else {
            truncated = true;
            item["code"] = json!({"available":false,"reason":"context byte budget"});
        }
        selected.push(item);
    }
    if let Some(t) = task {
        let edges = edges
            .into_iter()
            .filter(|e| keys.contains(&e.from) && keys.contains(&e.to))
            .collect::<Vec<_>>();
        let mut r = crate::task_context::project(
            raw,
            selected,
            edges
                .into_iter()
                .map(serde_json::to_value)
                .collect::<serde_json::Result<Vec<_>>>()?,
            truncated,
            t.include_code,
        );
        r["depthLimit"] = json!(t.depth);
        return Ok(r);
    }
    let blast = crate::explore_calls::collect(
        db,
        repo,
        hits.iter().filter(|n| {
            crate::explore_calls::callable(&n.kind) && !n.is_ts_interface_signature() && keys.contains(&Key::of(repo, &n.id))
        }),
    )?;
    let links = edges
        .into_iter()
        .filter(|e| keys.contains(&e.from) && keys.contains(&e.to))
        .collect::<Vec<_>>();
    #[cfg(feature = "syntax-hints")]
    let diagnostics = crate::dynamic_sites::reports(db, repo, &selected, &hits, &words)?;
    let result = json!({"nodes":selected,"edges":links,"blastRadius":blast,"sourceBytes":budget.source-remaining,"sourceByteBudget":budget.source,"truncated":truncated,"meaning":"ranked static code context from indexed revisions, not a proof of runtime behavior"});
    #[cfg(feature = "syntax-hints")]
    let result = if diagnostics.is_empty() {
        result
    } else {
        let mut r = result;
        r["dynamicSites"] = json!(diagnostics);
        r
    };
    Ok(result)
}

#[cfg(test)]
mod adaptive_controls;
