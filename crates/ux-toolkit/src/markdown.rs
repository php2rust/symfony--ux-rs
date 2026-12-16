//! `Symfony\UX\Toolkit\Markdown`: the Toolkit's league/commonmark
//! extensions (alerts, tabs, popovers, live code previews) and the
//! options of a fenced code block.
//!
//! Upstream: none

pub mod code_options;
pub mod extension;
pub mod preview_tabs_builder;
pub mod preview_url_generator;
mod twig;

pub use code_options::CodeOptions;
pub use preview_tabs_builder::PreviewTabsBuilder;
pub use preview_url_generator::PreviewUrlGenerator;
