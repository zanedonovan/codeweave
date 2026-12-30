//! Build and publish a coherent, repository-scoped code graph in one transaction.
mod c_dispatch_observer;
pub use c_dispatch_observer::{observe_c_dispatch, CDispatchObservation, CDispatchProgress};
mod celery_apps;
mod changes;
mod checkout_identity;
pub use checkout_identity::checkout_identity;
mod corpus;
mod cpp_factory;
pub mod cpp_includes;
mod cpp_links;
mod dispatch_evidence;
mod direct_call_evidence;
mod event_bus;
mod express_publication;
mod django_urls;
mod drupal_routes;
mod erlang_c_links;
mod es_modules;
mod factories;
mod factory_sites;
mod frontend_stores;
mod gin;
mod go_invocations;
mod go_receivers;
mod go_interface_bindings;
mod go_unpack;
mod goframe;
mod grpc_registration;
mod iac_links;
pub mod import_catalog;
mod import_evidence;
mod java_factory;
mod java_parameters;
mod java_wiring;
mod jsx_render;
mod jvm_imports;
mod laravel_events;
mod language_dependencies;
mod lexical;
mod local_rust;
mod lombok_scope;
mod lua_paths;
mod luau_relative;
mod lua_tables;
mod mediatr;
mod member_evidence;
mod native_mobile;
mod nix_lexical;
mod nix_options;
mod nuxt_components;
mod nominal_chains;
mod overlay;
mod pascal_receivers;
mod php_factory;
mod php_include_fallback;
mod pinia;
mod project_paths;
mod project_rank_hints;
mod publication_scan;
mod react_routes;
mod r6_receivers;
mod receivers;
mod redux;
mod registry_links;
mod resolution;
pub mod route_candidates;
mod rust_modules;
mod scala_factory;
mod selective;
#[cfg(unix)]
mod repair_derived;
#[cfg(unix)]
pub use repair_derived::{authorize_derived_repair, reconstruct_derived};
#[cfg(all(target_os="linux",any(target_arch="x86_64",target_arch="aarch64")))]
pub use selective::file_local::{prepare_file_local, PreparedFileLocal};
pub use cg_extract::file_local_language;
pub fn file_local_derivation_version() -> &'static str { DERIVATION }
pub use selective::{is_scoped_source_path, sync_paths, sync_watch_paths, validate_scoped_source_path, FullScopeRequired};
mod sidekiq;
mod spring_events;
mod ts_member_calls;
mod ts_interface_signatures;
mod ts_nominal_receivers;
mod arkts_package;
mod ts_parameter_props;
mod web_routes;
mod wire;
use anyhow::{bail, Context, Result};
use cg_core::{Snapshot, Store};
pub use changes::{source_changes, SourceChanges};
pub use corpus::analysis as corpus_analysis;
pub use corpus::{
    census, repo_id, repo_id_held, scope, validate_project_settings, Census, ProjectPolicy, Scope,
};
pub use overlay::{
    discover_scip_inputs, inspect_scip_documents, parse_scip_descriptor, scip_grouping_digest,
    scip_header, OverlayStats, ScipHeader,
};
pub use php_factory::is_php_include_path_ref;
use prost::Message;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
const DERIVATION: &str = "cg-native-0be8aa4-20261222.134";
#[derive(Default, Debug)]
pub struct IndexOptions {
    pub excludes: Vec<String>,
    pub scip: Vec<PathBuf>,
    pub store_source: bool,
    pub no_scip_guard: bool,
    /// Explicit best-effort full scan; strict atomic extraction remains default.
    pub allow_parse_errors: bool,
}
#[derive(Default, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IndexReport {
    pub repo: String,
    pub revision: String,
    pub published: bool,
    pub files: usize,
    pub extracted: usize,
    pub reused: usize,
    pub deleted: usize,
    pub source_changes: SourceChanges,
    pub skipped_binary: usize,
    pub skipped_unsupported: usize,
    pub skipped_oversized: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication_scan: Option<cg_core::ScanAccounting>,
    /// Files indexed with a bounded parser recovery, never a hidden "full parse".
    pub parse_recovery_files: usize,
    /// Capped deterministic sample; diagnostic bodies and source are not exposed here.
    pub parse_recovery_paths: Vec<String>,
    /// Malformed files omitted entirely from the published graph.
    #[serde(skip_serializing_if = "is_zero")]
    pub parse_failure_files: usize,
    /// Bounded sample of omitted file paths, never source text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parse_failure_paths: Vec<String>,
    pub nodes: usize,
    pub structural_edges: usize,
    pub heuristic_edges: usize,
    pub unresolved_references: usize,
    pub scip: OverlayStats,
    pub warnings: Vec<String>,
}
fn is_zero(v: &usize) -> bool { *v == 0 }
fn frame(h: &mut Sha256, b: &[u8]) {
    h.update((b.len() as u64).to_le_bytes());
    h.update(b);
}
fn cache_key(path: &str, lang: &str, content_hash: &str) -> String {
    let mut h = Sha256::new();
    for v in [DERIVATION, path, lang, content_hash] {
        frame(&mut h, v.as_bytes());
    }
    format!("{:x}", h.finalize())
}
pub fn index(store: &mut Store, root: &Path, repo: &str, o: &IndexOptions) -> Result<IndexReport> {
    index_impl(store, root, None, repo, o, || Ok(None))
}
/// The full scanner uses this already authorized directory, not a reopened checkout name.
pub fn index_held(
    store: &mut Store,
    root: &Path,
    fd: std::fs::File,
    repo: &str,
    o: &IndexOptions,
) -> Result<IndexReport> {
    index_impl(store, root, Some(fd), repo, o, || Ok(None))
}
/// Attach trusted, locally observed provenance at the publication boundary, not
/// in a later write. An error in the observation or SQLite insert aborts publication.
/// The private checkout binding is derived only from a supplied held directory.
pub fn index_with_provenance(
    store: &mut Store,
    root: &Path,
    held: Option<std::fs::File>,
    repo: &str,
    options: &IndexOptions,
    observe: impl FnOnce() -> Result<serde_json::Value>,
) -> Result<IndexReport> {
    index_impl(store, root, held, repo, options, || observe().map(Some))
}
fn index_impl(
    store: &mut Store,
    root: &Path,
    held: Option<std::fs::File>,
    repo: &str,
    o: &IndexOptions,
    observe: impl FnOnce() -> Result<Option<serde_json::Value>>,
) -> Result<IndexReport> {
    let binding = held
        .as_ref()
        .map(|fd| checkout_identity(root, fd))
        .transpose()?;
    let previous = store.snapshot(repo)?;
    if o.scip.is_empty()
        && !o.no_scip_guard
        && previous
            .as_ref()
            .is_some_and(|s| s.revision.starts_with("cg1-scip:"))
    {
        bail!("previous snapshot has SCIP; supply --scip or explicitly --no-scip-guard; unchanged")
    }
    let mut corpus = match held {
        Some(fd) => corpus::scan_pinned_certified(root, cap_std::fs::Dir::from_std_file(fd), &o.excludes)?,
        None => corpus::scan_certified(root, &o.excludes)?,
    };
    let rank = project_rank_hints::Capture::new(&corpus.dir, corpus.rank_stamps, corpus.rank_admitted)?;
    let paths = corpus.files.iter().map(|f| f.path.as_str()).collect();
    let (docs, outside) = overlay::align(overlay::load(&o.scip)?, &paths)?;
    if !o.scip.is_empty() && docs.is_empty() {
        bail!("SCIP artifacts match no indexed files; snapshot unchanged");
    }
    if !o.no_scip_guard {
        let retained: BTreeSet<_> = corpus.files.iter().map(|f| f.path.as_str()).collect();
        let lost = previous
            .iter()
            .flat_map(|s| &s.files)
            .filter(|f| {
                retained.contains(f.path.as_str())
                    && !docs.contains_key(&f.path)
                    && f.nodes
                        .iter()
                        .any(|n| n.kind == "file" && n.metadata.get("scipDocumentHash").is_some())
            })
            .count();
        if lost != 0 {
            bail!("{lost} previously SCIP-covered source files have no matching document in the new artifacts; pass complete --scip inputs or explicitly --no-scip-guard; unchanged")
        }
    }
    let mut cache: BTreeMap<_, _> = store.raw_cache(repo)?.into_iter().collect();
    let mut report = IndexReport {
        repo: repo.into(),
        skipped_unsupported: corpus.report.skipped_unsupported,
        skipped_oversized: corpus.report.skipped_oversized,
        warnings: corpus.report.warnings,
        ..Default::default()
    };
    let mut raw = vec![];
    let mut files = vec![];
    let mut interface_declarations = BTreeMap::new();
    let values_enabled = corpus.value_references && resolution::values_enabled();
    let mut hasher = Sha256::new();
    frame(&mut hasher, &[values_enabled as u8]);
    frame(&mut hasher, DERIVATION.as_bytes());
    frame(&mut hasher, &[o.store_source as u8]);
    let mut iac_attrs = iac_links::Attrs::default();
    let mut es_modules = es_modules::Modules::default();
    let mut ordinary = BTreeMap::new();
    let mut local_links = BTreeMap::new();
    let mut lang_deps = language_dependencies::Dependencies::default();
    let mut lua_layouts = lua_paths::Layouts::default();
    let mut shadowed = BTreeMap::new();
    let mut local_call_vetoes: BTreeMap<String, BTreeMap<usize, Option<String>>> = BTreeMap::new();
    let mut receiver_hints = BTreeMap::new();
    let mut redux = redux::Bridge::default();
    let mut jsx_render = jsx_render::Bridge::default();
    let mut react_routes = react_routes::Bridge::default();
    let mut express_sources = BTreeMap::new();
    let mut express_typescript_used = false;
    let express_ts_configs = (rank.express_mode().is_some()
        && corpus.files.iter().any(|e| e.language == "typescript" && e.express_stamp.is_some()))
        .then(|| express_publication::typescript_configs(&corpus.dir))
        .flatten();
    let mut nest_mounts = route_candidates::NestMounts::default();
    let mut swift_wrappers = route_candidates::SwiftWrappers::default();
    let mut kit_pages = route_candidates::KitPages::default();
    let mut razor_types = mediatr::razor::Pages::default();
    let mut pinia = pinia::Bridge::default();
    let mut registry_links = registry_links::Bridge::default();
    let mut erlang_c = erlang_c_links::Bridge::default();
    let mut sidekiq = sidekiq::Bridge::default();
    let mut nix_options = nix_options::Bridge::default();
    let mut frameworks = goframe::Bridge::default();
    let mut grpc_registration = grpc_registration::Bridge::default();
    let mut scala_factory = scala_factory::Bridge::default();
    let mut php_factory = php_factory::Bridge::default();
    let mut go_receivers = go_receivers::Bridge::default();
    let mut go_interface_bindings = go_interface_bindings::Bridge::default();
    let mut go_unpack = go_unpack::Bridge::default();
    let mut nominal_chains = nominal_chains::Bridge::default();
    let mut r6_receivers = r6_receivers::Bridge::default();
    let mut factories = factories::Groups::default();
    let django_urls_present = corpus
        .files
        .iter()
        .any(|e| e.path.rsplit('/').next() == Some("urls.py"));
    let mut django_urls = django_urls::Bridge::default();
    let mut spring_events = spring_events::Bridge::default();
    let mut jvm_imports = jvm_imports::Bridge::default();
    let mut drupal = drupal_routes::Bridge::default();
    let mut laravel_events = laravel_events::Bridge::default();
    let mut mediatr = mediatr::Bridge::default();
    let mut import_evidence = import_evidence::Bridge::default();
    if let Some(capture) = &corpus.python_manifest {
        import_evidence.declared_python_root(&capture.manifest);
    }
    let mut frontend_stores = frontend_stores::Bridge::default();
    let mut celery_apps = celery_apps::Apps::default();
    let mut cpp_factory = cpp_factory::Bridge::default();
    let mut cpp_links = cpp_links::Bridge::default();
    let mut rust_modules = rust_modules::Bridge::new(
        &corpus.dir,
        corpus.files.iter().any(|e| e.language == "rust" && e.path == "src/lib.rs"),
    );
    let mut dispatch = dispatch_evidence::Bridge::default();
    let mut event_bus = event_bus::Bridge::default();
    let mut direct_calls = BTreeMap::<String,direct_call_evidence::Sites>::new();
    let mut gin = gin::Bridge::default();
    let mut ts_member_calls = ts_member_calls::Links::default();
    let mut ts_nominal = ts_nominal_receivers::Bridge::default();
    let mut ts_parameter_props = ts_parameter_props::Links::default();
    let mut arkts_package = arkts_package::Bridge::default();
    let mut arkui_captures = BTreeMap::new();
    let mut arkui_capture_overflow = false;
    let has_arkts = corpus.files.iter().any(|e| e.language == "arkts");
    let mut java_wiring = java_wiring::Bridge::default();
    let mut compiler_java = overlay::java_dispatch::Catalog::default();
    let has_java_scip = docs.keys().any(|p| p.ends_with(".java"));
    let mut java_factory = java_factory::Bridge::default();
    let mut java_parameters = java_parameters::Bridge::default();
    let mut native_mobile = native_mobile::Bridge::default();
    let mut go_packages = BTreeMap::<String, String>::new();
    let mut csharp_authority = corpus.csharp_authority;
    let csharp_admitted: BTreeSet<_> = corpus.files
        .iter()
        .filter(|e| e.language == "csharp")
        .map(|e| e.path.clone())
        .collect();
    let mut razor_authority = corpus.razor_authority;
    let mut cfml_authority = corpus.cfml_authority;
    let razor_admitted: BTreeSet<_> = corpus.files.iter().filter(|e| e.language == "razor").map(|e| e.path.clone()).collect();
    let mixed_razor_enabled = razor_authority.enabled() && razor_admitted.len() <= corpus::MAX_RAZOR_SOURCES
        && csharp_admitted.len() <= 4096;
    for entry in corpus.files {
        let path = entry.path;
        // Observe the admitted name before the existing TypeScript held read.
        // Its certified bytes can serve both consumers, without a second body read.
        use corpus::held_names::{self, Kind};
        let express_admission = entry.express_stamp.filter(|stamp| {
            rank.express_mode().is_some()
                && !docs.contains_key(&path)
                && (entry.language != "typescript" || express_ts_configs.is_some())
                && held_names::observe(&corpus.dir, &path, Kind::Express).eq(stamp)
        });
        let certified_ts = (entry.language == "typescript").then(|| ts_nominal_receivers::Bridge::read(&corpus.dir, &path)).flatten();
        let certified_express = if certified_ts.is_none() {
            express_admission
                .as_ref()
                .and_then(|stamp| held_names::read_express(&corpus.dir, &path, stamp))
        } else {
            None
        };
        let express_stamp = express_admission.filter(|stamp| {
            (certified_ts.as_ref().is_some_and(|(_, actual)| actual.matches_express(stamp))
                || certified_express.is_some())
                && held_names::observe(&corpus.dir, &path, Kind::Express).eq(stamp)
        });
        let certified_rust = (entry.language == "rust").then(|| rust_modules::Bridge::read(&corpus.dir, &path)).flatten();
        let certified_csharp = (entry.language == "csharp")
            .then(|| csharp_authority.read(&corpus.dir, &path)).flatten();
        let certified_razor = (mixed_razor_enabled && entry.language == "razor")
            .then(|| razor_authority.read_source(&corpus.dir, &path)).flatten();
        let mixed_razor_source = certified_razor.is_some();
        let certified_cfml = (entry.language == "cfml").then(|| cfml_authority.read(&corpus.dir, &path)).flatten();
        let certified_arkui = (entry.language == "arkts" && arkts_package::route_source(&path)
            && !docs.contains_key(&path) && !arkui_capture_overflow)
            .then(|| held_names::read(&corpus.dir, &path, Kind::ArkuiSource)).flatten();
        let certified_python = corpus.python_manifest.as_ref().and_then(|capture| capture.read(&corpus.dir, &path));
        let declared_python_source = certified_python.is_some();
        let certified_swift = entry.swift_stamp.as_ref()
            .and_then(|stamp| held_names::read_swift(&corpus.dir, &path, stamp));
        let swift_stamp = entry.swift_stamp.filter(|_| certified_swift.is_some());
        let (bytes, ts_stamp, rust_stamp, arkui_stamp) = match (
            certified_ts,
            certified_rust,
            certified_csharp,
            certified_express,
            certified_arkui,
            certified_python,
            certified_razor,
            certified_cfml,
        ) {
            (Some((bytes, stamp)), _, _, _, _, _, _, _) => (bytes, Some(stamp), None, None),
            (_, Some((bytes, stamp)), _, _, _, _, _, _) => (bytes, None, Some(stamp), None),
            (_, _, Some(bytes), _, _, _, _, _) | (_, _, _, Some(bytes), _, _, _, _) | (_, _, _, _, _, Some(bytes), _, _) | (_, _, _, _, _, _, Some(bytes), _) | (_, _, _, _, _, _, _, Some(bytes)) => (bytes, None, None, None),
            (_, _, _, _, Some((bytes, stamp)), _, _, _) => (bytes, None, None, Some(stamp)),
            _ => (
                match certified_swift {
                    Some(bytes) => bytes,
                    None => corpus::read(&corpus.dir, Path::new(&path), corpus::SOURCE_LIMIT)?,
                },
                None,
                None,
                None,
            ),
        };
        let Some(text) = changes::accepted_text(bytes) else {
            if entry.language == "java" { spring_events.invalidate_payload_types(); java_factory.omit(Path::new(&path)); }
            report.skipped_binary += 1;
            continue;
        };
        let lang = entry.language;
        let hash = changes::digest(&text);
        let key = cache_key(&path, &lang, &hash);
        frame(&mut hasher, key.as_bytes());
        let mut graph = if let Some(cached) = cache.remove(&key) {
            report.reused += 1;
            cached
        } else {
            let mut g = match cg_extract::extract(&path, &text, &lang) {
                Ok(graph) => graph,
                Err(error) if o.allow_parse_errors && error.is_rejected_parse_tree() && !docs.contains_key(&path) => {
                    // The held source digest was already framed. Bind the actual
                    // omission to the revision, never cache or resolve this file.
                    frame(&mut hasher, b"omitted-rejected-parse-tree");
                    report.parse_failure_files += 1;
                    if report.parse_failure_paths.len() < 16 {
                        report.parse_failure_paths.push(path.chars().take(512).collect());
                    }
                    // Existing complete-scope C#/Razor certificates must see
                    // the parse omission just like other admitted-source gaps.
                    if lang == "csharp" { corpus.csharp_omissions.record(Path::new(&path), false); }
                    if lang == "razor" { corpus.razor_omissions.record(Path::new(&path), false); }
                    if lang == "java" { spring_events.invalidate_payload_types(); java_factory.omit(Path::new(&path)); }
                    continue;
                }
                Err(error) => return Err(error).with_context(|| format!("extract {path} (snapshot unchanged on error)")),
            };
            g.content_hash = hash;
            g.source = None;
            report.extracted += 1;
            g
        };
        if graph.diagnostics.iter().any(|d| {
            serde_json::from_str::<serde_json::Value>(d)
                .ok()
                .is_some_and(|v| v["code"] == "parse_recovery" && v["partial"] == true)
        }) {
            if lang == "java" { java_factory.omit(Path::new(&path)); }
            report.parse_recovery_files += 1;
            if report.parse_recovery_paths.len() < 16 {
                report
                    .parse_recovery_paths
                    .push(path.chars().take(512).collect());
            }
        }
        // Keep canonical source declarations in the extraction cache, but
        // quarantine their graph rows before *all* resolver and SCIP inputs.
        let raw_declarations = ts_interface_signatures::present(&graph).then(|| graph.clone());
        if let Some(declarations) = ts_interface_signatures::Declarations::detach(&mut graph)? {
            if !docs.contains_key(&path) {
                interface_declarations.insert(path.clone(), declarations);
            }
        }
        import_evidence.scan_with_declared_source(&graph, &text, declared_python_source);
        razor_types.scan(&graph, &text, mixed_razor_source);
        if lang == "terraform" && !docs.contains_key(&path) {
            iac_attrs.add(&path, &text);
        }
        if let Some(es) = es_modules::Module::from_file(&graph, &text) {
            ts_nominal.scan(&graph, &text, &es, ts_stamp);
            let typed = ts_member_calls::Links::for_file(&graph, &text, &es);
            let direct = if let Some(unit) = selective::analyze(&graph, &text, &es, &typed) {
                let direct=unit.direct.clone();
                ordinary.insert(path.clone(), unit);
                direct
            } else { direct_call_evidence::Sites::parse(&graph,&text) };
            direct_calls.insert(path.clone(),direct);
            event_bus.scan(&graph,&text,&es);
            ts_member_calls.merge(typed);
            frontend_stores.scan(&graph, &text, &es);
            jsx_render.scan(&graph, &text, &es);
            react_routes.scan(&graph, &text, &es);
            nest_mounts.scan(&graph, &text, &es);
            redux.scan(&graph, &text, &es);
            pinia.scan(&graph, &text, &es);
            es_modules.0.insert(path.clone(), es);
        }
        if lang == "kotlin" && !docs.contains_key(&path) {
            receiver_hints.insert(path.clone(), receivers::kotlin(&text, &graph.references));
        }
        if lang == "go" {
            if let Some(pkg) = resolution::go_package(&text) {
                go_packages.insert(path.clone(), pkg.into());
            }
        }
        if matches!(lang.as_str(), "rust" | "go") {
            let mut parser = tree_sitter::Parser::new();
            if let Some(tree) = cg_kernel::grammar_for(&lang)
                .and_then(|g| parser.set_language(&g).ok())
                .and_then(|_| parser.parse(&text, None))
                .filter(|tree| !tree.root_node().has_error())
            {
                let pkg = go_packages.get(&path).map(String::as_str);
                if lang == "rust" {
                    rust_modules.scan(&graph, &text, tree.root_node(), rust_stamp);
                    if !docs.contains_key(&path) {
                        let edges = local_rust::edges(&graph, &text, tree.root_node());
                        if !edges.is_empty() {
                            local_links
                                .entry(path.clone())
                                .or_insert_with(Vec::new)
                                .extend(edges)
                        }
                    }
                }
                factories.add(&graph, &text, pkg, tree.root_node());
                if let Some(pkg) = pkg {
                    go_receivers.scan(&graph, &text, tree.root_node(), pkg);
                    go_interface_bindings.scan(&graph, &text, tree.root_node(), pkg);
                    go_unpack.scan(&graph, &text, tree.root_node(), pkg);
                    frameworks.scan(&graph, &text, tree.root_node(), pkg);
                    gin.scan(&graph, &text, tree.root_node(), pkg);
                    grpc_registration.scan(&graph, &text, tree.root_node(), pkg);
                }
            }
        }
        if django_urls_present {
            django_urls.scan(&graph, &text);
        }
        spring_events.scan(&graph, &text);
        if lang == "scala" {
            scala_factory.scan(&graph, &text);
        }
        if lang == "php" {
            php_factory.scan(&graph, &text);
        }
        if matches!(lang.as_str(), "csharp" | "swift" | "dart" | "ruby") {
            nominal_chains.scan(&graph, &text);
        }
        if lang == "r" {
            r6_receivers.scan(&graph, &text);
        }
        if lang == "java" {
            java_factory.scan(&graph, &text);
            java_parameters.scan(&graph, &text);
        }
        jvm_imports.scan(&graph, &text);
        dispatch.scan(&graph, &text);
        cpp_factory.scan(&graph, &text);
        cpp_links.scan(&graph, &text);
        ts_parameter_props.scan(&graph, &text);
        if has_arkts {
            if let Some(stamp) = arkui_stamp {
                if arkui_captures.len() >= arkts_package::MAX_ROUTE_CAPTURES {
                    arkui_captures.clear();
                    arkui_capture_overflow = true;
                } else {
                    arkui_captures.insert(path.clone(), stamp);
                }
            }
            let arkts_vetoes = arkts_package.scan(&graph, &text);
            if !arkts_vetoes.is_empty() {
                local_call_vetoes
                    .entry(path.clone())
                    .or_default()
                    .extend(arkts_vetoes.into_iter().map(|ix| (ix, None)));
            }
        }

        java_wiring.scan(&graph, &text);
        if has_java_scip && lang == "java" {
            compiler_java.scan(&graph, &text);
        }
        native_mobile.scan(&graph, &text);
        drupal.scan(&graph, &text);
        laravel_events.scan(&graph, &text);
        registry_links.scan(&graph, &text);
        match lang.as_str() {
            "c" | "cpp" | "erlang" => erlang_c.scan(&graph, &text),
            "ruby" => sidekiq.scan(&graph, &text),
            "csharp" => mediatr.scan(&graph, &text),
            "nix" => nix_options.scan(&graph, &text),
            _ => (),
        }
        raw.push((key, raw_declarations.unwrap_or_else(|| graph.clone())));
        if !docs.contains_key(&path) {
            if let (Some(stamp), Some(mode)) = (express_stamp, rank.express_mode()) {
                if let Some(edges) =
                    express_publication::publish(&mut graph, &text, mode, &mut hasher)?
                {
                    express_sources.insert(path.clone(), stamp);
                    express_typescript_used |= lang == "typescript";
                    local_links.entry(path.clone()).or_default().extend(edges);
                }
            }
        }
        if !values_enabled {
            graph.edges.retain(|e| e.metadata["valueRef"] != true);
        }
        if !docs.contains_key(&path) {
            let mut edges = lua_tables::edges(&graph, &text);
            edges.extend(pascal_receivers::edges(&graph, &text));
            if values_enabled {
                edges.extend(resolution::pascal_constant_reads(&graph, &text));
            }
            edges.extend(nix_lexical::edges(&graph, &text));
            edges.extend(web_routes::extract(&mut graph, &text, &mut celery_apps));
            edges.extend(route_candidates::local_bindings(&mut graph, &text));
            if !edges.is_empty() {
                local_links
                    .entry(path.clone())
                    .or_insert_with(Vec::new)
                    .extend(edges);
            }
        }
        if !docs.contains_key(&path) {
            let mut local = lexical::local_calls::vetoes(&graph, &text);
            if lang == "java" {
                local.extend(java_wiring.managed_static_refs(&path).map(|i| (i, None)));
            }
            if !local.is_empty() {
                local_call_vetoes.entry(path.clone()).or_default().extend(local);
            }
            let mut vetoes = lexical::blocked(&lang, &text, &graph.references);
            if lang == "csharp" {
                vetoes.extend(mediatr.managed_slots(&path));
            }
            if !vetoes.is_empty() {
                shadowed.insert(path.clone(), vetoes);
            }
        }
        lang_deps.scan(&graph, &text);
        if lang == "lua" && !docs.contains_key(&path) {
            lua_layouts.scan(&graph, &text);
        }
        if matches!(lang.as_str(), "svelte" | "typescript" | "javascript") {
            kit_pages.scan(&graph, &text);
        }
        if lang == "swift" {
            swift_wrappers.scan(&graph, &text, swift_stamp);
        }
        if o.store_source || docs.contains_key(&path) {
            graph.source = Some(text);
        }
        files.push(graph);
    }
    anyhow::ensure!(!files.is_empty() || report.parse_failure_files == 0, "all available sources failed to parse; snapshot unchanged");
    let mut vetoed_lombok = lombok_scope::filter(&corpus.dir, &mut files)?;
    if !vetoed_lombok.is_empty() {
        frame(&mut hasher, b"nondefault-lombok-scope");
        frame(&mut hasher, &serde_json::to_vec(&vetoed_lombok)?);
    }
    let indexed: BTreeSet<_> = files.iter().map(|f| f.path.as_str()).collect();
    if docs.keys().any(|p| !indexed.contains(p.as_str())) {
        bail!("SCIP covers a file we could not read as UTF-8 source; snapshot unchanged");
    }
    report.source_changes = SourceChanges::published(previous.as_ref(), &files);
    report.deleted = report.source_changes.removed.len();
    let java_scopes = java_wiring.scopes(&corpus.dir)?;
    frame(&mut hasher, &serde_json::to_vec(&java_scopes)?);
    frame(
        &mut hasher,
        &serde_json::to_vec(&native_mobile.project_scopes(&corpus.dir)?)?,
    );
    frame(
        &mut hasher,
        &serde_json::to_vec(rust_modules.manifests(&corpus.dir)?)?,
    );
    let aux_digest = erlang_c.load_aux(&corpus.dir, &corpus.aux_paths)?;
    if !aux_digest.is_empty() {
        frame(&mut hasher, b"c-aux");
        frame(&mut hasher, &aux_digest);
    }
    frame(&mut hasher, &drupal.manifests(&corpus.dir)?);
    frame(&mut hasher, &laravel_events.read_manifests(&corpus.dir)?);
    let php_scopes = php_factory.property_scopes(&corpus.dir)?;
    if !php_scopes.is_empty() {
        frame(&mut hasher, &serde_json::to_vec(php_scopes)?);
    }
    frame(&mut hasher, &scala_factory.dialect(&corpus.dir)?);
    frame(
        &mut hasher,
        &serde_json::to_vec(&nest_mounts.scopes(&corpus.dir)?)?,
    );
    let zustand_scopes = frontend_stores.zustand_scopes(&corpus.dir)?;
    if !zustand_scopes.is_empty() {
        frame(&mut hasher, b"zustand-local-scopes");
        frame(&mut hasher, &serde_json::to_vec(&zustand_scopes)?);
    }
    let astro_pages = route_candidates::AstroPages::load(&corpus.dir, &files)?;
    frame(&mut hasher, &serde_json::to_vec(&astro_pages)?);
    let framework_evidence = route_candidates::declared_frameworks(&corpus.dir, &files)?;
    frame(&mut hasher, &serde_json::to_vec(&framework_evidence)?);
    let header_proof = import_evidence.prepare_headers(&corpus.dir, &std::path::absolute(root)?);
    if !header_proof.is_empty() {
        frame(&mut hasher, &serde_json::to_vec(&header_proof)?);
        frame(&mut hasher, &serde_json::to_vec(import_evidence.visible_headers())?);
    }
    let covered: BTreeSet<_> = docs.keys().map(String::as_str).collect();
    let mut declared_python_links = BTreeMap::<String, Vec<_>>::new();
    for link in import_evidence.declared_python_links(&files, &covered) {
        declared_python_links.entry(link.source_path.clone()).or_default().push(link);
    }
    let mut razor_links = razor_types.links(&corpus.dir, &files, &covered, &mediatr,
        &csharp_admitted, &corpus.csharp_omissions, &corpus.razor_omissions, &csharp_authority,
        &razor_admitted, &razor_authority)?;
    if !razor_links.edges.is_empty() {
        frame(&mut hasher, b"razor-field-type");
        frame(&mut hasher, &serde_json::to_vec(&razor_links.edges)?);
        for (path, links) in std::mem::take(&mut razor_links.edges) { local_links.entry(path).or_default().extend(links); }
    }
    let nuxt_links = nuxt_components::prepare(&corpus.dir, &files, &covered, &es_modules);
    let mut nuxt_selected = nuxt_links.clone();
    let php_fallback = php_include_fallback::prepare(&corpus.dir, &files, &covered);
    let mut php_fallback_selected = php_fallback.links.clone();
    let kit_links = kit_pages.links(&corpus.dir, &files, &covered)?;
    if !kit_links.is_empty() {
        frame(&mut hasher, b"sveltekit-data");
        frame(&mut hasher, &serde_json::to_vec(&kit_links)?);
        for (path, edges) in kit_links {
            local_links.entry(path).or_default().extend(edges);
        }
    }
    let mut swift_proof = swift_wrappers.links(&corpus.dir, &covered)?;
    if !swift_proof.edges.is_empty() {
        frame(&mut hasher, b"swiftpm-wrappers");
        frame(&mut hasher, &serde_json::to_vec(&swift_proof.edges)?);
        for (path, edges) in std::mem::take(&mut swift_proof.edges) {
            local_links.entry(path).or_default().extend(edges);
        }
    }
    let lua_proof = lua_layouts.finish(root, &corpus.dir, &files, &covered);
    if !lua_proof.is_empty() {
        frame(&mut hasher, b"lua-checkout-pattern");
        frame(&mut hasher, &serde_json::to_vec(&lua_proof)?);
        for (p, es) in lua_proof {
            local_links.entry(p).or_default().extend(es);
        }
    }
    let luau_relative = luau_relative::prepare(&corpus.dir, &files, &covered);
    if !luau_relative.links.is_empty() {
        frame(&mut hasher, b"luau-relative-source-module");
        frame(&mut hasher, &serde_json::to_vec(&luau_relative.links)?);
        for (path, links) in &luau_relative.links {
            local_links.entry(path.clone()).or_default().extend(links.iter().cloned());
        }
    }
    let js_paths = project_paths::Paths::load(&corpus.dir, &files)?;
    frame(&mut hasher, &serde_json::to_vec(&js_paths)?); // config-only edits must republish
    let modules = resolution::GoModules::load(&corpus.dir, &files)?;
    frame(
        &mut hasher,
        &serde_json::to_vec(&grpc_registration.project_scopes(&corpus.dir, &modules)?)?,
    );
    for (k, v) in &modules.0 {
        frame(&mut hasher, k.as_bytes());
        frame(&mut hasher, v.as_bytes());
    }
    for d in docs.values() {
        frame(&mut hasher, &d.encode_to_vec());
    }
    let flavor = if docs.is_empty() { "ast" } else { "scip" };
    frame(
        &mut hasher,
        &serde_json::to_vec(&mediatr.project_scopes(&corpus.dir)?)?,
    );
    let qualified_slots =
        mediatr.qualified_type_slots(&csharp_admitted, &corpus.csharp_omissions, &csharp_authority, &covered);
    let qualified_scope_fence = mediatr.qualified_scope_fence(&qualified_slots);
    if !qualified_slots.is_empty() {
        // A metadata-only omission or marker change can retract this certificate
        // while all admitted source bytes are unchanged. Frame the actual plan.
        frame(&mut hasher, b"csharp-qualified-type-slots-v1");
        frame(&mut hasher, &serde_json::to_vec(&qualified_slots)?);
        for (path, slots) in qualified_slots {
            local_links.entry(path).or_default().extend(slots);
        }
    }
    let mut extension_calls =
        mediatr.extension_calls(&csharp_admitted, &corpus.csharp_omissions, &csharp_authority, &covered);
    let extension_scope_fence = mediatr.qualified_scope_fence(&extension_calls);
    let mut arkui_routes = arkts_package.prepare_routes(&corpus.dir, &arkui_captures, &files, &covered);
    let arkui_routes_used = !arkui_routes.edges.is_empty();
    if arkui_routes_used {
        // Metadata-only provider/layout exclusions can retract the source hint
        // without changing any admitted source bytes. Frame the actual plan.
        frame(&mut hasher, b"arkui-page-source-v1");
        frame(&mut hasher, &serde_json::to_vec(&arkui_routes.edges)?);
        for (path, routes) in std::mem::take(&mut arkui_routes.edges) {
            local_links.entry(path).or_default().extend(routes);
        }
    }
    rank.frame(&mut hasher);

    report.files = files.len();
    report.scip = overlay::apply(&mut files, &docs, previous.as_ref(), outside)?;
    for (path, edges) in compiler_java.links(&files, &docs, java_scopes.0, java_scopes.1) {
        local_links.entry(path).or_default().extend(edges);
    }
    for f in &mut files {
        if !o.store_source {
            f.source = None
        }
    }
    resolution::go_owners(&mut files, &go_packages);
    let mut go_cross_receivers = go_receivers.prepare_cross(&corpus.dir, &files, &covered);

    astro_pages.apply(&mut files, &covered, &es_modules);
    nest_mounts.apply(&mut files, &covered, &es_modules, &js_paths);
    rust_modules.annotate_declarations(&covered, &mut files);
    let declared = selective::declared(&files, &ordinary, &es_modules, &js_paths, &covered);
    let mut ts_nominal = ts_nominal.prepare(&corpus.dir, &files, &covered, &es_modules, &declared, &local_links)?;
    celery_apps.apply(&mut files, &covered);
    let renders = jsx_render.apply(&covered, &es_modules, &js_paths);
    for (path, indices) in frontend_stores.managed_zustand(&es_modules, &js_paths) {
        if !covered.contains(path.as_str()) {
            local_call_vetoes.entry(path).or_default().extend(indices.into_iter().map(|i| (i, None)));
        }
    }
    for (p, mut edges) in frameworks
        .apply(&mut files, &modules, &covered)
        .into_iter()
        .chain(declared)
        .chain(sidekiq.apply(&covered))
        .chain(nix_options.apply(&covered))
        .chain(erlang_c.apply(&covered))
        .chain(registry_links.apply(&covered))
        .chain(redux.apply(&covered, &es_modules, &js_paths))
        .chain(react_routes.apply(&mut files, &covered, &es_modules, &js_paths, renders))
        .chain(django_urls.apply(&mut files, &covered))
        .chain(spring_events.apply(&mut files, &covered, &corpus.java_omissions, java_scopes))
        .chain(jvm_imports.apply(&covered))
        .chain(rust_modules.apply(&covered))
        .chain(dispatch.apply(&covered))
        .chain(ts_member_calls.apply(&covered, &es_modules, &js_paths))
        .chain(ts_parameter_props.apply(&files, &covered, &es_modules, &js_paths))
        .chain(arkts_package.apply(&covered, &es_modules, &js_paths))
        .chain(cpp_links.apply(&covered, import_evidence.visible_headers()))
        .chain(cpp_factory.apply(&covered))
        .chain(gin.apply(&mut files, &modules, &covered))
        .chain(grpc_registration.apply(&modules, &covered))
        .chain(java_wiring.apply(&mut files, &covered, values_enabled))
        .chain(java_factory.apply(&covered, &corpus.java_omissions))
        .chain(go_unpack.apply(&covered))
        .chain(go_receivers.apply(&covered))
        .chain(go_interface_bindings.apply(&modules, &covered))
        .chain(scala_factory.apply(&covered))
        .chain(php_factory.apply(&covered, values_enabled))
        .chain(nominal_chains.apply(&covered))
        .chain(r6_receivers.apply(&covered))
        .chain(native_mobile.apply(&mut files, &covered, &es_modules, &js_paths))
        .chain(drupal.apply(&covered))
        .chain(laravel_events.apply(&covered))
        .chain(mediatr.apply(&covered))
        .chain(import_evidence.apply(&covered, values_enabled))
        .chain(lang_deps.apply(&files, &covered))
        .chain(frontend_stores.apply(&mut files, &covered, &es_modules, &js_paths))
        .chain(event_bus.apply(&files,&covered,&es_modules,&js_paths))
        .chain(pinia.apply(&mut files, &covered, &es_modules, &js_paths))
    {
        local_links.entry(p).or_default().append(&mut edges);
    }
    // Metadata-only source omissions can retract the sibling supertype candidate
    // without changing indexed bytes. Frame the actual derived edge set.
    let java_sibling_links: Vec<_> = local_links.values().flatten()
        .filter(|edge| edge.metadata["basis"] == "java-sibling-static-factory-result").collect();
    if !java_sibling_links.is_empty() {
        frame(&mut hasher, b"java-sibling-factory-v1");
        frame(&mut hasher, &serde_json::to_vec(&java_sibling_links)?);
    }
    // Omission-only changes can retract a final-payload certificate even
    // when admitted source hashes do not change. Frame only the new profile.
    let spring_payload_links: Vec<_> = local_links.values().flatten()
        .filter(|edge| edge.metadata.get("payloadEvidence").is_some()).collect();
    if !spring_payload_links.is_empty() {
        frame(&mut hasher, b"spring-final-payload-v1");
        frame(&mut hasher, &serde_json::to_vec(&spring_payload_links)?);
    }
    for (path, indices) in &ts_nominal.vetoes {
        local_call_vetoes.entry(path.clone()).or_default().extend(indices.iter().map(|i| (*i, None)));
    }
    ts_nominal.drain(&files, &mut local_links);
    if ts_nominal.cap_abstained() {
        report.warnings.push("bounded TypeScript nominal source certificate unavailable; no new receiver targets".into());
    }
    ts_nominal.frame(&mut hasher)?;
    let mut java_imported_receiver_links = java_parameters.finish(&files, &covered);
    let mut cfml_mapped = resolution::mapped_cfml_links(&files, &covered, &cfml_authority);
    let mut cfml_mapping_used = false;
    let rocket_registration = rust_modules.rocket_plan(&corpus.dir, &covered);
    let mut rocket_used = false;
    let (edges, attempted) = resolution::resolve(
        &files,
        &covered,
        &go_packages,
        &modules,
        &receiver_hints,
        &shadowed,
        &local_call_vetoes,
        &es_modules,
        &js_paths,
        &iac_attrs,
        &factories,
        &rust_modules.managed(),
    );
    let health = selective::Health::measure(&files, &covered, attempted)?;
    if let Some(capture) = &corpus.python_manifest {
        frame(&mut hasher, b"python-declared-source-root-v1");
        frame(&mut hasher, capture.digest());
    }
    if !vetoed_lombok.is_empty() {
        // An authoritative SCIP overlay can have independently restored an ID.
        for n in files.iter().flat_map(|f| &f.nodes) {
            vetoed_lombok.remove(&n.id);
        }
    }
    for (f, mut e) in files.iter_mut().zip(edges) {
        if !covered.contains(f.path.as_str()) {if let Some(direct)=direct_calls.get(&f.path){direct.mark(&mut e);}}
        if let Some(mut links) = local_links.remove(&f.path) {
            e.append(&mut links);
        }
        if f.path == "src/lib.rs" {
            let selected: Vec<_> = rocket_registration.links.iter().filter(|link| {
                !f.edges.iter().chain(&e).any(|edge| edge.source == link.source
                    && edge.line == link.line && edge.column == link.column)
            }).cloned().collect();
            if !selected.is_empty() {
                rocket_used = true;
                frame(&mut hasher, b"rocket-explicit-registration-v1");
                frame(&mut hasher, &serde_json::to_vec(&selected)?);
                e.extend(selected);
            }
        }
        if let Some(links) = cfml_mapped.remove(&f.path) {
            let selected: Vec<_> = links.into_iter().filter(|link| {
                !f.edges.iter().chain(&e).any(|edge| edge.source == link.source
                    && edge.kind == link.kind && edge.line == link.line && edge.column == link.column)
            }).collect();
            if !selected.is_empty() {
                cfml_mapping_used = true;
                frame(&mut hasher, b"cfml-literal-application-mapping-v1");
                frame(&mut hasher, &serde_json::to_vec(&selected)?);
                e.extend(selected);
            }
        }
        // Preserve prior native graph resolution at the exact raw call site.
        if let Some(links) = extension_calls.remove(&f.path) {
            let (instance, extensions): (Vec<_>, Vec<_>) = mediatr::select_extension_calls(&f.edges, &e, links)
                .into_iter().partition(|edge| edge.metadata["basis"] == "csharp-declared-instance-receiver");
            if !extensions.is_empty() {
                // Preserve the established extension plan frame and precedence.
                frame(&mut hasher, b"csharp-declared-extension-receiver-v1");
                frame(&mut hasher, &serde_json::to_vec(&extensions)?);
                e.extend(extensions);
            }
            if !instance.is_empty() {
                // Metadata-only omission or collision can retract this certificate.
                frame(&mut hasher, b"csharp-declared-instance-receiver-v1");
                frame(&mut hasher, &serde_json::to_vec(&instance)?);
                e.extend(instance);
            }
        }
        if let Some(links) = go_cross_receivers.links.remove(&f.path) {
            let mut selected = Vec::new();
            for link in links {
                if !f.edges.iter().chain(&e).chain(&selected).any(|edge| {
                    edge.kind == "calls" && edge.source == link.source
                        && edge.line == link.line && edge.column == link.column
                }) {
                    selected.push(link);
                }
            }
            if !selected.is_empty() {
                frame(&mut hasher, b"go-cross-file-declared-receiver-v1");
                frame(&mut hasher, &serde_json::to_vec(&selected)?);
                e.extend(selected);
            }
        }
        // An explicitly declared source module is not a standalone script.
        // Leave its existing declared-root authority unchanged, even if a
        // particular imported module is absent or cannot be qualified.
        if corpus.python_manifest.as_ref().is_some_and(|capture| {
            capture.manifest.module_for_path(&f.path).is_some()
        }) {
            e.retain(|edge| edge.metadata["basis"] != resolution::PYTHON_SCRIPT_MODULE_BASIS);
        }
        let script_modules: Vec<_> = e.iter().filter(|edge| {
            edge.metadata["basis"] == resolution::PYTHON_SCRIPT_MODULE_BASIS
        }).collect();
        if !script_modules.is_empty() {
            frame(&mut hasher, b"python-local-script-module-v1");
            frame(&mut hasher, &serde_json::to_vec(&script_modules)?);
        }
        // Preserve the existing resolver result if any other relation already
        // claims this exact ordinary module observation. No duplicate or
        // competing declared-source relation is added.
        if let Some(links) = declared_python_links.remove(&f.path) {
            let mut selected = Vec::new();
            for link in links {
                if !f.edges.iter().chain(&e).chain(&selected).any(|edge| link.same_site(edge)) {
                    selected.push(link.edge());
                }
            }
            if !selected.is_empty() {
                frame(&mut hasher, b"python-declared-module-source-hints");
                frame(&mut hasher, &serde_json::to_vec(&selected)?);
                e.extend(selected);
            }
        }
        if let Some(links) = nuxt_selected.remove(&f.path) {
            let selected: Vec<_> = links.into_iter().filter(|link| !f.edges.iter().chain(&e).any(|edge| edge.source == link.source && edge.line == link.line && edge.column == link.column)).collect();
            if !selected.is_empty() {
                frame(&mut hasher, b"nuxt-default-component-path");
                frame(&mut hasher, &serde_json::to_vec(&selected)?);
                e.extend(selected);
            }
        }
        if let Some(links) = php_fallback_selected.remove(&f.path) {
            let selected: Vec<_> = links.into_iter().filter(|link| !f.edges.iter().chain(&e).any(|edge| edge.source == link.source && edge.line == link.line && edge.column == link.column)).collect();
            if !selected.is_empty() {
                frame(&mut hasher, b"php-script-dir-fallback-candidate");
                frame(&mut hasher, &serde_json::to_vec(&selected)?);
                e.extend(selected);
            }
        }
        if let Some(links) = java_imported_receiver_links.remove(&f.path) {
            let selected: Vec<_> = links.into_iter().filter(|link| {
                !f.edges.iter().chain(&e).any(|edge| edge.kind == "calls"
                    && edge.source == link.source && edge.line == link.line && edge.column == link.column)
            }).collect();
            if !selected.is_empty() {
                frame(&mut hasher, b"java-imported-receiver-member");
                frame(&mut hasher, &serde_json::to_vec(&selected)?);
                e.extend(selected);
            }
        }
        lombok_scope::remove_dangling(&mut f.edges, &vetoed_lombok);
        lombok_scope::remove_dangling(&mut e, &vetoed_lombok);
        attach_edges(f, e, &mut report);
        if let Some(declarations) = interface_declarations.remove(&f.path) {
            let (nodes, edges) = declarations.publish(f)?;
            report.nodes += nodes;
            report.structural_edges += edges;
        }
    }
    anyhow::ensure!(interface_declarations.is_empty(), "unpublished interface declaration source");
    let mut rev = format!("cg1-{flavor}:{:x}", hasher.finalize());
    let units = if corpus.python_manifest.is_none() && !rocket_used && !arkui_routes_used && !ts_nominal.full_only() && !rank.present() && values_enabled
        && php_fallback.links.is_empty()
        && selective::profile(&corpus.dir, &files, &ordinary, o, &report)
        && selective::matches(&raw, &ordinary, &files)?
    {
        rev = selective::revision(&files);
        Some(ordinary)
    } else {
        None
    };
    let mut origin = observe()?;
    if let Some(value) = origin.as_mut() {
        let map = value
            .as_object_mut()
            .context("provenance must be an object")?;
        anyhow::ensure!(
            !map.contains_key("_localCliRoot"),
            "checkout binding may only come from the held directory"
        );
    }
    if let Some(key) = binding {
        let value = origin.get_or_insert_with(
            || serde_json::json!({"origin":"worktree","immutable":false,"gitState":"notObserved"}),
        );
        value["_localCliRoot"] = serde_json::Value::String(key);
    }
    report.publication_scan = Some(publication_scan::measure(&report, &files)?);
    report.revision = rev.clone();
    rank.recheck(&corpus.dir)?;
    luau_relative.recheck(&corpus.dir)?;
    go_cross_receivers.recheck(&corpus.dir)?;
    swift_proof.recheck(&corpus.dir)?;
    php_fallback.recheck(&corpus.dir)?;
    if !nuxt_links.is_empty() {
        anyhow::ensure!(nuxt_components::prepare(&corpus.dir, &files, &covered, &es_modules) == nuxt_links, "Nuxt component evidence changed before publication; retry");
    }
    if let Some(capture) = &corpus.python_manifest {
        capture.recheck(&corpus.dir)?;
    }
    if express_typescript_used {
        anyhow::ensure!(
            express_publication::typescript_configs(&corpus.dir) == express_ts_configs,
            "Express TypeScript config absence changed before publication; retry"
        );
    }
    if !express_sources.is_empty() {
        rank.recheck_express_manifest(&corpus.dir)?;
    }
    for (path, stamp) in &express_sources {
        anyhow::ensure!(
            corpus::held_names::observe(&corpus.dir, path, corpus::held_names::Kind::Express).eq(stamp),
            "Express declaration source changed before publication; retry"
        );
    }
    arkui_routes.recheck(&corpus.dir)?;
    ts_nominal.recheck(&corpus.dir)?;
    rust_modules.recheck_lifetime(&corpus.dir)?;
    if rocket_used {
        rocket_registration.recheck(&corpus.dir)?;
    }
    mediatr::Bridge::recheck_qualified_scopes(&corpus.dir, &qualified_scope_fence)?;
    mediatr::Bridge::recheck_qualified_scopes(&corpus.dir, &extension_scope_fence)?;
    razor_links.recheck(&corpus.dir)?;
    razor_authority.recheck(&corpus.dir, &razor_links.mixed_scopes.values().filter_map(|s| s.strip_prefix("project:")).collect())?;
    if cfml_mapping_used { cfml_authority.recheck(&corpus.dir)?; }
    csharp_authority.recheck(
        &corpus.dir,
        &qualified_scope_fence.values().chain(extension_scope_fence.values()).chain(razor_links.mixed_scopes.values()).map(String::as_str).collect(),
    )?;
    if previous.as_ref().is_some_and(|s| s.revision == rev)
        && store.has_derivation_evidence(repo, &rev)?
    {
        anyhow::ensure!(
            store.revision(repo)?.as_deref() == Some(rev.as_str()),
            "publication conflict: repository changed while checking unchanged files"
        );
        if let Some(p) = origin.as_ref() {
            store.set_provenance(repo, &rev, p)?;
        }
        return Ok(report);
    }
    let snapshot = Snapshot {
        repo: repo.into(),
        revision: rev,
        files,
    };
    store.replace_with_ranked_scan_evidence(
        &snapshot,
        previous.as_ref().map(|s| s.revision.as_str()),
        &raw,
        &selective::evidence(health, units, framework_evidence)?,
        origin.as_ref(),
        report
            .publication_scan
            .as_ref()
            .context("missing full scan receipt")?,
        rank.hints(),
    )?;
    report.published = true;
    Ok(report)
}

