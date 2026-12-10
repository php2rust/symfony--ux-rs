//! Port of `Symfony\UX\LiveComponent\EventListener\ResetDeterministicIdSubscriber`.
//!
//! Internal: resets the deterministic id calculator after each full
//! "parent" component has finished rendering, so that a child gets the
//! same id when its parent renders again on its own (via Ajax).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/EventListener/ResetDeterministicIdSubscriber.php
#![expect(
    clippy::disallowed_types,
    reason = "the id calculator is one service that its users share (Arc), as PHP shares it"
)]

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_ux_twig_component::component_stack::ComponentStack;
use symfony_ux_twig_component::event::post_render_event::PostRenderEvent;

use crate::twig::deterministic_twig_id_calculator::DeterministicTwigIdCalculator;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\EventListener\\ResetDeterministicIdSubscriber";

/// `final class ResetDeterministicIdSubscriber`.
#[derive(Debug)]
pub struct ResetDeterministicIdSubscriber {
    id_calculator: Arc<DeterministicTwigIdCalculator>,
    component_stack: ComponentStack,
}

impl ResetDeterministicIdSubscriber {
    /// `new ResetDeterministicIdSubscriber($idCalculator, $componentStack)`.
    #[must_use]
    pub const fn new(
        id_calculator: Arc<DeterministicTwigIdCalculator>,
        component_stack: ComponentStack,
    ) -> Self {
        Self {
            id_calculator,
            component_stack,
        }
    }

    /// `onPostRender()`: resets the calculator when no component is
    /// rendering any more.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn on_post_render(&self) -> Result<(), twig::Error> {
        if self.component_stack.current_component()?.is_none() {
            self.id_calculator.reset();
        }
        Ok(())
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(PostRenderEvent::CLASS, Subscription::Method("onPostRender"))]
    }
}

impl Callable for ResetDeterministicIdSubscriber {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onPostRender" => self.on_post_render().map_err(Throwable::from),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ResetDeterministicIdSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
