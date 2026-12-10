//! Port of `Symfony\UX\LiveComponent\Twig\DeterministicTwigIdCalculator`
//! (internal): a unique and deterministic id for the Twig line that is
//! rendering.
//!
//! Upstream finds the template from `debug_backtrace()` and its line from
//! the template's debug info; twig-rs gives both
//! ([`twig::template::current_line`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Twig/DeterministicTwigIdCalculator.php

use std::collections::HashMap;
use std::sync::Mutex;

use php_value::Thrown;
use twig::template::current_line;

/// `class DeterministicTwigIdCalculator`.
#[derive(Debug, Default)]
pub struct DeterministicTwigIdCalculator {
    line_and_file_counts: Mutex<HashMap<String, u64>>,
}

/// The error for a lock that a panic left poisoned.
fn poisoned() -> Thrown {
    Thrown::new(
        "Error",
        "The DeterministicTwigIdCalculator state is not available",
        0,
    )
}

impl DeterministicTwigIdCalculator {
    /// `new DeterministicTwigIdCalculator()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `calculateDeterministicId($increment, $key)`: `live-<crc32 of
    /// "name-line">-<key, or the count of ids of that line so far>`.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` when no template is rendering, or when
    /// its line is not known.
    pub fn calculate_deterministic_id(
        &self,
        increment: bool,
        key: Option<&str>,
    ) -> Result<String, Thrown> {
        let (name, line) = Self::guess_template_info()?;

        let file_and_line = format!("{name}-{line}");
        let mut counts = self.line_and_file_counts.lock().map_err(|_| poisoned())?;
        let count = counts.entry(file_and_line.clone()).or_insert(0);

        let id = format!(
            "live-{}-{}",
            crc32fast::hash(file_and_line.as_bytes()),
            key.map_or_else(|| count.to_string(), str::to_owned)
        );

        if increment {
            *count += 1;
        }
        drop(counts);

        Ok(id)
    }

    /// `reset()`.
    pub fn reset(&self) {
        // a poisoned lock keeps its state, as a failed call left it
        if let Ok(mut counts) = self.line_and_file_counts.lock() {
            counts.clear();
        }
    }

    /// `guessTemplateInfo()`: the name of the template that is rendering
    /// and the line of its statement.
    fn guess_template_info() -> Result<(String, i64), Thrown> {
        let Some((template, line)) = current_line() else {
            return Err(Thrown::new(
                "LogicException",
                "Could not determine template while generating deterministic id.",
                0,
            ));
        };
        let name = String::from_utf8_lossy(template.name()).into_owned();
        if line < 0 {
            return Err(Thrown::new(
                "LogicException",
                format!(
                    "Could not find line number in template \"{name}\" while generating deterministic id."
                ),
                0,
            ));
        }

        Ok((name, line))
    }
}
