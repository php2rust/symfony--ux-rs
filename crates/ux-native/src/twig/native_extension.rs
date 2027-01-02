//! Port of `Symfony\UX\Native\Twig\NativeExtension`: the `ux_is_native()`
//! Twig function, true for the requests of the native apps (the
//! `_ux_is_native` attribute [`NativeListener`] sets).
//!
//! [`NativeListener`]: crate::event_listener::NativeListener
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Twig/NativeExtension.php

use std::any::Any;

use php_value::Value;
use symfony_http_foundation::request_stack::RequestStack;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{TwigCallable, named_functions};

use crate::event_listener::native_listener::NATIVE_ATTRIBUTE;

/// `NativeExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\Twig\\NativeExtension";

/// `class NativeExtension extends AbstractExtension`.
#[derive(Debug, Clone)]
pub struct NativeExtension {
    request_stack: RequestStack,
}

impl NativeExtension {
    /// `new NativeExtension($requestStack)`.
    #[must_use]
    pub const fn new(request_stack: RequestStack) -> Self {
        Self { request_stack }
    }

    /// `isNative()`.
    #[must_use]
    pub fn is_native(&self) -> bool {
        let Some(request) = self.request_stack.get_current_request() else {
            return false;
        };

        request.with(|request| {
            request
                .attributes()
                .get(NATIVE_ATTRIBUTE, Value::Bool(false))
                .is_truthy()
        })
    }
}

impl Extension for NativeExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_ux_native::twig::native_extension",
            crate::twig::native_extension,
            [ux_is_native_function]
        )
    }

    /// `getFunctions()`.
    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("ux_is_native", Some(&format!("[{CLASS}, isNative]"))).rust(
                "::symfony_ux_native::twig::native_extension::ux_is_native_function",
                Vec::new(),
            ),
        ]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The `ux_is_native` function: `$this->isNative()` of the environment's
/// extension.
///
/// # Errors
///
/// The environment has no `NativeExtension`.
pub fn ux_is_native_function(call: &Call<'_>, _arguments: Vec<Value>) -> R {
    let extension = call.env.extension(CLASS)?;
    let is_native = extension
        .as_any()
        .and_then(|any| any.downcast_ref::<NativeExtension>())
        .is_some_and(NativeExtension::is_native);
    Ok(Value::Bool(is_native))
}
