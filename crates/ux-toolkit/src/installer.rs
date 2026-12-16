//! `Symfony\UX\Toolkit\Installer`: installs a recipe and the recipes it
//! depends on into a project.
//!
//! Upstream: none

pub mod diff_highlighter;
pub mod installation_report;
#[expect(clippy::module_inception, reason = "one module per upstream class")]
pub mod installer;
pub mod pool;
pub mod pool_resolver;

pub use diff_highlighter::DiffHighlighter;
pub use installation_report::InstallationReport;
pub use installer::{AskConfirmation, Installer};
pub use pool::Pool;
pub use pool_resolver::PoolResolver;
