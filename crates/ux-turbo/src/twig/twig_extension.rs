//! Port of `Symfony\UX\Turbo\Twig\TwigExtension`: the `turbo_*` Twig
//! functions, and the functions that compiled templates call for them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Twig/TwigExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig runtimes are shared by the environment"
)]

use std::any::Any;
use std::rc::Rc;

use php_value::{PhpString, Value};
use symfony_stimulus_bundle::dto::stimulus_attributes::{
    array_argument, nullable_string_argument, string_argument, type_error,
};
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{TwigCallable, named_functions};

use super::callables;
use super::turbo_runtime::{CLASS as RUNTIME, TurboRuntime};
use crate::error::{Error, Result};

/// `TwigExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Turbo\\Twig\\TwigExtension";

/// `TwigExtension::REFRESH_METHOD_REPLACE`.
const REFRESH_METHOD_REPLACE: &str = "replace";
/// `TwigExtension::REFRESH_METHOD_MORPH`.
const REFRESH_METHOD_MORPH: &str = "morph";
/// `TwigExtension::REFRESH_SCROLL_RESET`.
const REFRESH_SCROLL_RESET: &str = "reset";
/// `TwigExtension::REFRESH_SCROLL_PRESERVE`.
const REFRESH_SCROLL_PRESERVE: &str = "preserve";

/// `final class TwigExtension extends AbstractExtension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TwigExtension;

impl Extension for TwigExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_ux_turbo::twig::twig_extension",
            crate::twig::twig_extension,
            [
                turbo_is_frame_request_function,
                turbo_frame_request_id_function,
                turbo_stream_from_function,
                turbo_stream_listen_function,
                turbo_exempts_page_from_cache_function,
                turbo_exempts_page_from_preview_function,
                turbo_page_requires_reload_function,
                turbo_refreshes_with_function,
                turbo_refresh_method_function,
                turbo_refresh_scroll_function
            ]
        )
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

#[expect(
    clippy::unused_self,
    clippy::trivially_copy_pass_by_ref,
    reason = "PHP instance methods of the extension"
)]
impl TwigExtension {
    /// Generates a `<meta>` tag to disable caching of a page.
    #[must_use]
    pub const fn turbo_exempts_page_from_cache(&self) -> &'static str {
        "<meta name=\"turbo-cache-control\" content=\"no-cache\">"
    }

    /// Generates a `<meta>` tag to specify cached version of the page
    /// should not be shown as a preview on regular navigation visits.
    #[must_use]
    pub const fn turbo_exempts_page_from_preview(&self) -> &'static str {
        "<meta name=\"turbo-cache-control\" content=\"no-preview\">"
    }

    /// Generates a `<meta>` tag to force a full page reload.
    #[must_use]
    pub const fn turbo_page_requires_reload(&self) -> &'static str {
        "<meta name=\"turbo-visit-control\" content=\"reload\">"
    }

    /// Generates `<meta>` tags to configure both the refresh method
    /// (`replace` or `morph`) and scroll behavior (`reset` or
    /// `preserve`) for page refreshes.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for another method or scroll.
    pub fn turbo_refreshes_with(&self, method: &str, scroll: &str) -> Result<String> {
        Ok(self.turbo_refresh_method(method)? + &self.turbo_refresh_scroll(scroll)?)
    }

    /// Generates a `<meta>` tag to configure the refresh method
    /// (`replace` or `morph`) for page refreshes.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` If an invalid refresh method is
    /// provided.
    pub fn turbo_refresh_method(&self, method: &str) -> Result<String> {
        if ![REFRESH_METHOD_REPLACE, REFRESH_METHOD_MORPH].contains(&method) {
            return Err(Error::invalid_argument(format!(
                "Invalid refresh option \"{method}\"."
            )));
        }
        Ok(format!(
            "<meta name=\"turbo-refresh-method\" content=\"{method}\">"
        ))
    }

    /// Generates a `<meta>` tag to configure the scroll behavior
    /// (`reset` or `preserve`) for page refreshes.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` If an invalid scroll behavior is
    /// provided.
    pub fn turbo_refresh_scroll(&self, scroll: &str) -> Result<String> {
        if ![REFRESH_SCROLL_RESET, REFRESH_SCROLL_PRESERVE].contains(&scroll) {
            return Err(Error::invalid_argument(format!(
                "Invalid scroll option \"{scroll}\"."
            )));
        }
        Ok(format!(
            "<meta name=\"turbo-refresh-scroll\" content=\"{scroll}\">"
        ))
    }
}

/// A thrown exception as a Twig error.
#[must_use]
pub fn twig_error(error: &Error) -> twig::Error {
    twig::Error::exception(error.class().to_owned(), error.message().to_owned())
}

/// The PHP name of a method.
fn method(class: &str, name: &str) -> String {
    format!("{class}::{name}")
}

