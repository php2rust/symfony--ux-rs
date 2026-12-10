//! Port of `Symfony\UX\Icons\Finder\ChainIconFinder`: the icons of
//! several finders, each name once.
//!
//! Upstream: symfony/ux-icons src/Finder/ChainIconFinder.php

use std::collections::HashSet;
use std::iter;

use crate::exception::Error;
use crate::icon_finder_interface::{IconFinderInterface, IconNames};

/// The finders a container gives, read again on each `icons()` (PHP
/// iterates the `iterable` each time).
pub type FinderIterable =
    Box<dyn Fn() -> Result<Vec<Box<dyn IconFinderInterface>>, Error> + Send + Sync>;

/// `iterable $finders`: a list, or an iterable read on each `icons()`.
enum Finders {
    List(Vec<Box<dyn IconFinderInterface>>),
    Iterable(FinderIterable),
}

/// `ChainIconFinder`.
pub struct ChainIconFinder {
    finders: Finders,
}

impl ChainIconFinder {
    /// `new ChainIconFinder($finders)`.
    #[must_use]
    pub fn new(finders: Vec<Box<dyn IconFinderInterface>>) -> Self {
        Self {
            finders: Finders::List(finders),
        }
    }

    /// `new ChainIconFinder($finders)` with a lazy iterable (a
    /// container's `tagged_iterator`). The names of each finder it gives
    /// are read when the chain reaches it.
    #[must_use]
    pub fn from_iterable(finders: FinderIterable) -> Self {
        Self {
            finders: Finders::Iterable(finders),
        }
    }
}

impl IconFinderInterface for ChainIconFinder {
    fn icons(&self) -> IconNames<'_> {
        let mut seen = HashSet::new();
        let unique = move |icon: &Result<String, Error>| {
            icon.as_ref().map_or(true, |name| seen.insert(name.clone()))
        };

        match &self.finders {
            Finders::List(finders) => Box::new(
                finders
                    .iter()
                    .flat_map(|finder| finder.icons())
                    .filter(unique),
            ),
            Finders::Iterable(iterable) => match iterable() {
                Ok(finders) => Box::new(
                    finders
                        .into_iter()
                        .flat_map(|finder| finder.icons().collect::<Vec<_>>())
                        .filter(unique),
                ),
                Err(e) => Box::new(iter::once(Err(e))),
            },
        }
    }
}
