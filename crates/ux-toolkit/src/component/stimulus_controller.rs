//! `StimulusController`: the file name, identifier and attribute names
//! of a Stimulus controller.
//!
//! Upstream: symfony/ux-toolkit src/Component/StimulusController.php

use symfony_string::{AbstractString, u};

const FILENAME_SUFFIX: &str = "_controller.js";

/// `final class StimulusController`.
#[derive(Debug, Clone, Copy)]
pub struct StimulusController;

/// `(string) u($value)->kebab()`.
fn kebab(value: &str) -> String {
    u(value)
        .kebab()
        .map_or_else(|_| value.to_owned(), |s| s.to_string())
}

impl StimulusController {
    /// `isFilename($filename)`.
    pub fn is_filename(filename: &str) -> bool {
        filename.ends_with(FILENAME_SUFFIX)
    }

    /// `identifier($filename)`: `basename($filename, '_controller.js')`
    /// in kebab case.
    pub fn identifier(filename: &str) -> String {
        let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
        let base = match base.strip_suffix(FILENAME_SUFFIX) {
            Some(stripped) if !stripped.is_empty() => stripped,
            _ => base,
        };
        kebab(base)
    }

    /// `filename($identifier)`.
    pub fn filename(identifier: &str) -> String {
        let snake = u(identifier)
            .snake()
            .map_or_else(|_| identifier.to_owned(), |s| s.to_string());
        format!("{snake}{FILENAME_SUFFIX}")
    }

    /// `valueAttribute($identifier, $value)`.
    pub fn value_attribute(identifier: &str, value: &str) -> String {
        format!("data-{identifier}-{}-value", kebab(value))
    }

    /// `classAttribute($identifier, $class)`.
    pub fn class_attribute(identifier: &str, class: &str) -> String {
        format!("data-{identifier}-{}-class", kebab(class))
    }

    /// `outletAttribute($identifier, $outlet)`.
    pub fn outlet_attribute(identifier: &str, outlet: &str) -> String {
        format!("data-{identifier}-{}-outlet", kebab(outlet))
    }
}
