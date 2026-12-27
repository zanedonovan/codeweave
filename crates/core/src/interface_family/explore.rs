//! Optional ordinary Explore hint from the same exact declaration certificate.
//! Never resolves a call, opens source, or projects the repository-wide graph.
use super::{agrees, compiler_free, family, read_facts, PREFIX};
use crate::{explore_budget, ReadView};
use anyhow::{ensure, Context, Result};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const MIN_CLASSES: u64 = 8;
const MIN_VISIBLE_MEMBERS: usize = 2;
const MAX_NAME_ROWS: usize = 64;
const MAX_FILE_BYTES: usize = 256 * 1024;

impl ReadView<'_> {
    pub(crate) fn append_interface_family(
        &self,
        repo: &str,
        query: &str,
        result: &mut Value,
        limit: usize,
    ) -> Result<()> {
        // Qualification, legacy archives and budget refusal are all optional;
        // never replace the prior ranked response with a partial certificate.
        match self.explore_interface_family(repo, query, result) {
            Ok(Some(report)) => append_if_fits(result, report, limit),
            Err(error)
                if matches!(error.downcast_ref::<rusqlite::Error>(),
                Some(rusqlite::Error::SqliteFailure(e,_)) if e.code==rusqlite::ErrorCode::OperationInterrupted) =>
            {
                return Err(error)
            }
            _ => {}
        }
        Ok(())
    }

    fn explore_interface_family(
        &self,
        repo: &str,
        query: &str,
        result: &Value,
    ) -> Result<Option<Value>> {
        ensure!(query.len() <= 1024, "interface query budget");
        let words: BTreeSet<_> = query.split_whitespace().collect();
        ensure!(words.len() <= 8, "interface query term budget");
        let nodes = result["nodes"].as_array().context("missing ranked nodes")?;
        let visible: BTreeMap<_, _> = nodes
            .iter()
            .filter(|n| n["repo"] == repo)
            .filter_map(|n| Some((n["id"].as_str()?, n)))
            .collect();
        let mut candidates = visible.values().copied().filter(|n| {
            n["kind"] == "method"
                && n["id"].as_str().is_some_and(|id| id.starts_with(PREFIX))
                && n["name"].as_str().is_some_and(|name| words.contains(name))
        });
        let Some(signature) = candidates.next() else {
            return Ok(None);
        };
        ensure!(
            candidates.next().is_none(),
            "competing visible interface signatures"
        );
        let id = signature["id"]
            .as_str()
            .context("missing signature identity")?;
        let name = signature["name"]
            .as_str()
            .context("missing signature name")?;
        let path = signature["filePath"]
            .as_str()
            .context("missing signature file")?;
        ensure!(
            id.len() == PREFIX.len() + 64 && name.len() <= 256 && path.len() <= 4096,
            "interface identity budget"
        );
        // Even an unseen declaration of the exact selected name prevents a
        // unique family choice. Limit indexed rows before inspecting kinds.
        let mut statement = self.transaction.prepare_cached(
            "SELECT id,kind FROM node INDEXED BY node_name_exact WHERE repo=?1 AND name=?2 LIMIT ?3"
        )?;
        let mut rows = statement.query(params![repo, name, MAX_NAME_ROWS + 1])?;
        let mut count = 0;
        let mut found = false;
        while let Some(row) = rows.next()? {
            count += 1;
            ensure!(count <= MAX_NAME_ROWS, "interface name range budget");
            let candidate = row.get_ref(0)?.as_str()?;
            ensure!(
                candidate.len() <= 4096,
                "interface name row identity budget"
            );
            if candidate.starts_with(PREFIX) {
                ensure!(
                    !found && candidate == id && row.get_ref(1)?.as_str()? == "method",
                    "competing indexed interface signatures"
                );
                found = true;
            }
        }
        ensure!(found, "missing held signature");
        let (facts, bytes) = read_facts(self, repo, path, MAX_FILE_BYTES)?;
        ensure!(
            matches!(facts.language.as_str(), "typescript" | "tsx") && compiler_free(&facts),
            "unqualified interface file"
        );
        let graph = self.interface_file_graph(repo, path, &facts)?;
        ensure!(
            result["revision"] == graph.revision && result["repo"] == repo,
            "interface revision mismatch"
        );
        // Refuse a damaged projection, including hidden name competitors and
        // raw structural sites absent from the relational representation.
        ensure!(
            facts
                .nodes
                .iter()
                .all(|n| graph.node(&n.id).is_some_and(|local| agrees(n, local))),
            "interface node projection mismatch"
        );
        let raw = facts
            .edges
            .iter()
            .filter(|e| {
                e.kind == "contains" || (e.kind == "implements" && graph.node(&e.target).is_some())
            })
            .map(|e| {
                (
                    &e.source,
                    &e.target,
                    &e.kind,
                    &e.provenance,
                    e.line,
                    e.column,
                )
            });
        let indexed = graph.edges().iter().map(|e| {
            (
                &e.source,
                &e.target,
                &e.kind,
                &e.provenance,
                e.line,
                e.column,
            )
        });
        let multiset = |items: Vec<_>| {
            let mut counts = BTreeMap::new();
            for item in items {
                *counts.entry(item).or_insert(0usize) += 1;
            }
            counts
        };
        ensure!(
            multiset(raw.collect()) == multiset(indexed.collect()),
            "interface edge inventory mismatch"
        );
        let certified = family(self, &graph, &facts, bytes, id, false)?;
        let owner_id = certified["interface"]["id"]
            .as_str()
            .context("missing family owner")?;
        let owner_name = certified["interface"]["name"]
            .as_str()
            .context("missing family name")?;
        ensure!(
            facts
                .references
                .iter()
                .filter(|r| r.reference_kind == "implements" && r.reference_name == owner_name)
                .all(|r| r
                    .source_file_path
                    .as_deref()
                    .is_none_or(|p| p == facts.path)
                    && graph.incoming(owner_id).any(|e| e.kind == "implements"
                        && e.source == r.from_node_id
                        && e.line == Some(r.line)
                        && e.column == Some(r.column))),
            "unrepresented direct interface reference"
        );
        let count = certified["declaredClassCount"]
            .as_u64()
            .context("missing family count")?;
        ensure!(
            count >= MIN_CLASSES
                && certified["uniqueIndexedDirectMethodCount"] == count
                && certified["ambiguousIndexedMemberCount"] == 0
                && certified["otherMemberCount"] == 0
                && certified["omittedCrossFileSources"] == 0
                && certified["omittedUnqualifiedSources"] == 0,
            "incomplete or small direct declaration family"
        );
        // Only already displayed member identities are sampled; the certified
        // count is a count of held direct declarations, not runtime targets.
        let samples: Vec<_> = certified["samples"]
            .as_array()
            .context("missing family samples")?
            .iter()
            .filter_map(|row| {
                let member = &row["member"];
                let selected = visible.get(member["id"].as_str()?)?;
                (selected["filePath"] == member["filePath"]
                    && selected["qualifiedName"] == member["qualifiedName"]
                    && selected["kind"] == member["kind"])
                    .then(|| {
                        json!({"id":member["id"],"qualifiedName":member["qualifiedName"],
                    "filePath":member["filePath"],"startLine":member["startLine"],
                    "startColumn":member["startColumn"]})
                    })
            })
            .collect();
        ensure!(
            samples.len() >= MIN_VISIBLE_MEMBERS,
            "too few displayed certified members"
        );
        Ok(Some(json!({"repo":repo,"revision":graph.revision,
            "interface":certified["interface"],"signatureId":id,
            "declaredClassCount":count,"uniqueIndexedDirectMethodCount":count,
            "samples":samples,"samplesTruncated":count>samples.len() as u64,
            "runtimeVerified":false,
            "scope":"same-file direct indexed TypeScript implements declarations only",
            "meaning":"Recorded declarations and direct same-name indexed members only; no runtime target, call edge, signature compatibility or complete interface implementation claim."})))
    }
}

fn append_if_fits(result: &mut Value, report: Value, limit: usize) {
    result["interfaceFamily"] = report;
    if !explore_budget::fits(result, limit) {
        result
            .as_object_mut()
            .expect("Explore result")
            .remove("interfaceFamily");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_hint_fit_preserves_every_previous_field() {
        let baseline = json!({"nodes":[{"id":"visible","code":{"available":false}}],
            "edges":[{"from":"a","to":"b"}],"outputByteBudget":19500});
        let report = json!({"runtimeVerified":false,"samples":[{"id":"visible"}]});
        let mut candidate = baseline.clone();
        let size = {
            let mut projected = baseline.clone();
            projected["interfaceFamily"] = report.clone();
            serde_json::to_vec(&projected).unwrap().len()
        };
        append_if_fits(&mut candidate, report.clone(), size - 1);
        assert_eq!(candidate, baseline);
        append_if_fits(&mut candidate, report.clone(), size);
        assert_eq!(
            candidate.as_object_mut().unwrap().remove("interfaceFamily"),
            Some(report)
        );
        assert_eq!(candidate, baseline);
    }
}
