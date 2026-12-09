//! Port of `Symfony\UX\TwigComponent\EventListener\TwigComponentLoggerListener`:
//! logs each `PreRenderEvent` and `PostRenderEvent` with the time and the
//! memory use, for the data collector.
//!
//! PHP keeps the event objects; here the listener keeps copies of them
//! (the mounted component is the same shared handle). Rust has no
//! `memory_get_usage(true)`: the memory of an entry is 0.
//!
//! Upstream: symfony/ux-twig-component src/EventListener/TwigComponentLoggerListener.php

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};

use crate::event::post_render_event::PostRenderEvent;
use crate::event::pre_render_event::PreRenderEvent;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\EventListener\\TwigComponentLoggerListener";

/// A logged event.
#[derive(Debug, Clone)]
pub enum LoggedEvent {
    /// A `PreRenderEvent`.
    PreRender(PreRenderEvent),
    /// A `PostRenderEvent`.
    PostRender(PostRenderEvent),
}

/// An entry of `getEvents()`: the event, and `[microtime(true),
/// memory_get_usage(true)]`.
pub type LogEntry = (LoggedEvent, (f64, i64));

/// `TwigComponentLoggerListener` (an event subscriber, resettable).
#[derive(Debug, Default)]
pub struct TwigComponentLoggerListener {
    events: Mutex<Vec<LogEntry>>,
}

/// `microtime(true)`.
fn microtime() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

impl TwigComponentLoggerListener {
    /// `new TwigComponentLoggerListener()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                PreRenderEvent::CLASS,
                Subscription::Prioritized("onPreRender", 255),
            ),
            (
                PostRenderEvent::CLASS,
                Subscription::Prioritized("onPostRender", -255),
            ),
        ]
    }

    /// `getEvents()`.
    #[must_use]
    pub fn events(&self) -> Vec<LogEntry> {
        self.events
            .lock()
            .map_or_else(|_| Vec::new(), |events| events.clone())
    }

    /// `onPreRender($event)`.
    pub fn on_pre_render(&self, event: &PreRenderEvent) {
        self.log_event(LoggedEvent::PreRender(event.clone()));
    }

    /// `onPostRender($event)`.
    pub fn on_post_render(&self, event: &PostRenderEvent) {
        self.log_event(LoggedEvent::PostRender(event.clone()));
    }

    /// `reset()`.
    pub fn reset(&self) {
        if let Ok(mut events) = self.events.lock() {
            events.clear();
        }
    }

    fn log_event(&self, event: LoggedEvent) {
        if let Ok(mut events) = self.events.lock() {
            events.push((event, (microtime(), 0)));
        }
    }
}

/// The `TypeError` of a listener method called with another event.
fn type_error(method: &str, class: &str) -> Throwable {
    format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}").into()
}

impl Callable for TwigComponentLoggerListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        match method {
            "onPreRender" => {
                let event = event
                    .downcast_ref::<PreRenderEvent>()
                    .ok_or_else(|| type_error(method, PreRenderEvent::CLASS))?;
                self.on_pre_render(event);
                Ok(())
            }
            "onPostRender" => {
                let event = event
                    .downcast_ref::<PostRenderEvent>()
                    .ok_or_else(|| type_error(method, PostRenderEvent::CLASS))?;
                self.on_post_render(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for TwigComponentLoggerListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
