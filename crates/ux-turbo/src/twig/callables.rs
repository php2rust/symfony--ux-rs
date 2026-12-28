//! `TwigExtension::getFunctions()`.
//!
//! The functions and the Rust functions that compiled templates call for
//! them. A build script can include this file to compile templates with
//! the extension's callables, so it only uses `twig`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Twig/TwigExtension.php

use twig::callable::DeprecatedCallableInfo;
use twig::util::callable_arguments::Parameter;
use twig::{Attr, TwigCallable};

/// The Rust functions, as compiled templates name them.
const FUNCTIONS: &str = "::symfony_ux_turbo::twig::twig_extension";

/// `[TurboRuntime::class, $method]`.
fn runtime(method: &str) -> String {
    format!("[Symfony\\UX\\Turbo\\Twig\\TurboRuntime, {method}]")
}

/// `$this->$method(...)`.
fn extension(method: &str) -> String {
    format!("[Symfony\\UX\\Turbo\\Twig\\TwigExtension, {method}]")
}

/// A function: its name, PHP callable, Rust function and parameters (the
/// PHP method's, `Environment $env` included: the compiler skips the
/// parameters Twig passes itself).
fn function(name: &str, callable: &str, rust: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::function(name, Some(callable)).rust(&format!("{FUNCTIONS}::{rust}"), parameters)
}

/// An optional string parameter.
fn string_default(name: &str, default: &str) -> Parameter {
    Parameter::with_default(name, Attr::Str(default.as_bytes().to_vec()))
}

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        function(
            "turbo_is_frame_request",
            &runtime("isTurboFrameRequest"),
            "turbo_is_frame_request_function",
            Vec::new(),
        ),
        function(
            "turbo_frame_request_id",
            &runtime("getTurboFrameRequestId"),
            "turbo_frame_request_id_function",
            Vec::new(),
        ),
        function(
            "turbo_stream_from",
            &runtime("renderTurboStreamFrom"),
            "turbo_stream_from_function",
            vec![
                Parameter::required("env"),
                Parameter::required("topics"),
                Parameter::with_default("private", Attr::Bool(false)),
                Parameter::optional_null("transport"),
                Parameter::array_default("attributes"),
                Parameter::optional_null("subscribe"),
            ],
        )
        .needs_environment()
        .safe(&["html"]),
        function(
            "turbo_stream_listen",
            &runtime("renderTurboStreamListen"),
            "turbo_stream_listen_function",
            vec![
                Parameter::required("env"),
                Parameter::required("topic"),
                Parameter::optional_null("transport"),
                Parameter::array_default("options"),
            ],
        )
        .needs_environment()
        .safe(&["html"])
        .deprecated(
            DeprecatedCallableInfo::new("symfony/ux-turbo", "3.1").alternative(
                Some("turbo_stream_from"),
                None,
                None,
            ),
        ),
        function(
            "turbo_exempts_page_from_cache",
            &extension("turboExemptsPageFromCache"),
            "turbo_exempts_page_from_cache_function",
            Vec::new(),
        )
        .safe(&["html"]),
        function(
            "turbo_exempts_page_from_preview",
            &extension("turboExemptsPageFromPreview"),
            "turbo_exempts_page_from_preview_function",
            Vec::new(),
        )
        .safe(&["html"]),
        function(
            "turbo_page_requires_reload",
            &extension("turboPageRequiresReload"),
            "turbo_page_requires_reload_function",
            Vec::new(),
        )
        .safe(&["html"]),
        function(
            "turbo_refreshes_with",
            &extension("turboRefreshesWith"),
            "turbo_refreshes_with_function",
            vec![
                string_default("method", "replace"),
                string_default("scroll", "reset"),
            ],
        )
        .safe(&["html"]),
        function(
            "turbo_refresh_method",
            &extension("turboRefreshMethod"),
            "turbo_refresh_method_function",
            vec![string_default("method", "replace")],
        )
        .safe(&["html"]),
        function(
            "turbo_refresh_scroll",
            &extension("turboRefreshScroll"),
            "turbo_refresh_scroll_function",
            vec![string_default("scroll", "reset")],
        )
        .safe(&["html"]),
    ]
}
