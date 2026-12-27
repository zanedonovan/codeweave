mod archive_access;
mod bridge;
mod catalog;
mod compat;
mod selected_file_local;
pub use compat::observation::{observe_source, CheckoutEvidence, SourceObservation, SourceOrigin};
mod dashboard;
mod entry_args;
mod http;
#[cfg(test)]
mod http_tests;
mod lifecycle;
mod local_index_cli;
mod local_navigation_cli;
mod local_task_context;
mod local_transport;
mod local_status;
mod local_maintenance;
mod managed_archive;
mod navigation_markdown;
mod root_guard;
mod repair_derived;
use root_guard::safe_root;
mod read_admission;
mod project_alias;
mod rpc;
mod stdio_startup;
pub mod watch_policy;
mod watch_queue;
mod watch_scope;
mod worktree;
#[cfg(feature = "verification-probes")]
#[doc(hidden)]
pub mod verification_watch_queue {
    pub use crate::watch_queue::{Batch, Notice, Outcome, Queue};
    pub use crate::watch_scope::{HeldRoot, Hint, Subscription};
}
/// Private harness surface; never registered as a transport or a CLI command.
#[cfg(all(unix, feature = "verification-probes"))]
#[doc(hidden)]
pub mod verification_file_boundaries {
    use anyhow::Result;
    use std::{fs::File, path::Path};

    pub fn hold(path: &Path) -> Result<File> {
        crate::lifecycle::acquire_named_lease(path)
    }

