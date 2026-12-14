//! Port of `Symfony\UX\React\Twig\ReactComponentExtension`: the
//! `react_component` Twig function, the Stimulus attributes that render a
//! React component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-react src/Twig/ReactComponentExtension.php

use std::any::Any;

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_stimulus_bundle::dto::stimulus_attributes::{array_argument, string_argument};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::{Error, TwigCallable};

use crate::twig::callables;

/// The extension's class.
pub const EXTENSION: &str = "Symfony\\UX\\React\\Twig\\ReactComponentExtension";

/// `ReactComponentExtension` (`@final`).
///
/// In the bundle, the helper's Twig environment is the environment that
/// renders the templates. [`ReactComponentExtension::default`] gives that
/// without a helper: a template's call uses a helper of the environment
/// that renders it.
#[derive(Debug, Clone, Default)]
pub struct ReactComponentExtension {
    stimulus_helper: Option<StimulusHelper>,
}

impl ReactComponentExtension {
    /// `new ReactComponentExtension($stimulusHelper)`.
    #[must_use]
    pub const fn new(stimulus_helper: StimulusHelper) -> Self {
        Self {
            stimulus_helper: Some(stimulus_helper),
        }
    }

    /// `renderReactComponent($componentName, $props, $options)`, with the
    /// helper, or without one with a helper of `new Environment(new
    /// ArrayLoader())`: the `component` value, the `props` value when
    /// there are props, and the `permanent` value when the `permanent`
    /// option is a bool.
    ///
    /// # Errors
    ///
    /// What `json_encode()` throws for a prop.
    pub fn render_react_component(
        &self,
        component_name: &[u8],
        props: &PhpArray,
        options: &PhpArray,
    ) -> Result<PhpString, Error> {
        let mut values = PhpArray::new();
        values.insert("component", Value::String(PhpString::from(component_name)));
        if !props.is_empty() {
            values.insert("props", Value::Array(props.clone()));
        }
        if !options.is_empty()
            && let Some(Value::Bool(permanent)) = options.get(&Key::from("permanent"))
        {
            values.insert("permanent", Value::Bool(*permanent));
        }

        let stimulus_attributes = self
            .stimulus_helper
            .clone()
            .unwrap_or_else(|| StimulusHelper::new(None))
            .create_stimulus_attributes();
        stimulus_attributes.add_controller(
            b"@symfony/ux-react/react",
            &values,
            &PhpArray::new(),
            &PhpArray::new(),
        )?;

        stimulus_attributes.render()
    }
}

impl Extension for ReactComponentExtension {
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

/// The `react_component` function.
///
/// Calls `renderReactComponent(string $componentName, array $props = [],
/// array $options = [])` of the calling environment's extension, with a
/// helper of that environment when the extension has none.
pub fn render_react_component_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let method = format!("{EXTENSION}::renderReactComponent");
    let mut arguments = arguments.into_iter();
    let component_name = string_argument(
        &method,
        1,
        "componentName",
        &arguments.next().unwrap_or_default(),
    )?;
    let props = array_argument(&method, 2, "props", arguments.next().as_ref())?;
    let options = array_argument(&method, 3, "options", arguments.next().as_ref())?;

    let extension = call.env.extension(EXTENSION)?;
    let extension = ReactComponentExtension::new(
        extension
            .as_any()
            .and_then(|any| any.downcast_ref::<ReactComponentExtension>())
            .and_then(|extension| extension.stimulus_helper.clone())
            .unwrap_or_else(|| StimulusHelper::new(Some(call.env))),
    );
    Ok(Value::String(extension.render_react_component(
        &component_name,
        &props,
        &options,
    )?))
}
