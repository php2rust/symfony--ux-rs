//! The CSS tree of the engine, and the passes over it.
//!
//! Upstream: none

pub mod merge_rules;
pub mod optimizer;
pub mod root;

pub use root::{NodeId, NodeKind, Root};