fn attach_edges(f: &mut cg_core::GraphFile, e: Vec<cg_core::Edge>, report: &mut IndexReport) {
    report.nodes += f.nodes.len();
    report.structural_edges += f.edges.len();
    report.heuristic_edges += e.len();
    // The strict C# profile publishes the terminal token, while the
    // raw observation is anchored at the whole qualified-name span.
    // Identify its extractor ordinal before callback draining changes ordinals.
    let resolved: BTreeSet<_> = e
        .iter()
        .filter_map(|edge| {
            // Static page/render hints are navigation, not resolution of an
            // ordinary call/reference sharing the source coordinate.
            if matches!(edge.kind.as_str(), "possible_render_impact" | "possible_page_source_target" | "possible_module_source_target" | php_include_fallback::KIND) {
                return None;
            }
            let qualified = f.language == "csharp"
                && edge.kind == "references"
                && edge.provenance == "heuristic"
                && edge.metadata["basis"] == "csharp-declared-type-slot"
                && matches!(
                    edge.metadata["qualification"].as_str(),
                    Some("explicit-namespace" | "local-alias")
                );
            if !qualified {
                return Some((&edge.source, edge.line, edge.column));
            }
            if edge.metadata["rawOrdinalDomain"] != "extractor-references"
                || edge.metadata["runtimeVerified"] != false
                || edge.metadata["classpathVerified"] != false
            {
                return None;
            }
            let ordinal = usize::try_from(edge.metadata["rawOrdinal"].as_u64()?).ok()?;
            let raw_col = u32::try_from(edge.metadata["rawColumn"].as_u64()?).ok()?;
            let raw = f.references.get(ordinal)?;
            (raw.from_node_id == edge.source
                && raw.reference_kind == "references"
                && raw.scip_symbol.is_none()
                && raw.candidates.is_empty()
                && raw.source_file_path.as_ref().is_none_or(|p| p == &f.path)
                && edge.line == Some(raw.line)
                && raw.column == raw_col)
                .then_some((&edge.source, edge.line, Some(raw_col)))
        })
        .collect();
    resolution::drain_callbacks(f, &e);
    report.unresolved_references += f
        .references
        .iter()
        .filter(|r| {
            r.scip_symbol.is_none()
                && (r.reference_kind == "function_ref"
                    || !resolved.contains(&(&r.from_node_id, Some(r.line), Some(r.column))))
        })
        .count();
    f.edges.extend(e);
}

