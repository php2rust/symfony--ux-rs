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
use std::ptr;
use std::sync::Mutex;

use php_value::Thrown;
use symfony_ux_twig_component::component_stack::ComponentStack;
use symfony_ux_twig_component::mounted_component::MountedComponentHandle;
use twig::template::current_line;

/// What the calculator remembers.
#[derive(Debug, Default)]
struct State {
    /// `$lineAndFileCounts`.
    line_and_file_counts: HashMap<String, u64>,
    /// `$lastFileAndLine`.
    last_file_and_line: Option<String>,
    /// `$rootComponent`.
    root_component: Option<MountedComponentHandle>,
}

/// `class DeterministicTwigIdCalculator`.
#[derive(Debug, Default)]
pub struct DeterministicTwigIdCalculator {
    component_stack: ComponentStack,
    state: Mutex<State>,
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
    /// `new DeterministicTwigIdCalculator($componentStack)`.
    #[must_use]
    pub fn new(component_stack: ComponentStack) -> Self {
        Self {
            component_stack,
            state: Mutex::default(),
        }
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
        self.reset_when_the_root_component_changes()?;

        let (name, line) = Self::guess_template_info()?;

        let file_and_line = format!("{name}-{line}");
        let mut state = self.state.lock().map_err(|_| poisoned())?;
        state.last_file_and_line = Some(file_and_line.clone());
        let count = state
            .line_and_file_counts
            .entry(file_and_line.clone())
            .or_insert(0);

        let id = format!(
            "live-{}-{}",
            crc32fast::hash(file_and_line.as_bytes()),
            key.map_or_else(|| count.to_string(), str::to_owned)
        );

        if increment {
            *count += 1;
        }
        drop(state);

        Ok(id)
    }

    /// `incrementLastCalculatedId()`: increments the counter of the
    /// file+line of the last calculated id.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` when no id was calculated yet.
    pub fn increment_last_calculated_id(&self) -> Result<(), Thrown> {
        let mut state = self.state.lock().map_err(|_| poisoned())?;
        let Some(file_and_line) = state.last_file_and_line.clone() else {
            return Err(Thrown::new(
                "LogicException",
                "No deterministic id was calculated yet.",
                0,
            ));
        };
        *state.line_and_file_counts.entry(file_and_line).or_insert(0) += 1;
        drop(state);
        Ok(())
    }

    /// `reset()`.
    pub fn reset(&self) {
        // a poisoned lock keeps its state, as a failed call left it
        if let Ok(mut state) = self.state.lock() {
            *state = State::default();
        }
    }

    /// `resetWhenTheRootComponentChanges()`: restarts the counters for each
    /// top-level component, so that rendering it again on its own gives the
    /// same ids.
    fn reset_when_the_root_component_changes(&self) -> Result<(), Thrown> {
        let root_component = self
            .component_stack
            .root_component()
            .map_err(|_| poisoned())?;

        let mut state = self.state.lock().map_err(|_| poisoned())?;
        let same = match (&root_component, &state.root_component) {
            (None, None) => true,
            (Some(root), Some(known)) => ptr::addr_eq(&raw const **root, &raw const **known),
            _ => false,
        };
        if !same {
            state.line_and_file_counts.clear();
            state.root_component = root_component;
        }
        drop(state);
        Ok(())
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
