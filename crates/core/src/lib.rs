//! Provider-neutral code graph storage and retrieval.
mod model;
pub use model::*;
mod store;
pub use store::Store;
mod graph;
mod query;
mod search;
pub mod query_syntax;

mod affected;
mod explore_budget;

/// Maximum number of distinct files in one explore response.
pub const MAX_EXPLORE_FILES: usize = 50;

pub use query::{numbered_source, ReadView};

mod source_text;

mod query_cancel;

mod inventory;
