//! The path configuration of the native apps: its settings and its rules.
//!
//! Upstream: none

#[expect(
    clippy::module_inception,
    reason = "upstream's src/Configuration/Configuration.php"
)]
mod configuration;
mod rule;

pub use configuration::{CLASS as CONFIGURATION_CLASS, Configuration};
pub use rule::{CLASS as RULE_CLASS, Rule};
