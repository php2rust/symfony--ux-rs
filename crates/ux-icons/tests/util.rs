//! tests/Util/InMemoryIconRegistry.php and InMemoryIconFinder.php: a
//! registry of the icons it is given, a finder of the names it is given.
//!
//! Upstream: symfony/ux-icons tests/Util/InMemoryIconRegistry.php

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use symfony_ux_icons::exception::{Error, IconNotFoundException};
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_finder_interface::{IconFinderInterface, IconNames};
use symfony_ux_icons::icon_registry_interface::IconRegistryInterface;

/// `InMemoryIconRegistry`.
#[derive(Debug, Default)]
pub struct InMemoryIconRegistry {
    icons: RefCell<HashMap<String, Icon>>,
}

impl InMemoryIconRegistry {
    pub fn new(icons: Vec<(&str, Icon)>) -> Self {
        Self {
            icons: RefCell::new(icons.into_iter().map(|(n, i)| (n.to_owned(), i)).collect()),
        }
    }

    pub fn set(&self, name: &str, icon: Icon) {
        self.icons.borrow_mut().insert(name.to_owned(), icon);
    }
}

impl IconRegistryInterface for InMemoryIconRegistry {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        self.icons
            .borrow()
            .get(name)
            .cloned()
            .ok_or_else(|| IconNotFoundException::new(format!("Icon \"{name}\" not found.")).into())
    }
}

/// A registry that counts the calls of `get()`, for the test that
/// checks them with a mock (`expects($this->exactly(3))`).
#[derive(Debug)]
pub struct CountingRegistry {
    pub inner: InMemoryIconRegistry,
    pub gets: &'static Cell<usize>,
}

impl IconRegistryInterface for CountingRegistry {
    fn get(&self, name: &str) -> Result<Icon, Error> {
        self.gets.set(self.gets.get() + 1);
        self.inner.get(name)
    }
}

/// tests/Util/InMemoryIconFinder.php: a finder of the names it is given.
#[derive(Debug, Default)]
pub struct InMemoryIconFinder {
    icons: Vec<String>,
}

impl InMemoryIconFinder {
    pub fn new(icons: &[&str]) -> Self {
        Self {
            icons: icons.iter().map(|&i| i.to_owned()).collect(),
        }
    }
}

impl IconFinderInterface for InMemoryIconFinder {
    fn icons(&self) -> IconNames<'_> {
        Box::new(self.icons.iter().cloned().map(Ok))
    }
}
