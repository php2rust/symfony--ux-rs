//! `VueComponentExtension::getFunctions()`.
//!
//! The callable and the Rust function that compiled templates call for
//! it. It only uses `twig`, so a build script can include it to compile
//! templates with the extension's callables.
//!
//! Upstream: symfony/ux-vue src/Twig/VueComponentExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `getFunctions()`: `vue_component`, `['is_safe' => ['html_attr']]`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function(
            "vue_component",
            Some("[Symfony\\UX\\Vue\\Twig\\VueComponentExtension, renderVueComponent]"),
        )
        .rust(
            "::symfony_ux_vue::twig::vue_component_extension::render_vue_component_function",
            vec![
                Parameter::required("componentName"),
                Parameter::array_default("props"),
            ],
        )
        .safe(&["html_attr"]),
    ]
}
