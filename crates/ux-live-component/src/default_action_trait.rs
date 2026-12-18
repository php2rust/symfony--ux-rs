//! Port of `Symfony\UX\LiveComponent\DefaultActionTrait`: a component's
//! default action, the `__invoke()` that runs when the browser re-renders
//! the component without calling a `#[LiveAction]`. It does nothing.
//!
//! `ComponentDefaultActionPass` refuses a live component class that has
//! no `__invoke()`; [`with_default_action`] adds the method to the class
//! metadata of a component that uses the trait.
//!
//! Upstream: symfony/ux-live-component src/DefaultActionTrait.php

use php_value::reflection::{ClassInfo, MethodInfo};

/// `trait DefaultActionTrait`.
pub trait DefaultActionTrait {
    /// `__invoke()`: the default action, a no-op.
    fn invoke(&mut self) {}
}

/// The class metadata of a component that uses the trait: its public
/// `__invoke(): void` added.
#[must_use]
pub fn with_default_action(info: ClassInfo) -> ClassInfo {
    info.method(MethodInfo::new("__invoke").returns("void"))
}
