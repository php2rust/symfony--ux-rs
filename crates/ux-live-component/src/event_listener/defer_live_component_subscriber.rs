//! Port of `Symfony\UX\LiveComponent\EventListener\DeferLiveComponentSubscriber`.
//!
//! It takes the `loading`, `loading-template` and `loading-tag`
//! attributes of a live component, and renders a deferred or lazy
//! component with the `@LiveComponent/deferred.html.twig` placeholder.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/EventListener/DeferLiveComponentSubscriber.php

use php_value::array::Key;
use php_value::{PhpString, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_ux_twig_component::event::post_mount_event::PostMountEvent;
use symfony_ux_twig_component::event::pre_render_event::PreRenderEvent;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\EventListener\\DeferLiveComponentSubscriber";

const DEFAULT_LOADING_TAG: &str = "div";

/// `self::DEFAULT_LOADING_TEMPLATE`: `null`.
const DEFAULT_LOADING_TEMPLATE: Value = Value::Null;

/// `final class DeferLiveComponentSubscriber`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DeferLiveComponentSubscriber;

/// `in_array($value, ['defer', 'lazy'], true)`.
fn is_defer_or_lazy(value: &Value) -> bool {
    matches!(value, Value::String(s) if s.as_bytes() == b"defer" || s.as_bytes() == b"lazy")
}

impl DeferLiveComponentSubscriber {
    /// `new DeferLiveComponentSubscriber()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (PostMountEvent::CLASS, Subscription::Method("onPostMount")),
            (PreRenderEvent::CLASS, Subscription::Method("onPreRender")),
        ]
    }

    /// `onPostMount($event)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a `loading` value that is not
    /// scalar, or not `defer` or `lazy`.
    #[expect(clippy::unused_self, reason = "PHP's instance listener method")]
    pub fn on_post_mount(self, event: &mut PostMountEvent) -> Result<(), Thrown> {
        let mut data = event.data().clone();
        let live = event.metadata().map_or(Value::Bool(false), |metadata| {
            metadata.get("live", Value::Bool(false))
        });
        if !live.is_truthy() {
            // Not a live component
            return Ok(());
        }

        let loading_key = Key::from("loading");
        if let Some(loading) = data.get(&loading_key) {
            // Ignored values: false / null / ''
            if loading.is_truthy() {
                if !matches!(
                    loading,
                    Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
                ) {
                    return Err(Thrown::new(
                        "InvalidArgumentException",
                        format!(
                            "The \"loading\" attribute value must be scalar, \"{}\" passed.",
                            loading.debug_type()
                        ),
                        0,
                    ));
                }
                if !is_defer_or_lazy(loading) {
                    let value = loading.to_php_string().unwrap_or_default();
                    return Err(Thrown::new(
                        "InvalidArgumentException",
                        format!(
                            "Invalid \"loading\" attribute value \"{}\". Accepted values: \"defer\" and \"lazy\".",
                            value.to_string_lossy()
                        ),
                        0,
                    ));
                }
                event.add_extra_metadata(b"loading", loading.clone());
            }
            data.remove(&loading_key);
        }

        for key in ["loading-template", "loading-tag"] {
            let key = Key::from(key);
            if let Some(value) = data.remove(&key) {
                event.add_extra_metadata(&key.bytes(), value);
            }
        }

        event.set_data(data);

        Ok(())
    }

    /// `onPreRender($event)`.
    ///
    /// # Errors
    ///
    /// What reading the mounted component's extra metadata throws.
    #[expect(clippy::unused_self, reason = "PHP's instance listener method")]
    pub fn on_pre_render(self, event: &mut PreRenderEvent) -> Result<(), Thrown> {
        let mounted_component = event.mounted_component().clone();

        if !mounted_component
            .has_extra_metadata(b"loading")
            .map_err(thrown)?
        {
            return Ok(());
        }
        let loading = mounted_component
            .extra_metadata(b"loading")
            .map_err(thrown)?;
        if !is_defer_or_lazy(&loading) {
            return Ok(());
        }

        let component_template = event.template().clone();
        event.set_template(PhpString::from("@LiveComponent/deferred.html.twig"), None);

        let mut variables = event.variables().clone();
        variables.insert("loadingTemplate", DEFAULT_LOADING_TEMPLATE);
        variables.insert("loadingTag", Value::from(DEFAULT_LOADING_TAG));
        variables.insert("loading", loading);

        if mounted_component
            .has_extra_metadata(b"loading-template")
            .map_err(thrown)?
        {
            let value = mounted_component
                .extra_metadata(b"loading-template")
                .map_err(thrown)?;
            variables.insert("loadingTemplate", value);
        }

        if mounted_component
            .has_extra_metadata(b"loading-tag")
            .map_err(thrown)?
        {
            let value = mounted_component
                .extra_metadata(b"loading-tag")
                .map_err(thrown)?;
            variables.insert("loadingTag", value);
        }

        variables.insert("componentTemplate", Value::String(component_template));

        event.set_variables(variables);

        Ok(())
    }
}

/// A twig-component error as the PHP exception it stands for.
#[expect(
    clippy::needless_pass_by_value,
    reason = "used as a map_err() argument"
)]
fn thrown(error: twig::Error) -> Thrown {
    Thrown::new(error.class(), error.message().to_vec(), 0)
}

/// The `TypeError` of a listener method called with another event.
fn type_error(method: &str, class: &str) -> Throwable {
    format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}").into()
}

impl Callable for DeferLiveComponentSubscriber {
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
            "onPostMount" => {
                let event = event
                    .downcast_mut::<PostMountEvent>()
                    .ok_or_else(|| type_error(method, PostMountEvent::CLASS))?;
                self.on_post_mount(event).map_err(Throwable::from)
            }
            "onPreRender" => {
                let event = event
                    .downcast_mut::<PreRenderEvent>()
                    .ok_or_else(|| type_error(method, PreRenderEvent::CLASS))?;
                self.on_pre_render(event).map_err(Throwable::from)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for DeferLiveComponentSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
