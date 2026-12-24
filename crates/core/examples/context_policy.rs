use anyhow::{bail, Result};
use cg_core::context_rank::{distinctive, project_tokens, Ranking};
use serde::Deserialize;
use std::collections::BTreeSet;
#[derive(Deserialize)]
struct Request {
    op: String,
    #[serde(default)]
    query: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    projects: BTreeSet<String>,
    go: Option<String>,
    package: Option<String>,
    #[cfg(feature = "verification-probes")]
    db: Option<String>,
    #[cfg(feature = "verification-probes")]
    repo: Option<String>,
}
fn main() -> Result<()> {
    let r: Request = serde_json::from_reader(std::io::stdin().lock())?;
    let v = match r.op.as_str() {
        "distinctive" => serde_json::json!(distinctive(&r.query)),
        "path" => serde_json::json!(Ranking::new(&r.query, &r.projects).path_score(&r.path)),
        #[cfg(feature = "verification-probes")]
        "snapshotProjectTokens" => {
            let db = cg_core::Store::open_read_only(
                r.db.as_deref()
                    .ok_or_else(|| anyhow::anyhow!("missing archive"))?,
            )?;
            let tokens = db.read_view()?.project_rank_tokens(
                r.repo
                    .as_deref()
                    .ok_or_else(|| anyhow::anyhow!("missing repo"))?
            )?;
            serde_json::json!(tokens)
        }
        "projectTokens" => serde_json::json!(project_tokens(
            &r.path,
            r.go.as_deref(),
            r.package.as_deref()
        )),
        _ => bail!("unsupported ranking operation"),
    };
    serde_json::to_writer(std::io::stdout().lock(), &v)?;
    Ok(())
}
