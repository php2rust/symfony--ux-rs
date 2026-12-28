//! `Symfony\UX\Toolkit\Installer`: installs a recipe and the recipes it
//! depends on into a project.
//!
//! Upstream: none

pub mod component_name_rewriter;
pub mod diff_highlighter;
pub mod installation_directories;
pub mod installation_report;
#[expect(clippy::module_inception, reason = "one module per upstream class")]
pub mod installer;
pub mod pool;
pub mod pool_resolver;
pub mod stimulus_identifier_rewriter;

pub use component_name_rewriter::ComponentNameRewriter;
pub use diff_highlighter::DiffHighlighter;
pub use installation_directories::InstallationDirectories;
pub use installation_report::InstallationReport;
pub use installer::{AskConfirmation, Installer};
pub use pool::Pool;
pub use pool_resolver::PoolResolver;
pub use stimulus_identifier_rewriter::StimulusIdentifierRewriter;
