//! Port of `Symfony\UX\Css\Engine\AtomicStyle` (internal): Panda's
//! `AtomicStyleResult`, one class and the style object that renders it.
//!
//! Upstream: symfony/ux-css src/Engine/AtomicStyle.php

use php_value::PhpArray;

use crate::engine::condition::Condition;
use crate::engine::style_entry::StyleEntry;

/// `AtomicStyle`.
#[derive(Debug, Clone)]
pub struct AtomicStyle {
    /// `$entry`.
    pub entry: StyleEntry,
    /// `$className`: escaped for a selector.
    pub class_name: String,
    /// `$htmlClass`: the class as written in the HTML `class` attribute:
    /// not escaped, with `!` when important.
    pub html_class: String,
    /// `$conditions`; no conditions are upstream's `null`.
    pub conditions: Vec<Condition>,
    /// `$result`: nested style object, rooted at the class selector.
    pub result: PhpArray,
}
