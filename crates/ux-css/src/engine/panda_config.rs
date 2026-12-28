//! Port of `Symfony\UX\Css\Engine\PandaConfig` (internal): Panda's default
//! presets, `preset-base` and `preset-panda` without their tokens, merged
//! with a project config.
//!
//! The merge follows `mergeConfigs()` (packages/config/src/merge-config.ts)
//! on the keys a project can set: a project condition is added or replaces
//! the default one, a project utility is added or merged into the default
//! one, a project theme key replaces the default one.
//!
//! Upstream: symfony/ux-css src/Engine/PandaConfig.php

use php_value::{PhpArray, Value};

use crate::{php, resources};

/// `create()`.
#[must_use]
pub fn create(project: &PhpArray) -> PhpArray {
    let preset: &PhpArray = &resources::PANDA_PRESET;
    let mut utilities = php::get_array(preset, "utilities")
        .cloned()
        .unwrap_or_default();
    for (name, utility) in php::get_array(project, "utilities").into_iter().flatten() {
        let default = utilities.get(name).and_then(Value::as_array);
        let mut merged = default.cloned().unwrap_or_default();
        for (key, value) in utility.as_array().into_iter().flatten() {
            merged.insert(key.clone(), value.clone());
        }
        utilities.insert(name.clone(), Value::Array(merged));
    }
    let with_defaults = |key: &str| {
        let mut section = php::get_array(project, key).cloned().unwrap_or_default();
        if let Some(defaults) = php::get_array(preset, key) {
            section.union(defaults);
        }
        Value::Array(section)
    };

    let mut config = preset.clone();
    config.insert("utilities", Value::Array(utilities));
    config.insert("conditions", with_defaults("conditions"));
    config.insert("theme", with_defaults("theme"));
    config.insert(
        "preflight",
        php::get(project, "preflight")
            .cloned()
            .unwrap_or(Value::Bool(false)),
    );
    config
}