    pub fn existing_file(root: &Path, relative: &str) -> Result<bool> {
        crate::compat::existing_file(root, relative)
    }
}
use anyhow::{ensure, Context, Result};
use cg_core::Store;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use serde_json::{json, Value};
use std::{
    fs, io,
    net::SocketAddr,
    path::{Path, PathBuf},
};
#[derive(Parser)]
#[command(
    name = "codeweave",
    bin_name = "codeweave",
    color = clap::ColorChoice::Never,
    version,
    about = "Self-hosted code graph for coding agents; no cloud account required"
)]
struct Cli {
    /// SQLite graph file. Use the same absolute path for readers and writers.
    #[arg(
        long,
        global = true,
        env = "SPANNERCG_DB",
        default_value = managed_archive::DEFAULT_DB
    )]
    db: PathBuf,
    /// Select a published repository in --db; readers need no checkout. Writers also read repoId from spannercg.json.
    #[arg(long, global = true, env = "SPANNERCG_REPO")]
    repo: Option<String>,
    /// Compact JSON output (the default is pretty JSON).
    #[arg(long, short = 'j', global = true)]
    json: bool,
    /// Use plain output. Structured results never contain terminal styling.
    #[arg(long, global = true)]
    no_color: bool,
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// Print the installed Codeweave release identity.
    Version,
    #[command(flatten)]
    Lifecycle(lifecycle::Commands),
    /// Create the local graph without provisioning infrastructure.
    Setup {
        /// Explicitly initialize one named empty repository; no checkout scan is inferred.
        #[arg(long)]
        create_repo: Option<String>,
    },
    Census {
        /// Persist recommended excludes to spannercg.json. Without this flag the census is read-only.
        #[arg(long, short = 'y', visible_alias = "write")]
        yes: bool,
        /// Report a read-only estimate over admitted files; never applies exclusions.
        #[arg(long, conflicts_with = "yes")]
        preview: bool,
        /// Hypothetical extra ignore rule, in order (requires --preview).
        #[arg(long = "preview-exclude", requires = "preview")]
        preview_exclude: Vec<String>,
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        exclude: Vec<String>,
    },
    /// Inspect project ignore rules and embedded repositories without writing an index.
    Scope {
        #[arg(default_value = ".")]
        root: PathBuf,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        hints: bool,
        #[arg(long)]
        exclude: Vec<String>,
    },
    /// Check a local checkout root using metadata only; does not open a graph or scan files.
    CheckRoot { path: PathBuf },
    /// Compare two explicitly selected local Git working trees. Does not open or select any database.
    WorktreeCheck {
        #[arg(long)]
        start: PathBuf,
        #[arg(long)]
        index_root: PathBuf,
    },
    /// Compare live source to the graph bound to this checkout. Does not reindex.
    Changes {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        exclude: Vec<String>,
    },
    Index {
        #[command(flatten)]
        options: IndexArgs,
        /// Abort the full publication when any source has an unrecognized parse error.
        #[arg(long)]
        strict: bool,
        /// Suppress the successful report, not errors. The same atomic publication runs.
        #[arg(long, short = 'q', conflicts_with = "json")]
        quiet: bool,
        /// Print a one-line summary of the verified published graph (Unix only).
        #[arg(long, conflicts_with_all = ["json", "quiet"])]
        summary: bool,
        /// Defer this writer connection's automatic checkpoint until publication completes.
        #[arg(long)]
        defer_wal: bool,
    },
    Sync {
        #[command(flatten)]
        index: IndexArgs,
        /// Abort the full publication when any source has an unrecognized parse error.
        #[arg(long)]
        strict: bool,
        /// Read only these source files; unsupported profiles require a separate full sync.
        #[arg(long = "path", value_name = "RELATIVE_FILE")]
        selected: Vec<String>,
        /// Defer this writer connection's automatic checkpoint until publication completes.
        #[arg(long)]
        defer_wal: bool,
    },
    /// Rebuild missing built-in indexes in this existing local archive.
    RepairIndexes {
        #[arg(long)]
        yes: bool,
    },
    /// Explicit same-source-revision repair of one certified ordinary native projection.
    RepairDerived {
        checkout: PathBuf,
        #[arg(long)]
        at_revision: String,
        #[arg(long)]
        yes: bool,
    },
    /// Clear one known repository at an exact revision, leaving a new unindexed scope.
    ClearRepo {
        id: String,
        #[arg(long)]
        at_revision: String,
        #[arg(long)]
        yes: bool,
    },
    /// Delete one named repository from the local graph. No remote deletion route.
    DropRepo {
        id: String,
        #[arg(long)]
        yes: bool,
    },
    Repos,
    /// Inspect exact local metadata from one explicitly selected published view (JSON stdin/stdout).
    InspectIndex {
        /// Require this exact current published revision.
        #[arg(long)]
        revision: Option<String>,
    },
    /// Navigate exact source-free graph evidence in one explicitly selected view (JSON stdin/stdout).
    NavigateIndex {
        /// Require this exact current published revision.
        #[arg(long)]
        revision: Option<String>,
    },
    Status {
        #[arg(long)]
        dashboard: bool,
        #[arg(long, default_value = "127.0.0.1:7317")]
        listen: SocketAddr,
        #[arg(long, env = "SPANNERCG_TOKEN_FILE")]
        token_file: Option<PathBuf>,
    },
    /// Discover tests reachable through static indexed file dependencies.
    Affected {
        /// Use the original local CLI output contract with this explicitly indexed checkout.
        #[arg(short = 'p', long = "path")]
        checkout: Option<PathBuf>,
        files: Vec<String>,
        #[arg(long)]
        stdin: bool,
        #[arg(long, short, default_value_t = 5)]
        depth: u8,
        #[arg(long, short)]
        filter: Option<String>,
        #[arg(long, short)]
        quiet: bool,
    },
    /// Find matching lines in graph-related, retained source (not a semantic call count).
    SymbolUses {
        #[arg(required_unless_present = "hint", conflicts_with = "hint")]
        query: Option<String>,
        #[arg(long, conflicts_with_all = ["file","offset","graph","expand","hint"])]
        suggest: bool,
        #[arg(long, conflicts_with_all = ["offset","graph","expand","hint"])]
        file: Option<String>,
        #[arg(long, conflicts_with_all = ["graph","expand","hint"])]
        offset: Option<u32>,
        #[arg(long, conflicts_with_all = ["expand","hint"])]
        graph: bool,
        #[arg(long, requires = "at_revision", conflicts_with = "hint")]
        expand: bool,
        #[arg(long)]
        hint: bool,
        #[arg(long)]
        at_revision: Option<String>,
    },
    /// Search actual retained source lines; distinct from symbol-name queries.
    #[command(visible_alias = "text-search")]
    CodeSearch {
        /// Single-line literal (not a regex); at least 3 Unicode characters.
        literal: String,
        /// Exact repo-relative file or directory prefix (not a glob).
        #[arg(long)]
        path: Option<String>,
        #[arg(long, short, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=100))]
        limit: u32,
    },
    #[command(visible_alias = "search")]
    Query {
        /// Use the original local CLI output contract with this explicitly indexed checkout.
        #[arg(short = 'p', long = "path")]
        checkout: Option<PathBuf>,
        query: String,
        #[arg(long, short)]
        kind: Option<String>,
        #[arg(long, short)]
        limit: Option<u32>,
    },
    /// Read a bounded, cited task context from one indexed revision.
    Context {
        query: String,
        /// Read verified, digest-matched code only from this explicitly selected local checkout.
        #[arg(long, conflicts_with = "no_code")]
        checkout_source: Option<PathBuf>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        markdown: bool,
        #[arg(long)]
        no_code: bool,
        #[arg(long, default_value_t = 24)]
        max_nodes: u16,
        #[arg(long, default_value_t = 1)]
        depth: u8,
        #[arg(long, default_value_t = 3)]
        max_code_blocks: u8,
        #[arg(long, default_value_t = 2000)]
        max_code_block_size: u16,
    },
    Explore {
        #[arg(required=true,num_args=1..)]
        query: Vec<String>,
        #[arg(long)]
        max_files: Option<u32>,
        /// Render the held indexed result as Markdown instead of JSON.
        #[arg(long, conflicts_with = "json")]
        markdown: bool,
    },
    Callers(SymbolArgs),
    Callees(SymbolArgs),
    Impact {
        symbol: String,
        #[arg(long, short)]
        depth: Option<u32>,
        #[arg(long, short)]
        file: Option<String>,
        /// Render the held indexed result as Markdown instead of JSON.
        #[arg(long, conflicts_with = "json")]
        markdown: bool,
    },
    Node {
        /// Use the original local CLI output contract with this explicitly indexed checkout.
        #[arg(short = 'p', long = "path")]
        checkout: Option<PathBuf>,
        symbol: Option<String>,
        #[arg(long, short)]
        file: Option<String>,
        #[arg(long)]
        line: Option<u32>,
        #[arg(long)]
        offset: Option<u32>,
        #[arg(long)]
        limit: Option<u32>,
        #[arg(long)]
        include_code: bool,
        #[arg(long)]
        symbols_only: bool,
        /// Render the held indexed result as Markdown instead of JSON.
        #[arg(long, conflicts_with_all = ["json", "checkout"])]
        markdown: bool,
    },
    Files {
        #[arg(long)]
        filter: Option<String>,
        #[arg(long)]
        pattern: Option<String>,
        #[arg(long)]
        format: Option<String>,
        #[arg(long)]
        max_depth: Option<u32>,
        #[arg(long)]
        no_metadata: bool,
    },
    /// Read-only newline-delimited MCP on stdin/stdout.
    #[command(visible_alias = "mcp")]
    Serve {
        /// Explicitly serve without a watcher. Stdio serving is always read-only.
        #[arg(long)]
        no_watch: bool,
        #[arg(long)]
        mcp: bool,
        #[arg(long, env = "SPANNERCG_MCP_TOOLS")]
        tools: Option<String>,
        /// Mirror upstream's size-adaptive tool listing without weakening the allowlist.
        #[arg(long)]
        upstream_surface: bool,
        #[arg(long, visible_alias = "path")]
        project_root: Option<PathBuf>,
        /// Exact local archive alias PATH=REPO; repeat for distinct published repositories.
        #[arg(long = "project-alias", conflicts_with = "project_root")]
        project_aliases: Vec<String>,
        /// Append bounded local navigation for the explicitly selected published repository.
        #[arg(long, conflicts_with_all = ["project_root", "worktree_start"])]
        local_navigation: bool,
        /// Append bounded text-query task context for an explicitly selected local repository.
        #[arg(long)]
        task_context: bool,
        /// Independently grant digest-matched local checkout task context on stdio.
        #[arg(long, requires_all = ["project_root", "mcp"],
            conflicts_with_all = ["local_navigation", "worktree_start"])]
        checkout_task_context: bool,
        /// Present rejected normal tool arguments as MCP tool errors (local stdio only).
        #[arg(long)]
        tool_validation_result: bool,
        /// Omit the optional isError field on successful tool results (local stdio only).
        #[arg(long)]
        omit_success_is_error: bool,
        /// Sample indexed node/explore files in the fixed operator-selected checkout.
        #[arg(
            long,
            requires = "project_root",
            conflicts_with_all = ["local_navigation", "worktree_start"]
        )]
        source_freshness: bool,
        /// Display only digest-matched primary node/explore bodies from the fixed local checkout.
        #[arg(long, requires_all = ["project_root", "mcp"],
            conflicts_with_all = ["local_navigation", "worktree_start", "source_freshness"])]
        checkout_source: bool,
        /// Diagnose a different local working tree. Requires a revision-bound --repo and --project-root.
        #[arg(long, requires = "project_root")]
        worktree_start: Option<PathBuf>,
        /// Presentation for node, explore and grouped traversal; other tools remain JSON.
        /// Combined --checkout-source --upstream-surface defaults to Markdown unless JSON is explicit.
        #[arg(long, value_enum, default_value = "json")]
        response_format: navigation_markdown::ResponseFormat,
        /// Wait briefly for a read slot instead of failing immediately when busy.
        #[arg(long)]
        queue_reads: bool,
    },
    /// Bearer-authenticated, loopback-only read-only MCP server at POST /mcp.
    Http {
        #[arg(long)]
        dashboard: bool,
        #[arg(long, default_value = "127.0.0.1:7317")]
        listen: SocketAddr,
        #[arg(long, env = "SPANNERCG_TOKEN_FILE")]
        token_file: PathBuf,
        #[arg(long, env = "SPANNERCG_MCP_TOOLS")]
        tools: Option<String>,
        /// Mirror upstream's size-adaptive tool listing without weakening the allowlist.
        #[arg(long)]
        upstream_surface: bool,
        /// Presentation for node, explore and grouped traversal; other tools remain JSON.
        #[arg(long, value_enum, default_value = "json")]
        response_format: navigation_markdown::ResponseFormat,
        /// Wait briefly for a read slot instead of failing immediately when busy.
        #[arg(long)]
        queue_reads: bool,
    },
    /// Stdio client for the shared service; never reads a local graph.
    Connect {
        #[arg(long)]
        url: String,
        #[arg(long, env = "SPANNERCG_TOKEN_FILE")]
        token_file: PathBuf,
        /// Wait briefly before forwarding a busy read.
        #[arg(long)]
        queue_reads: bool,
    },
    /// Print a snippet for an agent; never writes its configuration.
    ClientConfig {
        #[arg(long, value_enum)]
        client: ClientType,
        #[arg(long)]
        all_tools: bool,
    },
}
#[derive(clap::ValueEnum, Clone, Copy)]
enum ClientType {
    Claude,
    Codex,
    Antigravity,
}
#[derive(Args)]
struct SymbolArgs {
    symbol: String,
    #[arg(long, short)]
    file: Option<String>,
    #[arg(long, short)]
    limit: Option<u32>,
    /// Render the held indexed result as Markdown instead of JSON.
    #[arg(long, conflicts_with = "json")]
    markdown: bool,
}
#[derive(Args)]
struct IndexArgs {
    #[arg(default_value = ".")]
    path: PathBuf,
    #[arg(long)]
    exclude: Vec<String>,
    #[arg(long)]
    scip: Vec<PathBuf>,
    #[arg(long)]
    store_source: bool,
    /// Explicitly turn off stored source (the default), revoking previous retained text on sync.
    #[arg(long, conflicts_with = "store_source")]
    no_store_source: bool,
    #[arg(long)]
    no_scip_guard: bool,
}
fn out(v: Value, compact: bool) -> Result<()> {
    let mut w = io::stdout().lock();
    if compact {
        serde_json::to_writer(&mut w, &v)?
    } else {
        serde_json::to_writer_pretty(&mut w, &v)?
    }
    std::io::Write::write_all(&mut w, b"\n")?;
    Ok(())
}
fn writer(path: &Path) -> Result<(Store, fs::File, managed_archive::Managed)> {
    let managed = managed_archive::Managed::acquire(path)?;
    if let Some(p) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let mut b = fs::DirBuilder::new();
        b.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            b.mode(0o700);
        }
        b.create(p)?;
    }
    let mut o = fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    match o.open(path) {
        Ok(_) => (),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e.into()),
    };
    let lease = lifecycle::writer_lease(path)?;
    Ok((Store::open(path)?, lease, managed))
}
fn selected_repo(root: &Path, explicit: Option<&str>) -> Result<String> {
    let id = if let Some(r) = explicit {
        r.to_owned()
    } else {
        cg_indexer::repo_id(root)?
            .context("index/sync requires --repo <id> or spannercg.json with repoId")?
    };
    ensure!(
        !id.trim().is_empty() && id.len() <= 256 && !id.chars().any(char::is_control),
        "invalid repo ID"
    );
    Ok(id)
}
/// Entry point shared by the primary binary and the upstream-compatible name.
pub fn run() -> Result<()> {
    let matches = Cli::command().get_matches_from(entry_args::normalize(std::env::args_os().collect()));
    let explicit_db = matches.value_source("db") == Some(clap::parser::ValueSource::CommandLine);
    let explicit_repo = matches.value_source("repo") == Some(clap::parser::ValueSource::CommandLine);
    let explicit_sync_root = matches.subcommand_matches("sync").is_some_and(|m| m.value_source("path") == Some(clap::parser::ValueSource::CommandLine));
    let Cli {
        db,
        repo,
        json: compact,
        no_color: _,
        cmd,
    } = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    let service = |list: Option<&str>, root: Option<PathBuf>| -> Result<rpc::Service> {
        ensure!(
            root.is_none() || repo.is_some(),
            "--project-root requires --repo"
        );
        Ok(rpc::Service {
            db: db.clone(),
            repo: repo.clone(),
            root: root.map(fs::canonicalize).transpose()?,
            catalog: catalog::Catalog::new(list)?,
        })
    };
    let quiet_index = matches!(&cmd, Cmd::Index { quiet: true, .. });
    let summary_index = matches!(&cmd, Cmd::Index { summary: true, .. });
    // Clap subcommand-local conflicts do not reject every position of a global flag.
    ensure!(
        !summary_index || !(compact || quiet_index),
        "index --summary conflicts with --json or --quiet"
    );
    ensure!(
        !summary_index || cfg!(unix),
        "index --summary requires an identity-bound Unix archive"
    );
    let markdown = matches!(
        &cmd,
        Cmd::Node { markdown: true, .. }
            | Cmd::Explore { markdown: true, .. }
            | Cmd::Callers(SymbolArgs { markdown: true, .. })
            | Cmd::Callees(SymbolArgs { markdown: true, .. })
            | Cmd::Impact { markdown: true, .. }
    );
    let (tool, mut args) = match cmd {
        Cmd::Version => {
            println!("codeweave {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Cmd::Lifecycle(cmd) => return lifecycle::run(cmd, &db, repo.as_deref(), compact),
        Cmd::Setup { create_repo } => {
            let id = create_repo
                .as_deref()
                .map(|name| selected_repo(Path::new("."), Some(name)))
                .transpose()?;
            let (mut store, _lease, managed) = writer(&db)?;
            let mut answer = json!({"database":db,"backend":"sqlite"});
            if let Some(id) = id {
                let revision = store.create_repository(&id)?;
                answer["repo"] = json!(id);
                answer["revision"] = json!(revision);
                answer["repositoryState"] = json!("unindexed");
            }
            managed.finish(&store)?;
            return out(answer, compact);
        }
        Cmd::CheckRoot { path } => {
            let reason = safe_root(&path).err().map(|e| e.to_string());
            return out(json!({"allowed":reason.is_none(), "reason":reason}), compact);
        }
        Cmd::Census { path, exclude, yes, preview, preview_exclude } => {
            if preview {
                let (report, projection) = cg_indexer::corpus_analysis::census_preview(
                    &safe_root(&path)?, &exclude, &preview_exclude)?;
                let mut value = serde_json::to_value(report)?;
                value["preview"] = serde_json::to_value(projection)?;
                value["mode"] = json!("preview");
                value["written"] = json!(false);
                return out(value, compact);
            }
            return out(
                lifecycle::census(&safe_root(&path)?, &exclude, yes)?,
                compact,
            )
        }
        Cmd::Scope {
            root,
            path,
            hints,
            exclude,
        } => {
            return out(
                serde_json::to_value(cg_indexer::scope(
                    &safe_root(&root)?,
                    &exclude,
                    hints,
                    path.as_deref(),
                )?)?,
                compact,
            );
        }
        Cmd::WorktreeCheck { start, index_root } => {
            return out(worktree::check(&start, &index_root)?.show()?, compact)
        }
        Cmd::Changes { path, exclude } => {
            return out(
                compat::changes(
                    &Store::open_read_only(&db)?,
                    repo.as_deref(),
                    &path,
                    &exclude,
                )?,
                compact,
            );
        }
        Cmd::Sync { index, selected, defer_wal, .. } if !selected.is_empty() => {
            if selected.iter().all(|p|cg_indexer::file_local_language(p).is_some()) {
                ensure!(explicit_db&&explicit_repo&&explicit_sync_root,"selected file-local sync requires explicit --db, --repo, checkout and --path");
                ensure!(!defer_wal&&index.exclude.is_empty()&&index.scip.is_empty()&&!index.store_source&&!index.no_store_source&&!index.no_scip_guard,"unsupported selected file-local sync option");
                let id=selected_repo(&index.path,repo.as_deref())?;
                return out(selected_file_local::sync(&db,&id,&index.path,&selected)?,compact);
            }
            // Unsupported mixed scopes do not enter the ordinary writer.
            for path in &selected {
                cg_indexer::validate_scoped_source_path(path)
                    .context("full sync required: unsupported selected source or mixed profile")?;
            }
            ensure!(
                db.is_file(),
                "full sync required: graph database does not exist"
            );
            ensure!(
                index.exclude.is_empty()
                    && index.scip.is_empty()
                    && !index.store_source
                    && !index.no_store_source
                    && !index.no_scip_guard,
                "full sync required to change retention, selection or SCIP policy"
            );
            let (mut store, _lease, managed) = writer(&db)?;
            let report = local_maintenance::publish(&mut store, defer_wal, |s| {
                compat::scoped(s, repo.as_deref(), &index.path, &selected)
            })?;
            managed.finish(&store)?;
            return out(report, compact);
        }
        Cmd::Index { options: o, defer_wal, strict, .. } | Cmd::Sync { index: o, defer_wal, strict, .. } => {
            let root = safe_root(&o.path)?;
            let id = selected_repo(&root, repo.as_deref())?;
            let (mut store, _lease, managed) = writer(&db)?;
            let options = cg_indexer::IndexOptions {
                excludes: o.exclude,
                scip: o.scip,
                store_source: o.store_source,
                no_scip_guard: o.no_scip_guard,
                allow_parse_errors: !strict,
            };
            let report = local_maintenance::publish(&mut store, defer_wal, |s| {
                lifecycle::index_report(s, &root, &id, &options)
            })?;
            managed.finish(&store)?;
            if quiet_index {
                if report["parseFailureFiles"].as_u64().is_some_and(|count| count != 0) {
                    eprintln!("Index is partial: malformed source files were omitted.");
                }
                return Ok(());
            }
            if summary_index {
                // The selected writer and its existing advisory lease remain live.
                let line = local_status::index_summary(&store, &id, &report)
                    .context("index completed, but its published summary could not be verified")?;
                std::io::Write::write_all(&mut io::stdout().lock(), line.as_bytes())?;
                return Ok(());
            }
            return out(report, compact);
        }
        Cmd::RepairIndexes { yes } => {
            ensure!(yes, "index repair requires --yes");
            #[cfg(unix)]
            {
                let initial = cg_core::ReadOnlyArchive::open(&db)?;
                let _lease = lifecycle::writer_lease(&db)?;
                let mut store = Store::open_for_index_repair(&db)?;
                ensure!(initial.same_archive(&store.pinned_reader()?), "archive replaced before repair");
                return out(json!({"repaired":store.repair_builtin_indexes()?}), compact);
            }
            #[cfg(not(unix))]
            anyhow::bail!("identity-bound index repair requires Unix");
        }
        Cmd::RepairDerived { checkout,at_revision,yes } => {
            ensure!(yes && explicit_db && explicit_repo,
                "derived repair requires explicit --db, --repo, checkout, --at-revision and --yes");
            return out(repair_derived::run(&db,repo.as_deref().context("missing explicit repo")?,&checkout,&at_revision)?,compact);
        }
        Cmd::ClearRepo {
            id,
            at_revision,
            yes,
        } => {
            ensure!(yes, "clear requires --yes and the exact named repo revision");
            #[cfg(unix)]
            {
                let initial = cg_core::ReadOnlyArchive::open(&db)?;
                let _lease = lifecycle::writer_lease(&db)?;
                let mut store = Store::open_existing_writer(&db)?;
                ensure!(
                    initial.same_archive(&store.pinned_reader()?),
                    "archive replaced before clear"
                );
                let revision = store.clear_repository(&id, &at_revision)?;
                return out(
                    json!({"repo":id,"revision":revision,"repositoryState":"unindexed"}),
                    compact,
                );
            }
            #[cfg(not(unix))]
            anyhow::bail!("identity-bound repository clear requires Unix");
        }
        Cmd::DropRepo { id, yes } => {
            ensure!(yes, "deletion requires the exact repo ID and --yes");
            ensure!(db.is_file(), "graph file does not exist");
            let _lease = lifecycle::writer_lease(&db)?;
            return out(
                json!({"repo":id,"removed":Store::open(&db)?.drop_repo(&id)?}),
                compact,
            );
        }
        Cmd::Serve {
            mcp,
            no_watch: _,
            tools,
            project_root,
            project_aliases,
            worktree_start,
            local_navigation,
            task_context,
            checkout_task_context,
            tool_validation_result,
            omit_success_is_error,
            source_freshness,
            checkout_source,
            upstream_surface,
            response_format,
            queue_reads,
        } => {
            if local_navigation {
                local_transport::require_explicit_selection(&matches, "serve --local-navigation")?;
                ensure!(
                    db != Path::new(":memory:") && db.is_file(),
                    "local navigation requires an existing regular archive file"
                );
                ensure!(
                    repo.as_deref().is_some_and(local_transport::valid_identity),
                    "invalid repository"
                );
            }
            if task_context {
                local_transport::require_explicit_selection(&matches, "serve --task-context")?;
                ensure!(
                    db != Path::new(":memory:") && db.is_file(),
                    "task context requires an existing regular archive file"
                );
                ensure!(
                    repo.as_deref().is_some_and(local_transport::valid_identity),
                    "invalid repository"
                );
            }
            if checkout_task_context {
                local_transport::require_explicit_selection(&matches, "serve --checkout-task-context")?;
                ensure!(
                    db != Path::new(":memory:") && db.is_file(),
                    "checkout task context requires an existing archive"
                );
                ensure!(
                    repo.as_deref().is_some_and(local_transport::valid_identity),
                    "invalid repository"
                );
            }
            if source_freshness || checkout_source {
                local_transport::require_explicit_selection(&matches, if checkout_source {
                    "serve --checkout-source"
                } else { "serve --source-freshness" })?;
                ensure!(
                    db != Path::new(":memory:") && db.is_file(),
                    "source freshness requires an existing archive"
                );
                ensure!(
                    repo.as_deref().is_some_and(local_transport::valid_identity),
                    "invalid repository"
                );
            }
            let aliases = if project_aliases.is_empty() {
                None
            } else {
                ensure!(explicit_db, "serve --project-alias requires explicit --db");
                ensure!(db.is_file(), "project aliases require an existing archive");
                Some(project_alias::ProjectAliases::new(&project_aliases, &db)?)
            };
            let freshness_root = if source_freshness {
                project_root.as_deref()
            } else {
                None
            };
            // Only the explicit combined local checkout/agent profile
            // chooses Markdown when the operator did not choose a format.
            // Source authority and the upstream discovery allowlist are
            // still established by their existing independent grants.
            let response_format = if mcp && checkout_source && upstream_surface && !compact
                && matches.subcommand_matches("serve").is_some_and(|m|
                    m.value_source("response_format") == Some(clap::parser::ValueSource::DefaultValue))
            {
                navigation_markdown::ResponseFormat::Markdown
            } else {
                response_format
            };
            let handler = rpc::GraphHandler::new(
                service(tools.as_deref(), project_root.clone())?
                    .with_surface(upstream_surface, false)
                    .with_response_format(response_format),
                std::sync::Arc::new(tokio::sync::Semaphore::new(rpc::SLOTS)),
            );
            let handler = handler
                .with_queue(queue_reads)
                .with_project_aliases(aliases)
                .with_local_navigation(local_navigation)
                .with_task_context(task_context)
                .with_checkout_task_context(if checkout_task_context { project_root.as_deref() } else { None })?
                .with_tool_validation_result(tool_validation_result)
                .with_omit_success_is_error(omit_success_is_error)
                .with_local_freshness(freshness_root)?
                .with_local_verified_source(if checkout_source { project_root.as_deref() } else { None })?
                .with_local_worktree(worktree_start)?;
            if !stdio_startup::admit()? {
                return Ok(());
            }
            return runtime()?.block_on(rpc::stdio(handler));
        }
        Cmd::Status {
            dashboard: true,
            listen,
            token_file,
        } => {
            return tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?
                .block_on(http::serve(
                    service(None, None)?,
                    listen,
                    &token_file.context("--dashboard requires --token-file")?,
                    true,
                    false,
                ))
        }
        Cmd::Http {
            listen,
            token_file,
            tools,
            dashboard,
            upstream_surface,
            response_format,
            queue_reads,
        } => {
            return tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?
                .block_on(http::serve(
                    service(tools.as_deref(), None)?
                        .with_surface(upstream_surface, true)
                        .with_response_format(response_format),
                    listen,
                    &token_file,
                    dashboard,
                    queue_reads,
                ))
        }
        Cmd::Connect {
            url,
            token_file,
            queue_reads,
        } => {
            let endpoint = bridge::ValidatedEndpoint::new(&url, &token_file)?;
            if !stdio_startup::admit()? {
                return Ok(());
            }
            return runtime()?.block_on(bridge::run(endpoint, queue_reads));
        }
        Cmd::ClientConfig { client, all_tools } => {
            let db = std::path::absolute(db)?
                .to_str()
                .context("config requires UTF-8 paths")?
                .to_owned();
            let exe = std::env::current_exe()?
                .to_str()
                .context("config requires UTF-8 paths")?
                .to_owned();
            let mut args = vec!["--db".to_owned(), db];
            if let Some(repo) = repo {
                args.extend(["--repo".into(), repo]);
            }
            args.extend(["serve".into(), "--mcp".into()]);
            if all_tools {
                args.extend(["--tools".into(), "all".into()]);
            }
            match client {
                ClientType::Codex => {
                    println!(
                        "[mcp_servers.spannercg]\ncommand = {}\nargs = {}",
                        serde_json::to_string(&exe)?,
                        serde_json::to_string(&args)?
                    );
                    return Ok(());
                }
                ClientType::Claude | ClientType::Antigravity => {
                    return out(
                        json!({"mcpServers":{"spannercg":{"command":exe,"args":args}}}),
                        compact,
                    )
                }
            }
        }
        Cmd::Affected {
            checkout,
            mut files,
            stdin,
            depth,
            filter,
            quiet,
        } => {
            ensure!((1..=10).contains(&depth), "depth must be 1..10");
            if stdin {
                use std::io::Read;
                let mut data = String::new();
                io::stdin().lock().take(262145).read_to_string(&mut data)?;
                ensure!(data.len() <= 262144, "input list exceeds limit");
                files.extend(
                    data.lines()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned),
                );
            }
            ensure!(files.len() <= 1024, "supply at most 1024 changed paths");
            let mut args = json!({"files":files,"depth":depth});
            if let Some(glob) = filter {
                args["filter"] = glob.into();
            }
            let store = archive_access::published(&db)?;
            let result = if let Some(root) = checkout {
                compat::Local::new(&store, repo.as_deref(), &root)?.affected(&files, &mut args)?
            } else {
                store.query(repo.as_deref(), "affected", &args)?
            };
            if quiet {
                for item in result["affectedTests"]
                    .as_array()
                    .context("missing test list")?
                {
                    println!("{}", item.as_str().context("invalid test path")?);
                }
                return Ok(());
            }
            return out(result, compact);
        }
        Cmd::Context {
            query,
            checkout_source,
            description,
            markdown,
            no_code,
            max_nodes,
            depth,
            max_code_blocks,
            max_code_block_size,
        } => {
            let query = match description.filter(|s| !s.is_empty()) {
                Some(d) => format!("{query}: {d}"),
                None => query,
            };
            let args=json!({"query":query,"includeCode":!no_code,"maxNodes":max_nodes,"depth":depth,"maxCodeBlocks":max_code_blocks,"maxCodeBlockSize":max_code_block_size});
            let report = if let Some(root) = checkout_source {
                ensure!(explicit_db && explicit_repo && !no_code,
                    "--checkout-source requires explicit --db and --repo and conflicts with --no-code");
                ensure!(cfg!(unix), "verified checkout context requires an identity-bound Unix archive");
                let held = cg_core::ReadOnlyArchive::open(&db)?;
                let report = compat::Local::new(held.store(), repo.as_deref(), &root)?
                    .checkout_context(&args)?;
                held.verify_current()?;
                report
            } else {
                Store::open_read_only(&db)?.query(repo.as_deref(),"task_context",&args)?
            };
            if markdown {
                print!("{}", cg_core::task_context::markdown(&report)?);
                return Ok(());
            }
            return out(report, compact);
        }
        Cmd::SymbolUses { query, suggest, file, offset, at_revision, graph, expand, hint } => {
            let mut args = json!({"query":query.unwrap_or_default()});
            for (key, active) in [("graph",graph),("expand",expand),("hint",hint)] { if active {args[key]=true.into();} }
            if suggest { args["suggest"] = true.into(); }
            if let Some(f) = file { args["file"] = f.into(); }
            if let Some(n) = offset { args["offset"] = n.into(); }
            if let Some(r) = at_revision { args["atRevision"] = r.into(); }
            return out(Store::open_read_only(&db)?.query(repo.as_deref(), "symbol_uses", &args)?, compact);
        }
        Cmd::CodeSearch {
            literal,
            path,
            limit,
        } => {
            let mut args = json!({"query":literal,"limit":limit});
            if let Some(path) = path {
                args["path"] = json!(path);
            }
            return out(
                Store::open_read_only(&db)?.query(repo.as_deref(), "text_search", &args)?,
                compact,
            );
        }
        Cmd::Repos => ("list_repos", json!({})),
        Cmd::InspectIndex { revision } => {
            local_transport::require_explicit_selection(&matches, "inspect-index")?;
            return local_index_cli::run(
                &db,
                repo.as_deref().context("missing explicit repo")?,
                revision.as_deref(),
            );
        }
        Cmd::NavigateIndex { revision } => {
            local_transport::require_explicit_selection(&matches, "navigate-index")?;
            return local_navigation_cli::run(
                &db,
                repo.as_deref().context("missing explicit repo")?,
                revision.as_deref(),
            );
        }
        Cmd::Status {
            dashboard: false, ..
        } => return out(local_status::inspect(&db, repo.as_deref())?, compact),
        Cmd::Explore { query, max_files, .. } => (
            "explore",
            json!({"query":query.join(" "),"maxFiles":max_files}),
        ),
        Cmd::Query {
            checkout,
            query,
            kind,
            limit,
        } => {
            if let Some(root) = checkout {
                let store = archive_access::published(&db)?;
                return compat::Local::new(&store, repo.as_deref(), &root)?.query(
                    &query,
                    kind.as_deref(),
                    limit,
                    compact,
                );
            }
            ("search", json!({"query":query,"kind":kind,"limit":limit}))
        }
        Cmd::Callers(a) => (
            "callers",
            json!({"symbol":a.symbol,"file":a.file,"limit":a.limit}),
        ),
        Cmd::Callees(a) => (
            "callees",
            json!({"symbol":a.symbol,"file":a.file,"limit":a.limit}),
        ),
        Cmd::Impact {
            symbol,
            file,
            depth,
            ..
        } => ("impact", json!({"symbol":symbol,"file":file,"depth":depth})),
        Cmd::Node {
            checkout,
            symbol,
            file,
            line,
            offset,
            limit,
            include_code,
            symbols_only,
            ..
        } => {
            let mut args =
                json!({"line":line,"offset":offset,"limit":limit,"symbolsOnly":symbols_only});
            if let Some(root) = checkout {
                let store = archive_access::published(&db)?;
                let answer = compat::Local::new(&store, repo.as_deref(), &root)?.node(
                    symbol.as_deref(),
                    file.as_deref(),
                    args,
                )?;
                print!("{answer}");
                return Ok(());
            }
            args["symbol"] = json!(symbol);
            args["file"] = json!(file);
            args["includeCode"] = json!(include_code);
            ("node", args)
        }
        Cmd::Files {
            filter,
            pattern,
            format,
            max_depth,
            no_metadata,
        } => (
            "files",
            json!({"path":filter,"pattern":pattern,"format":format,"maxDepth":max_depth,"includeMetadata":!no_metadata}),
        ),
    };
    args.as_object_mut().unwrap().retain(|_, v| !v.is_null());
    let response = service(Some("all"), None)?.query(tool, &args)?;
    if markdown {
        print!("{}", navigation_markdown::render(tool, &response, navigation_markdown::number_lines())?);
        Ok(())
    } else {
        out(response, compact)
    }
}

fn runtime() -> Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?)
}
