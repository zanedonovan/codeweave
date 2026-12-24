//! Profile-limited incremental publication. Immutable raw facts and a compact symbol-binding
//! IR replace live reads of unselected code. Never reconstruct source text from graph facts.
mod ordinary;
mod policy;
#[cfg(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64")))]
pub(super) mod file_local;
use super::*;
use anyhow::{ensure, Context};
use cg_core::{GraphFile, Snapshot, Store};
pub(crate) use ordinary::{declared, Unit};
use serde::{Deserialize, Serialize};
use std::fs::File;
#[derive(Deserialize, Serialize)]
pub(crate) struct Evidence {
    version: String,
    health: Health,
    units: Option<BTreeMap<String, Unit>>,
    #[serde(default, rename = "frameworkEvidence")]
    frameworks: Vec<crate::route_candidates::DeclaredFramework>,
}
#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Health {
    eligible: usize,
    attempted: usize,
    pending: usize,
}
impl Health {
    pub(crate) fn measure(
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
        attempted: usize,
    ) -> Result<Self> {
        let eligible: usize = files
            .iter()
            .filter(|f| !covered.contains(f.path.as_str()))
            .map(|f| f.references.len())
            .sum();
        Ok(Self {
            eligible,
            attempted,
            pending: eligible
                .checked_sub(attempted)
                .context("resolver attempted more sites than enrolled")?,
        })
    }
}
pub(crate) fn evidence(
    health: Health,
    units: Option<BTreeMap<String, Unit>>,
    frameworks: Vec<crate::route_candidates::DeclaredFramework>,
) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(Evidence {
        version: DERIVATION.into(),
        health,
        units,
        frameworks,
    })?)
}
pub(crate) use ordinary::analyze;
pub(crate) fn profile(
    dir: &cap_std::fs::Dir,
    fs: &[GraphFile],
    units: &BTreeMap<String, Unit>,
    o: &IndexOptions,
    report: &IndexReport,
) -> bool {
    !o.store_source
        && o.scip.is_empty()
        && o.excludes.is_empty()
        && report.skipped_binary == 0
        && report.skipped_oversized == 0
        && units.len() == fs.len()
        && units.values().all(|u| u.scoped)
        && dir.try_clone().ok().is_some_and(|d| {
            policy::ready(&d.into_std_file(), &units.keys().cloned().collect()).unwrap_or(false)
        })
}
pub(super) fn revision(files: &[GraphFile]) -> String {
    let mut h = Sha256::new();
    for pre in [DERIVATION, "ordinary-relative-esm-v1"] {
        frame(&mut h, pre.as_bytes());
    }
    for f in files {
        frame(
            &mut h,
            cache_key(&f.path, &f.language, &f.content_hash).as_bytes(),
        );
    }
    format!("cg1-ast:{:x}", h.finalize())
}
pub(super) fn derive(
    mut files: Vec<GraphFile>,
    units: &BTreeMap<String, Unit>,
    report: &mut IndexReport,
) -> Result<Option<(Vec<GraphFile>, Health)>> {
    let paths = project_paths::Paths::relative(&files);
    if units.iter().any(|(file, unit)| {
        unit.statics
            .requires_full(file, &paths, |p| units.get(p).map(|u| &u.statics))
    }) {
        return Ok(None);
    }
    let modules = es_modules::Modules(
        units
            .iter()
            .map(|(p, u)| (p.clone(), u.module.clone()))
            .collect(),
    );
    let blocked = units
        .iter()
        .map(|(p, u)| (p.clone(), u.blocked.clone()))
        .collect();
    let local_call_vetoes = units.iter().map(|(p, u)| (p.clone(), u.local_call_vetoes.clone())).collect();
    let covered = BTreeSet::new();
    let (edges, attempted) = resolution::resolve(
        &files,
        &covered,
        &BTreeMap::new(),
        &resolution::GoModules(BTreeMap::new()),
        &BTreeMap::new(),
        &blocked,
        &local_call_vetoes,
        &modules,
        &paths,
        &Default::default(),
        &Default::default(),
        &BTreeSet::new(),
    );
    let mut declared = ordinary::declared(&files, units, &modules, &paths, &covered);
    let health = Health::measure(&files, &covered, attempted)?;
    for (f, mut e) in files.iter_mut().zip(edges) {
        if let Some(unit)=units.get(&f.path){unit.direct.mark(&mut e);}
        e.append(&mut declared.remove(&f.path).unwrap_or_default());
        super::attach_edges(f, e, report);
    }
    Ok(Some((files, health)))
}
/// Guarded adaptation: the saved profile must reproduce the real current full pipeline exactly.
pub(super) fn matches(
    raw: &[(String, GraphFile)],
    units: &BTreeMap<String, Unit>,
    full: &[GraphFile],
) -> Result<bool> {
    Ok(derive(
        raw.iter().map(|(_, f)| f.clone()).collect(),
        units,
        &mut Default::default(),
    )?
    .is_some_and(|(graph, _)| graph == full))
}
/// The exact source analyzer used by both ordinary selected updates and repair.
pub(super) fn ordinary_unit(f: &GraphFile, text: &str) -> Result<Unit> {
    let es = es_modules::Module::from_file(f, text)
        .context(FullScopeRequired("unsupported source module"))?;
    let typed = ts_member_calls::Links::for_file(f, text, &es);
    analyze(f, text, &es, &typed)
        .filter(|u| u.scoped)
        .context(FullScopeRequired("selected file uses syntax outside the ordinary-module proof"))
}
/// Shared canonical ordinary file policy without granting a read.
#[cfg(unix)]
pub(super) fn repair_path(path: &str) -> Result<()> { policy::path(path) }
/// The same descriptor-based origin key used by full index and local read-through.
pub fn checkout_identity(root: &Path, fd: &File) -> Result<String> {
    #[cfg(unix)]
    {
        use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
        let m = fd.metadata()?;
        ensure!(m.is_dir(), "expected checkout directory descriptor");
        let mut h = Sha256::new();
        h.update(b"codeweave/local-root/v1\0");
        h.update(m.dev().to_be_bytes());
        h.update(m.ino().to_be_bytes());
        h.update(root.as_os_str().as_bytes());
        Ok(format!("{:x}", h.finalize()))
    }
    #[cfg(not(unix))]
    {
        let _ = (root, fd);
        anyhow::bail!("verified checkout binding unavailable")
    }
}
/// Lexical admission only. Being a candidate never certifies a checkout, file or snapshot.
pub fn is_scoped_source_path(path: &str) -> bool {
    validate_scoped_source_path(path).is_ok()
}