#[cfg(test)]
mod qualified_type_attachment_tests {
    use super::*;
    use cg_core::{Edge, GraphFile, Reference};

    #[test]
    fn arkui_render_impact_does_not_resolve_an_ordinary_call_reference() {
        let mut f = GraphFile {
            language: "arkts".into(),
            references: vec![Reference {
                from_node_id: "writer".into(),
                reference_name: "push".into(),
                reference_kind: "calls".into(),
                line: 8,
                column: 4,
                ..Default::default()
            }],
            ..Default::default()
        };
        let original = f.references.clone();
        let mut report = IndexReport::default();
        attach_edges(&mut f, vec![Edge {
            source: "writer".into(),
            target: "build".into(),
            kind: "possible_render_impact".into(),
            line: Some(8),
            column: Some(4),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"synthesizedBy":"arkui-state","runtimeVerified":false}),
        }], &mut report);
        assert_eq!(f.references, original);
        assert_eq!(report.unresolved_references, 1);
        assert_eq!(report.heuristic_edges, 1);
    }

    #[test]
    fn arkui_page_source_hint_does_not_resolve_an_ordinary_call_reference() {
        let mut f = GraphFile {
            language: "arkts".into(),
            references: vec![Reference {
                from_node_id: "navigate".into(),
                reference_name: "pushUrl".into(),
                reference_kind: "calls".into(),
                line: 7,
                column: 4,
                ..Default::default()
            }],
            ..Default::default()
        };
        let original = f.references.clone();
        let mut report = IndexReport::default();
        attach_edges(&mut f, vec![Edge {
            source: "navigate".into(), target: "detail".into(),
            kind: "possible_page_source_target".into(), line: Some(7), column: Some(4),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"synthesizedBy":"arkui-route","runtimeVerified":false,"registrationVerified":false}),
        }], &mut report);
        assert_eq!(f.references, original);
        assert_eq!(report.unresolved_references, 1);
        assert_eq!(report.heuristic_edges, 1);
    }

    #[test]
    fn qualified_raw_resolution_uses_extractor_ordinal_before_callback_drain() {
        let callback = Reference {
            from_node_id: "setup".into(),
            reference_name: "Handle".into(),
            reference_kind: "function_ref".into(),
            line: 1,
            column: 10,
            ..Default::default()
        };
        let raw = Reference {
            from_node_id: "getter".into(),
            reference_name: "Box".into(),
            reference_kind: "references".into(),
            line: 2,
            column: 40,
            ..Default::default()
        };
        let at_terminal = Reference {
            from_node_id: "getter".into(),
            reference_name: "Unrelated".into(),
            reference_kind: "references".into(),
            line: 2,
            column: 46,
            ..Default::default()
        };
        let raw_key = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&callback).unwrap())
        );
        let callback_edge = Edge {
            source: "setup".into(),
            target: "handler".into(),
            kind: "references".into(),
            line: Some(1),
            column: Some(10),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"fnRef":true,"refKey":raw_key}),
            ..Default::default()
        };
        let qualified_edge = Edge {
            source: "getter".into(),
            target: "box".into(),
            kind: "references".into(),
            line: Some(2),
            column: Some(46),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"basis":"csharp-declared-type-slot","qualification":"explicit-namespace",
                "rawColumn":40,"rawOrdinal":1,"rawOrdinalDomain":"extractor-references",
                "runtimeVerified":false,"classpathVerified":false}),
        };
        for valid in [true, false] {
            let mut file = GraphFile {
                path: "Use.cs".into(),
                language: "csharp".into(),
                references: vec![callback.clone(), raw.clone(), at_terminal.clone()],
                ..Default::default()
            };
            let mut q = qualified_edge.clone();
            if !valid {
                q.metadata["rawOrdinal"] = serde_json::json!(0);
            }
            let mut report = IndexReport::default();
            attach_edges(&mut file, vec![callback_edge.clone(), q], &mut report);
            assert_eq!(file.references, vec![raw.clone(), at_terminal.clone()]);
            assert_eq!(report.unresolved_references, if valid { 1 } else { 2 });
            assert_eq!(file.edges[1].column, Some(46));
            // rawOrdinal=1 denotes the original extraction vector, not the
            // now-published vector after callback removal.
        }
    }
}
