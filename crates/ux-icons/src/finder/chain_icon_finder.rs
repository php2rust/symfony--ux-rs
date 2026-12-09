//! Port of `Symfony\UX\Icons\Finder\ChainIconFinder`: the icons of
//! several finders, each name once.
//!
//! Upstream: symfony/ux-icons src/Finder/ChainIconFinder.php

use std::collections::HashSet;

use crate::icon_finder_interface::{IconFinderInterface, IconNames};

/// `ChainIconFinder`.
pub struct ChainIconFinder {
    finders: Vec<Box<dyn IconFinderInterface>>,
}

impl ChainIconFinder {
    /// `new ChainIconFinder($finders)`.
    #[must_use]
    pub fn new(finders: Vec<Box<dyn IconFinderInterface>>) -> Self {
        Self { finders }
    }
}

impl IconFinderInterface for ChainIconFinder {
    fn icons(&self) -> IconNames<'_> {
        let mut seen = HashSet::new();

        Box::new(
            self.finders
                .iter()
                .flat_map(|finder| finder.icons())
                .filter(move |icon| icon.as_ref().map_or(true, |name| seen.insert(name.clone()))),
        )
    }
}