/// Lexical admission with the exact ordinary profile rejection cause.
/// This performs no filesystem acquisition or writer operation.
pub fn validate_scoped_source_path(path: &str) -> Result<()> {
    policy::path(path)
}
/// This rejection precedes publication: a watcher may safely try a full scan.
#[derive(Debug)]
pub struct FullScopeRequired(&'static str);
impl std::fmt::Display for FullScopeRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "full sync required: {}", self.0)
    }
}
impl std::error::Error for FullScopeRequired {}
/// The caller binds repo and revision with the same checkout handle it passes here.
pub fn sync_paths(
    store: &mut Store,
    root: File,
    checkout_name: &Path,
    repo: &str,
    expected: &str,
    paths: &[String],
) -> Result<IndexReport> {
    sync_paths_impl(store, root, checkout_name, repo, expected, paths, false)
}
/// Automatic watcher admission also samples known unselected source metadata.
/// The caller may fall back on FullScopeRequired, never on an arbitrary I/O error.
pub fn sync_watch_paths(
    store: &mut Store,
    root: File,
    checkout_name: &Path,
    repo: &str,
    expected: &str,
    paths: &[String],
) -> Result<IndexReport> {
    sync_paths_impl(store, root, checkout_name, repo, expected, paths, true)
}
fn sync_paths_impl(
    store: &mut Store,
    root: File,
    checkout_name: &Path,
    repo: &str,
    expected: &str,
    paths: &[String],
    automatic_watch: bool,
) -> Result<IndexReport> {
    ensure!(
        !paths.is_empty() && paths.len() <= 4096,
        "select between one and 4096 paths"
    );
    ensure!(
        crate::resolution::values_enabled(),
        FullScopeRequired("nondefault value-reference policy")
    );
    let mut chosen = BTreeSet::new();
    for p in paths {
        policy::path(p)?;
        chosen.insert(p.clone());
    }
    let key = checkout_identity(checkout_name, &root)?;
    let view = store.read_view()?;
    view.checkout_repo(Some(repo), &key)?;
    ensure!(
        view.snapshot_revision(repo)? == expected,
        "publication conflict: bound revision changed"
    );
    drop(view);
    let provenance = serde_json::json!({"origin":"scopedWorktree","immutable":false,"gitState":"selectedPathsOnly","_localCliRoot":key});
    let proof = store
        .derivation_evidence(repo, expected)?
        .context(FullScopeRequired("no scoped proof"))?;
    ensure!(
        proof["version"].as_str() == Some(DERIVATION),
        "full sync required: stale proof version"
    );
    let proof: Evidence =
        serde_json::from_value(proof).context("full sync required: unsupported scoped proof")?;
    let mut units=proof.units.context(FullScopeRequired("retained source, SCIP, selection policy or language is outside the certified ordinary JS/TS profile"))?;
    let old = store
        .snapshot(repo)?
        .context("full sync required: no snapshot")?;
    ensure!(
        old.revision == expected,
        "publication conflict: bound revision changed"
    );
    ensure!(
        old.files.len() == units.len()
            && old
                .files
                .iter()
                .all(|f| units.contains_key(&f.path) && f.source.is_none()),
        "full sync required: stale proof"
    );
    let observed = units
        .keys()
        .cloned()
        .chain(chosen.iter().cloned())
        .collect::<BTreeSet<_>>();
    if automatic_watch {
        policy::watch_ready(&root, checkout_name, &observed, &chosen)?;
    }
    ensure!(
        policy::ready(&root, &observed)?,
        FullScopeRequired("checkout selection or resolution policy unsupported")
    );
    let mut cache: BTreeMap<_, _> = store.raw_cache(repo)?.into_iter().collect();
    let mut raw = BTreeMap::new();
    for old in &old.files {
        let k = cache_key(&old.path, &old.language, &old.content_hash);
        let f = cache
            .remove(&k)
            .context("full sync required: missing or stale raw facts")?;
        ensure!(
            f.path == old.path && f.content_hash == old.content_hash && f.language == old.language,
            "full sync required: raw identity mismatch"
        );
        raw.insert(f.path.clone(), (k, f));
    }
    let mut report = IndexReport {
        repo: repo.into(),
        ..Default::default()
    };
    for p in &chosen {
        let Some(text) = policy::read(&root, p)? else {
            units.remove(p);
            raw.remove(p);
            continue;
        };
        let lang = cg_extract::detect_language(p, &text)
            .context("full sync required: unknown file language")?;
        let hash = changes::digest(&text);
        let k = cache_key(p, lang, &hash);
        if raw.get(p).is_some_and(|(key, _)| *key == k) {
            continue;
        }
        let mut f = cg_extract::extract(p, &text, lang)
            .with_context(|| format!("failed to extract {p}; snapshot unchanged"))?;
        f.content_hash = hash;
        f.source = None;
        let u = ordinary_unit(&f, &text)?;
        units.insert(p.clone(), u);
        raw.insert(p.clone(), (k, f));
        report.extracted += 1;
    }
    ensure!(
        policy::ready(&root, &observed)?,
        FullScopeRequired("checkout policy changed during reconciliation")
    );
    let raw: Vec<_> = raw.into_values().collect();
    report.reused = raw.len() - report.extracted;
    let (files, health) = derive(
        raw.iter().map(|(_, f)| f.clone()).collect(),
        &units,
        &mut report,
    )?
    .context(FullScopeRequired(
        "scoped edit binds an imported static method",
    ))?;
    report.files = files.len();
    report.source_changes = SourceChanges::published(Some(&old), &files);
    report.source_changes.files_checked = chosen.len();
    report.deleted = report.source_changes.removed.len();
    report.revision = revision(&files);
    if automatic_watch {
        policy::watch_ready(&root, checkout_name, &observed, &chosen)?;
    }
    ensure!(policy::ready(&root, &observed)?, FullScopeRequired("checkout policy changed before publication"));
    if report.revision == expected {
        ensure!(
            store.revision(repo)?.as_deref() == Some(expected),
            "publication conflict: another writer changed the snapshot"
        );
        return Ok(report);
    }
    store.replace_with_evidence(
        &Snapshot {
            repo: repo.into(),
            revision: report.revision.clone(),
            files,
        },
        Some(expected),
        &raw,
        &evidence(health, Some(units), Vec::new())?,
        Some(&provenance),
    )?;
    report.published = true;
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipt_distinguishes_unattempted_from_attempted_and_skips_compiler_owned_sites() {
        let fs = vec![
            GraphFile {
                path: "a".into(),
                references: vec![Default::default(), Default::default()],
                ..Default::default()
            },
            GraphFile {
                path: "b".into(),
                references: vec![Default::default()],
                ..Default::default()
            },
        ];
        let h = Health::measure(&fs, &BTreeSet::from(["b"]), 1).unwrap();
        assert_eq!((h.eligible, h.attempted, h.pending), (2, 1, 1));
        assert!(Health::measure(&fs, &BTreeSet::from(["b"]), 3).is_err());
    }
}
