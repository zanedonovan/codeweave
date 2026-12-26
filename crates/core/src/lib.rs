//! Provider-neutral code graph storage and retrieval.
mod model;
pub use model::*;
mod store;
pub use store::Store;
mod config_guard;
mod graph;
mod query;
mod search;
mod generated;
pub use generated::looks_generated;
pub mod query_syntax;
pub mod context_rank;
pub mod identifier_words;
pub mod prompt_intent;
mod prompt_evidence;
pub use prompt_evidence::{PromptHint, PromptMatches};
mod lexical_retrieval;
mod adaptive_context;

mod affected;
mod explore_budget;
mod explore_calls;
mod static_flow;
mod event_dispatch;

mod file_window;
/// Maximum number of distinct files in one explore response.
pub const MAX_EXPLORE_FILES: usize = 50;

pub use query::{display_source_allowed, numbered_source, ReadView};

pub mod portal;
pub mod task_context;
mod source_text;

mod query_cancel;

mod inventory;

mod wal;
pub use wal::{
    is_storage_contention, wal_heal_bytes, Checkpoint, CheckpointMode, WalRecovery,
    DEFAULT_WAL_HEAL_BYTES,
};

mod wal_path;
mod archive_reader;
pub use archive_reader::{ArchivePathState, ReadOnlyArchive};

mod retained_snapshot;

mod edge_identity;
mod edge_semantics;

mod local_graph;
mod interface_family;
pub use local_graph::{LocalEdge, LocalGraph, LocalNode};

mod graph_algorithms;
pub use graph_algorithms::{LocalDirection, LocalTraverseOptions, LocalWalkOrder};

mod node_batch;
pub use node_batch::BatchNode;

mod index_catalog;
pub use index_catalog::{
    CatalogEdge, CatalogEdgeLeg, CatalogEdgeScope, CatalogFile, CatalogNode, CatalogNodeSelector,
    CatalogProvenance, CatalogScipPin, CatalogScipReferenceGroup, CatalogStats, LocalIndexRequest,
    LocalIndexResult, LocalIndexSelection,
};

#[cfg(feature = "syntax-hints")]
pub mod dynamic_sites;

mod archive_observation;
mod verified_navigation;
pub use archive_observation::{IndexedSource, ScanEnd, MAX_OBSERVED_SOURCE_BYTES};

mod maintenance;
pub use maintenance::wal_soft_mib;

mod repository;
pub use repository::ScanAccounting;

mod selected_file_local;
#[cfg(unix)]
pub use selected_file_local::{SelectedAdmission, SelectedWriter};
pub use selected_file_local::SelectedOutcome;
mod repair_derived;
pub use repair_derived::{DerivedRepairInput, DerivedRepairPublication};
