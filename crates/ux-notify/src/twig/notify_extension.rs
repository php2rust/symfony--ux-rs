//! Port of `Symfony\UX\Notify\Twig\NotifyExtension`: the
//! `stream_notifications()` Twig function, and the function compiled
//! templates call for it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-notify src/Twig/NotifyExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig runtimes are shared by the environment"
)]

use std::any::Any;
use std::rc::Rc;

use php_value::{PhpArray, PhpString, Value};
use symfony_stimulus_bundle::dto::stimulus_attributes::{array_argument, type_error};
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use super::notify_runtime::{CLASS as RUNTIME, NotifyRuntime};

/// `NotifyExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Notify\\Twig\\NotifyExtension";

/// The Rust function compiled templates call.
const FUNCTION: &str = "::symfony_ux_notify::twig::notify_extension::stream_notifications_function";

/// `final class NotifyExtension extends AbstractExtension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NotifyExtension;

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "stream_notifications",
            Some(&format!("[{RUNTIME}, renderStreamNotifications]")),
        )
        .rust(
            FUNCTION,
            vec![
                Parameter::array_default("topics"),
                Parameter::array_default("options"),
            ],
        )
        .safe(&["html"]),
    ]
}

impl Extension for NotifyExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_ux_notify::twig::notify_extension",
            crate::twig::notify_extension,
            [stream_notifications_function]
        )
    }

    fn functions(&self) -> Vec<TwigCallable> {
        functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The `stream_notifications` function.
///
/// # Errors
///
/// A `TypeError` for an argument of the wrong type, and the runtime's
/// errors.
pub fn stream_notifications_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let method = format!("{RUNTIME}::renderStreamNotifications");
    let mut arguments = arguments.into_iter();
    let topics = arguments
        .next()
        .unwrap_or_else(|| Value::Array(PhpArray::default()));
    if !matches!(topics, Value::Array(_) | Value::String(_)) {
        return Err(type_error(&method, 1, "topics", "array|string", &topics));
    }
    let options = array_argument(&method, 2, "options", arguments.next().as_ref())?;
    let runtime: Rc<NotifyRuntime> = call.env.runtime_of::<NotifyRuntime>(RUNTIME)?;
    let rendered = runtime.render_stream_notifications(&topics, &options)?;
    Ok(Value::String(PhpString::from(rendered)))
}
