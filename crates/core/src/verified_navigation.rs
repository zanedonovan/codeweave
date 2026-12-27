//! Explicit caller-owned checkout projection; no path access or graph writes.
use crate::{
    display_source_allowed, explore_budget,
    task_context::{checkout_text, CheckoutSample, FILE_BOUND},
    ReadView,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const MAX_FILES: usize = 4;

fn omitted(reason: &str) -> Value {
    json!({"available":false,"reason":reason})
}
fn withheld(code: &Value) -> bool {
    code["withheld"] == true
}
fn amount(code: &Value) -> usize {
    code["text"].as_str().map_or(0, str::len)
}
fn matched(mut code: Value) -> Value {
    code["origin"] = json!("verifiedCheckout");
    code["checkoutEvidence"] = json!("matched");
    code
}

#[cfg(feature = "syntax-hints")]
fn append_verified_sites(result: &mut Value, budget: explore_budget::Budget, sites: Vec<Value>) -> Result<()> {
    if !sites.is_empty() {
        result["dynamicSites"] = json!(sites);
        explore_budget::account(result)?;
        if !explore_budget::fits(result, budget.total) {
            result.as_object_mut().expect("query object").remove("dynamicSites");
            result["truncated"] = json!(true);
            explore_budget::account(result)?;
        }
    }
    Ok(())
}

impl ReadView<'_> {
    /// Called only on the ordinary result constructed inside this same read view.
    pub(crate) fn project_verified_navigation(
        &self,
        repo: &str,
        tool: &str,
        args: &Value,
        result: &mut Value,
        dynamic: Option<&crate::query::DynamicInputs>,
        mut read: impl FnMut(&str, &str) -> Result<CheckoutSample>,
    ) -> Result<()> {
        #[cfg(not(feature = "syntax-hints"))]
        let _ = dynamic;
        let revision = self.snapshot_revision(repo)?;
        ensure!(
            result["repo"] == repo && result["revision"] == revision,
            "unbound response"
        );
        let mut samples = BTreeMap::<(String, String), CheckoutSample>::new();
        let mut sample = |path: &str, digest: &str| {
            let key = (path.to_owned(), digest.to_owned());
            if let Some(previous) = samples.get(&key) {
                return Ok(previous.clone());
            }
            if samples.len() >= MAX_FILES {
                return Ok(CheckoutSample::AttemptLimit);
            }
            let actual = read(path, digest)?;
            samples.insert(key, actual.clone());
            Ok(actual)
        };
        result["verifiedCheckoutSource"] = json!({
            "revision":revision,"scope":"selectedPrimaryBodies",
            "maxFiles":MAX_FILES,"maxFileBytes":FILE_BOUND,"coordinates":"indexedDigest"
        });

        // An explicit no-code or structural-map request never reads checkout bytes.
        if tool == "node" && (args["includeCode"] == false || args["symbolsOnly"] == true) {
            if result.get("code").is_some() && !withheld(&result["code"]) {
                result["code"] = omitted("code disabled by request");
            }
            if let Some(nodes) = result["nodes"].as_array_mut() {
                for n in nodes.iter_mut().filter(|n| n["repo"] == repo) {
                    if n.get("code").is_some() && !withheld(&n["code"]) {
                        n["code"] = omitted("code disabled by request");
                    }
                }
            }
            return Ok(());
        }
        if let Some(path) = result["file"].as_str().map(str::to_owned) {
            // File-view (not structural map or protected configuration).
            if tool != "node"
                || result.get("code").is_none()
                || withheld(&result["code"])
                || args["symbolsOnly"] == true
            {
                return Ok(());
            }
            let off = args["offset"].as_u64().unwrap_or(1).max(1);
            let limit = args["limit"].as_u64().unwrap_or(2000).min(2000);
            result["code"] = match checkout_text(&self.transaction, repo, &path, &mut sample)? {
                Ok(text) => matched(crate::numbered_source(&text, off, limit)),
                Err(disposition) => disposition,
            };
            return Ok(());
        }
        let count = match result["nodes"].as_array() {
            Some(nodes) => nodes.len(),
            None => return Ok(()), // a normal missing or ambiguous file result
        };
        // One symbol definition only. Do not fetch bodies for ambiguous symbols.
        if tool == "node"
            && (count != 1 || result["ambiguous"] == true || result["truncated"] == true)
        {
            for node in result["nodes"].as_array_mut().expect("checked node array") {
                if node["repo"] == repo && node.get("code").is_some() && !withheld(&node["code"]) {
                    node["code"] = omitted("ambiguous indexed symbol; select its file");
                }
            }
            return Ok(());
        }

        let budget = if tool == "explore" {
            // Old retained-source observations never become checkout evidence.
            // Recompute only from complete, finally displayed matched bodies.
            let object = result.as_object_mut().expect("query object");
            object.remove("dynamicSites");
            object.remove("adaptiveSpineFiles");
            object.remove("adaptiveSpineSites");
            Some(explore_budget::Budget::for_repo(&self.transaction, repo)?)
        } else {
            None
        };
        // Remove archived primary bodies first, even if they had been retained.
        // Foreign results keep their original archive-only projection.
        let mut eligible = vec![false; count];
        for (i, node) in result["nodes"]
            .as_array_mut()
            .expect("checked node array")
            .iter_mut()
            .enumerate()
        {
            if node["repo"] == repo && node.get("code").is_some() && !withheld(&node["code"]) {
                eligible[i] = true;
                node["code"] = omitted("verified checkout source not displayed");
            }
        }
        let mut used = result["nodes"]
            .as_array()
            .expect("checked node array")
            .iter()
            .map(|n| amount(&n["code"]))
            .sum::<usize>();
        let mut per_file = BTreeMap::<String, usize>::new();
        if budget.is_some() {
            explore_budget::account(result)?;
        }
        for (i, eligible) in eligible.into_iter().enumerate() {
            if !eligible {
                continue;
            }
            let n = &result["nodes"][i];
            let path = n["filePath"]
                .as_str()
                .context("missing indexed file")?
                .to_owned();
            let lang = n["language"].as_str().context("missing indexed language")?;
            if !display_source_allowed(&path, lang) {
                result["nodes"][i]["code"] = json!({"available":false,"withheld":true,"reason":"configuration values withheld"});
                continue;
            }
            let start = usize::try_from(n["startLine"].as_u64().context("missing indexed start")?)?;
            let end = usize::try_from(n["endLine"].as_u64().context("missing indexed end")?)?;
            if start == 0 || end < start {
                result["nodes"][i]["code"] = omitted("invalid indexed span");
                continue;
            }
            let room = budget.map_or(crate::query::SOURCE_BYTES, |b| {
                b.source
                    .saturating_sub(used)
                    .min(
                        b.per_file
                            .saturating_sub(*per_file.get(&path).unwrap_or(&0)),
                    )
                    .min(3200)
            });
            if room <= 16 {
                result["nodes"][i]["code"] = omitted("context source byte budget");
                if budget.is_some() {
                    result["truncated"] = json!(true);
                }
                continue;
            }
            let code = match checkout_text(&self.transaction, repo, &path, &mut sample)? {
                Ok(text) if text.lines().count() >= end => {
                    let sliced = crate::query::slice(Some(&text), start, end - start + 1, room);
                    if amount(&sliced) == 0 {
                        omitted("context source byte budget")
                    } else {
                        matched(sliced)
                    }
                }
                Ok(_) => omitted("invalid indexed span"),
                Err(disposition) => disposition,
            };
            let bytes = amount(&code);
            let clipped = code["byteTruncated"] == true
                || matches!(
                    code["reason"].as_str(),
                    Some(
                        "context source byte budget"
                            | "checkout source attempt limit"
                            | "checkout file exceeds context source limit"
                    )
                );
            result["nodes"][i]["code"] = code;
            if let Some(b) = budget {
                explore_budget::account(result)?;
                if !explore_budget::fits(result, b.total) {
                    result["nodes"][i]["code"] = omitted("context output byte budget");
                    result["truncated"] = json!(true);
                    explore_budget::account(result)?;
                    continue;
                }
            }
            used += bytes;
            *per_file.entry(path).or_default() += bytes;
            if clipped && budget.is_some() {
                result["truncated"] = json!(true);
            }
        }
        if let Some(b) = budget {
            // Adapt only the final authorized checkout bodies; never sample
            // additional files or replace a missing body with archived source.
            // Dynamic hints must observe the post-elision source projection.
            if std::env::var("SPANNERCG_ADAPTIVE_EXPLORE").as_deref() != Ok("0") {
                let query = crate::query::string(args, "query")?.context("missing Explore query")?;
                crate::adaptive_context::adapt(&self.transaction, repo, query, result, b.total)?;
            }
            #[cfg(feature = "syntax-hints")]
            if let Some(inputs) = dynamic {
                let words: Vec<_> = inputs.words.iter().map(String::as_str).collect();
                let items = result["nodes"].as_array().expect("checked node array");
                let sites = crate::dynamic_sites::reports_verified(
                    &self.transaction,
                    repo,
                    &revision,
                    items,
                    &inputs.hits,
                    &words,
                )?;
                append_verified_sites(result, b, sites)?;
            }
            explore_budget::account(result)?;
            ensure!(
                explore_budget::fits(result, b.total),
                "verified checkout metadata exceeds explore output budget; narrow query"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GraphFile, Node, Snapshot, Store};
    use sha2::{Digest, Sha256};

    #[test]
    fn exact_selected_digest_and_no_code_are_independently_enforced() -> Result<()> {
        let text = "fn verifiedRoot() { /* MATCHED */ }\n";
        let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
        let mut store = Store::memory()?;
        store.replace(&Snapshot {
            repo: "r".into(),
            revision: "v1".into(),
            files: vec![GraphFile {
                path: "a.rs".into(),
                language: "rust".into(),
                content_hash: digest.clone(),
                nodes: vec![Node {
                    id: "n".into(),
                    name: "verifiedRoot".into(),
                    qualified_name: "verifiedRoot".into(),
                    kind: "function".into(),
                    file_path: "a.rs".into(),
                    language: "rust".into(),
                    start_line: 1,
                    end_line: 1,
                    ..Default::default()
                }],
                ..Default::default()
            }],
        })?;
        let view = store.read_view()?;
        let a = json!({"file":"a.rs","offset":1,"limit":1});
        let mut out = view.query(Some("r"), "node", &a)?;
        view.project_verified_navigation("r", "node", &a, &mut out, None, |p, h| {
            assert_eq!(p, "a.rs");
            assert_eq!(h, digest);
            Ok(CheckoutSample::Matched(text.into()))
        })?;
        assert_eq!(out["code"]["origin"], "verifiedCheckout");
        assert!(out["code"]["text"].as_str().unwrap().contains("MATCHED"));
        let mut wrong = view.query(Some("r"), "node", &a)?;
        let error = view
            .project_verified_navigation("r", "node", &a, &mut wrong, None, |_, _| {
                Ok(CheckoutSample::Matched(text.replace("MATCHED", "CHANGED")))
            })
            .unwrap_err();
        assert!(error
            .to_string()
            .contains("checkout sample differs from indexed digest"));
        let off = json!({"file":"a.rs","includeCode":false});
        let mut no_code = view.query(Some("r"), "node", &off)?;
        view.project_verified_navigation("r", "node", &off, &mut no_code, None, |_, _| {
            panic!("unrequested source read")
        })?;
        assert_eq!(no_code["code"]["available"], false);
        assert!(no_code["code"].get("text").is_none());
        Ok(())
    }
    #[cfg(feature = "syntax-hints")]
    #[test]
    fn verified_dynamic_sites_reuse_displayed_sample_and_drop_whole_group_at_budget() -> Result<()> {
        let text = concat!(
            "export function routeSave(table: Record<string, (p: unknown) => void>, payload: unknown) {\n",
            "    table['save'](payload);\n",
            "}\n",
            "export function onSave(payload: unknown) { return payload; }\n",
        );
        let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
        let mut store = Store::memory()?;
        store.replace(&Snapshot {
            repo: "r".into(),
            revision: "v1".into(),
            files: vec![GraphFile {
                path: "router.ts".into(),
                language: "typescript".into(),
                content_hash: digest.clone(),
                nodes: [("routeSave", 1, 3, 1), ("onSave", 4, 4, 60)]
                    .into_iter()
                    .map(|(name, start, end, column)| Node {
                        id: name.into(),
                        name: name.into(),
                        qualified_name: name.into(),
                        kind: "function".into(),
                        file_path: "router.ts".into(),
                        language: "typescript".into(),
                        start_line: start,
                        end_line: end,
                        end_column: column,
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
        })?;
        let view = store.read_view()?;
        let a = json!({"query":"routeSave onSave"});
        let mut plain = view.query(Some("r"), "explore", &a)?;
        let mut reads = Vec::new();
        view.project_verified_navigation("r", "explore", &a, &mut plain, None, |p, h| {
            assert_eq!(h, digest);
            reads.push(p.to_owned());
            Ok(CheckoutSample::Matched(text.into()))
        })?;
        assert_eq!(reads, vec!["router.ts"]);
        assert!(plain.get("dynamicSites").is_none());

        let mut inputs = crate::query::DynamicInputs::default();
        let mut actual = view.query_with_dynamic_inputs(Some("r"), "explore", &a, Some(&mut inputs))?;
        let mut matched_reads = Vec::new();
        view.project_verified_navigation("r", "explore", &a, &mut actual, Some(&inputs), |p, h| {
            assert_eq!(h, digest);
            matched_reads.push(p.to_owned());
            Ok(CheckoutSample::Matched(text.into()))
        })?;
        assert_eq!(matched_reads, reads);
        let sites = actual["dynamicSites"].as_array().expect("verified syntax report").clone();
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0]["ownerId"], "routeSave");
        assert_eq!(sites[0]["line"], 2);
        assert_eq!(sites[0]["column"], 4);
        assert_eq!(sites[0]["sourceOrigin"], "verifiedCheckout");
        assert_eq!(sites[0]["revision"], "v1");
        assert_eq!(sites[0]["key"], "save");
        assert_eq!(sites[0]["lexicalSuggestions"][0]["id"], "onSave");
        actual.as_object_mut().unwrap().remove("dynamicSites");
        assert_eq!(actual, plain);

        // Reserve almost all remaining metadata bytes. The exact already
        // observed group must not displace a displayed body to fit.
        let budget = explore_budget::Budget::for_repo(&view.transaction, "r")?;
        let mut tight = plain.clone();
        let size = serde_json::to_vec(&tight)?.len();
        let pad = budget.total.saturating_sub(size + 32);
        tight["extraMetadata"] = json!("x".repeat(pad));
        explore_budget::account(&mut tight)?;
        assert!(explore_budget::fits(&tight, budget.total));
        let body = tight["nodes"].clone();
        append_verified_sites(&mut tight, budget, sites)?;
        assert!(tight.get("dynamicSites").is_none());
        assert_eq!(tight["nodes"], body);
        assert_eq!(tight["truncated"], true);
        assert!(explore_budget::fits(&tight, budget.total));

        let mut drift = view.query_with_dynamic_inputs(Some("r"), "explore", &a, Some(&mut inputs))?;
        view.project_verified_navigation("r", "explore", &a, &mut drift, Some(&inputs), |_, _| {
            Ok(CheckoutSample::Drifted)
        })?;
        assert!(drift.get("dynamicSites").is_none());
        Ok(())
    }

    #[test]
    fn four_distinct_attempts_are_enforced_before_any_extra_source_read() -> Result<()> {
        let text = "fn sample() {}\n";
        let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
        let mut store = Store::memory()?;
        let files = (0..6)
            .map(|i| {
                let path = format!("f{i}.rs");
                let name = format!("sample{i}");
                GraphFile {
                    path: path.clone(),
                    language: "rust".into(),
                    content_hash: digest.clone(),
                    nodes: vec![Node {
                        id: name.clone(),
                        name: name.clone(),
                        qualified_name: name,
                        kind: "function".into(),
                        file_path: path,
                        language: "rust".into(),
                        start_line: 1,
                        end_line: 1,
                        ..Default::default()
                    }],
                    ..Default::default()
                }
            })
            .collect();
        store.replace(&Snapshot {
            repo: "r".into(),
            revision: "v1".into(),
            files,
        })?;
        let view = store.read_view()?;
        // Pure projection fixture assembled from six real indexed node responses
        // (ranking is tested independently; do not make a claim about its order).
        let mut nodes = Vec::new();
        for i in 0..6 {
            let row = view.query(
                Some("r"),
                "node",
                &json!({"symbol":format!("sample{i}"),"includeCode":true}),
            )?;
            nodes.push(row["nodes"][0].clone());
            assert_eq!(nodes[i]["filePath"], format!("f{i}.rs"));
        }
        let mut result = json!({"repo":"r","revision":"v1","nodes":nodes,"edges":[],
            "revisions":{"r":"v1"},"truncated":false,"outputByteBudget":19500,
            "sourceByteBudget":13000,"fileSourceByteBudget":4800});
        let mut reads = Vec::new();
        view.project_verified_navigation(
            "r",
            "explore",
            &json!({"query":"sample"}),
            &mut result,
            None,
            |p, h| {
                assert_eq!(h, digest);
                reads.push(p.to_owned());
                Ok(CheckoutSample::Matched(text.into()))
            },
        )?;
        assert_eq!(reads, vec!["f0.rs", "f1.rs", "f2.rs", "f3.rs"]);
        for (i, n) in result["nodes"].as_array().unwrap().iter().enumerate() {
            if i < 4 {
                assert_eq!(n["code"]["origin"], "verifiedCheckout");
            } else {
                assert_eq!(n["code"]["available"], false);
                assert_eq!(n["code"]["reason"], "checkout source attempt limit");
            }
        }
        assert_eq!(result["truncated"], true);
        assert!(serde_json::to_vec(&result)?.len() <= 19500);
        Ok(())
    }
}
