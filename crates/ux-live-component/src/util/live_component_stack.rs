//! Port of `Symfony\UX\LiveComponent\Util\LiveComponentStack` (internal):
//! the twig-component `ComponentStack`, with the current live component.
//!
//! Upstream extends `ComponentStack` and decorates the stack it is
//! given; here the stack is borrowed from its owner (the
//! `ComponentRenderer`).
//! "Has `#[AsLiveComponent]`" is
//! [`LiveComponentClass::as_live_component`] of the class declared with
//! [`register_live_component_class`](crate::metadata::live_component_metadata_factory::register_live_component_class).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/LiveComponentStack.php

use std::collections::HashMap;
use std::sync::Mutex;

use symfony_ux_twig_component::component_stack::ComponentStack;
use symfony_ux_twig_component::mounted_component::MountedComponentHandle;
use twig::Error;

use crate::attribute::LiveComponentClass;
use crate::metadata::live_component_metadata_factory::live_component_class;

/// `final class LiveComponentStack extends ComponentStack`.
#[derive(Debug)]
pub struct LiveComponentStack<'a> {
    component_stack: &'a ComponentStack,
    /// `$cacheLiveComponents`: by class name.
    cache_live_components: Mutex<HashMap<String, bool>>,
}

/// `isLiveComponent($classname)`.
fn is_live_component(classname: &str) -> bool {
    live_component_class(classname).is_some_and(|class: LiveComponentClass| class.as_live_component)
}

impl<'a> LiveComponentStack<'a> {
    /// `new LiveComponentStack($componentStack)`.
    #[must_use]
    pub fn new(component_stack: &'a ComponentStack) -> Self {
        Self {
            component_stack,
            cache_live_components: Mutex::default(),
        }
    }

    /// `getCurrentLiveComponent()`: the nearest component being rendered
    /// whose class is a live component.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn current_live_component(&self) -> Result<Option<MountedComponentHandle>, Error> {
        let components = self.component_stack.components_from_current()?;
        let mut cache = self.cache_live_components.lock().map_err(|_| {
            Error::exception("Error", "The LiveComponentStack state is not available")
        })?;
        let current = components.into_iter().find(|mounted_component| {
            let component_class = mounted_component.component().class().to_owned();
            *cache
                .entry(component_class)
                .or_insert_with_key(|class| is_live_component(class))
        });
        drop(cache);

        Ok(current)
    }

    /// `getCurrentComponent()`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn current_component(&self) -> Result<Option<MountedComponentHandle>, Error> {
        self.component_stack.current_component()
    }

    /// `getParentComponent()`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn parent_component(&self) -> Result<Option<MountedComponentHandle>, Error> {
        self.component_stack.parent_component()
    }

    /// `hasParentComponent()`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn has_parent_component(&self) -> Result<bool, Error> {
        self.component_stack.has_parent_component()
    }
}
