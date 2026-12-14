//! Port of `Symfony\UX\Vue\Twig\VueComponentExtension`: the
//! `vue_component` Twig function, the Stimulus attributes that render a
//! Vue component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-vue src/Twig/VueComponentExtension.php

use std::any::Any;

use php_value::{PhpArray, PhpString, Value};
use symfony_stimulus_bundle::dto::stimulus_attributes::{array_argument, string_argument};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::{Error, TwigCallable};

use crate::twig::callables;

/// The extension's class.
pub const EXTENSION: &str = "Symfony\\UX\\Vue\\Twig\\VueComponentExtension";

/// `VueComponentExtension` (`@final`).
///
/// In the bundle, the helper's Twig environment is the environment that
/// renders the templates. [`VueComponentExtension::default`] gives that
/// without a helper: a template's call uses a helper of the environment
/// that renders it.
#[derive(Debug, Clone, Default)]
pub struct VueComponentExtension {
    stimulus_helper: Option<StimulusHelper>,
}

impl VueComponentExtension {
    /// `new VueComponentExtension($stimulusHelper)`.
    #[must_use]
    pub const fn new(stimulus_helper: StimulusHelper) -> Self {
        Self {
            stimulus_helper: Some(stimulus_helper),
        }
    }

    /// `renderVueComponent($componentName, $props)`, with the helper, or
    /// without one with a helper of `new Environment(new ArrayLoader())`:
    /// the `component` value, and the `props` value when there are props.
    ///
    /// # Errors
    ///
    /// What `json_encode()` throws for a prop.
    pub fn render_vue_component(
        &self,
        component_name: &[u8],
        props: &PhpArray,
    ) -> Result<PhpString, Error> {
        let mut params = PhpArray::new();
        params.insert("component", Value::String(PhpString::from(component_name)));
        if !props.is_empty() {
            params.insert("props", Value::Array(props.clone()));
        }

        let stimulus_attributes = self
            .stimulus_helper
            .clone()
            .unwrap_or_else(|| StimulusHelper::new(None))
            .create_stimulus_attributes();
        stimulus_attributes.add_controller(
            b"@symfony/ux-vue/vue",
            &params,
            &PhpArray::new(),
            &PhpArray::new(),
        )?;

        stimulus_attributes.render()
    }
}

impl Extension for VueComponentExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The `vue_component` function: `renderVueComponent(string
/// $componentName, array $props = [])` of the calling environment's
/// extension, with a helper of that environment when the extension has
/// none.
pub fn render_vue_component_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let method = format!("{EXTENSION}::renderVueComponent");
    let mut arguments = arguments.into_iter();
    let component_name = string_argument(
        &method,
        1,
        "componentName",
        &arguments.next().unwrap_or_default(),
    )?;
    let props = array_argument(&method, 2, "props", arguments.next().as_ref())?;

    let extension = call.env.extension(EXTENSION)?;
    let extension = VueComponentExtension::new(
        extension
            .as_any()
            .and_then(|any| any.downcast_ref::<VueComponentExtension>())
            .and_then(|extension| extension.stimulus_helper.clone())
            .unwrap_or_else(|| StimulusHelper::new(Some(call.env))),
    );
    Ok(Value::String(
        extension.render_vue_component(&component_name, &props)?,
    ))
}