/// A string argument, as `string` parameters take it (coercive mode).
fn string(method: &str, position: usize, name: &str, value: &Value) -> R<String> {
    string_argument(method, position, name, value)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// A `?string` argument.
fn nullable_string(method: &str, position: usize, name: &str, value: &Value) -> R<Option<String>> {
    nullable_string_argument(method, position, name, value)
        .map(|bytes| bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
}

/// The runtime of the `turbo_*` functions.
fn runtime(call: &Call<'_>) -> R<Rc<TurboRuntime>> {
    call.env.runtime_of::<TurboRuntime>(RUNTIME)
}

/// A string result.
fn html(string: impl Into<String>) -> Value {
    Value::String(PhpString::from(string.into()))
}

/// The `turbo_is_frame_request` function.
pub fn turbo_is_frame_request_function(call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::Bool(runtime(call)?.is_turbo_frame_request()))
}

/// The `turbo_frame_request_id` function.
pub fn turbo_frame_request_id_function(call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(runtime(call)?
        .get_turbo_frame_request_id()
        .map_or(Value::Null, Value::String))
}

/// The `turbo_stream_from` function.
pub fn turbo_stream_from_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method(RUNTIME, "renderTurboStreamFrom");
    let mut arguments = arguments.into_iter();
    let topics = arguments.next().unwrap_or_default();
    if !matches!(
        topics,
        Value::String(_) | Value::Object(_) | Value::Array(_)
    ) {
        return Err(type_error(&m, 2, "topics", "object|array|string", &topics));
    }
    let private = arguments.next().unwrap_or_default().is_truthy();
    let transport = nullable_string(&m, 4, "transport", &arguments.next().unwrap_or_default())?;
    let attributes = array_argument(&m, 5, "attributes", arguments.next().as_ref())?;
    let subscribe = arguments.next().filter(|subscribe| !subscribe.is_null());
    if let Some(subscribe) = &subscribe
        && !matches!(
            subscribe,
            Value::String(_) | Value::Object(_) | Value::Array(_)
        )
    {
        return Err(type_error(
            &m,
            6,
            "subscribe",
            "object|array|string|null",
            subscribe,
        ));
    }
    let html_string = runtime(call)?
        .render_turbo_stream_from(
            call.env,
            &topics,
            private,
            transport.as_deref(),
            &attributes,
            subscribe.as_ref(),
        )
        .map_err(|e| twig_error(&e))?;
    Ok(html(html_string))
}

/// The `turbo_stream_listen` function.
pub fn turbo_stream_listen_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method(RUNTIME, "renderTurboStreamListen");
    let mut arguments = arguments.into_iter();
    let topic = arguments.next().unwrap_or_default();
    let transport = nullable_string(&m, 3, "transport", &arguments.next().unwrap_or_default())?;
    let options = array_argument(&m, 4, "options", arguments.next().as_ref())?;
    let html_string = runtime(call)?
        .render_turbo_stream_listen(call.env, &topic, transport.as_deref(), options)
        .map_err(|e| twig_error(&e))?;
    Ok(html(html_string))
}

/// The `turbo_exempts_page_from_cache` function.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a Twig function callable"
)]
pub fn turbo_exempts_page_from_cache_function(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(html(TwigExtension.turbo_exempts_page_from_cache()))
}

/// The `turbo_exempts_page_from_preview` function.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a Twig function callable"
)]
pub fn turbo_exempts_page_from_preview_function(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(html(TwigExtension.turbo_exempts_page_from_preview()))
}

/// The `turbo_page_requires_reload` function.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of a Twig function callable"
)]
pub fn turbo_page_requires_reload_function(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(html(TwigExtension.turbo_page_requires_reload()))
}

/// The `method` and `scroll` arguments, with their defaults.
fn refresh_arguments(m: &str, arguments: &[Value], names: &[&str]) -> R<Vec<String>> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            arguments.get(i).map_or_else(
                || {
                    Ok(if *name == "method" {
                        REFRESH_METHOD_REPLACE.to_owned()
                    } else {
                        REFRESH_SCROLL_RESET.to_owned()
                    })
                },
                |value| string(m, i + 1, name, value),
            )
        })
        .collect()
}

/// The `turbo_refreshes_with` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of a Twig function callable"
)]
pub fn turbo_refreshes_with_function(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method(CLASS, "turboRefreshesWith");
    let values = refresh_arguments(&m, &arguments, &["method", "scroll"])?;
    let result = TwigExtension
        .turbo_refreshes_with(&values[0], &values[1])
        .map_err(|e| twig_error(&e))?;
    Ok(html(result))
}

/// The `turbo_refresh_method` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of a Twig function callable"
)]
pub fn turbo_refresh_method_function(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method(CLASS, "turboRefreshMethod");
    let values = refresh_arguments(&m, &arguments, &["method"])?;
    let result = TwigExtension
        .turbo_refresh_method(&values[0])
        .map_err(|e| twig_error(&e))?;
    Ok(html(result))
}

/// The `turbo_refresh_scroll` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of a Twig function callable"
)]
pub fn turbo_refresh_scroll_function(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method(CLASS, "turboRefreshScroll");
    let values = refresh_arguments(&m, &arguments, &["scroll"])?;
    let result = TwigExtension
        .turbo_refresh_scroll(&values[0])
        .map_err(|e| twig_error(&e))?;
    Ok(html(result))
}
