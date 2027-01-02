//! Port of `Symfony\UX\React\Twig\ReactComponentExtension`: the
//! `react_component()` Twig function, the Stimulus attributes of the
//! `@symfony/ux-react/react` controller for a component.
//!
//! The extension's Stimulus helper is the `stimulus.helper` service,
//! which escapes with the charset of the `twig` service. A template's
//! call uses a helper of the environment that renders it: the same
//! charset, without asking the `twig` service while it renders.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-react src/Twig/ReactComponentExtension.php

use std::any::Any;

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_stimulus_bundle::dependency_injection::service_objects::stimulus_helper_of;
use symfony_stimulus_bundle::dto::stimulus_attributes::{array_argument, string_argument};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{Error, TwigCallable, named_functions};

/// `ReactComponentExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\React\\Twig\\ReactComponentExtension";

/// The Stimulus controller of the components.
const CONTROLLER: &[u8] = b"@symfony/ux-react/react";

/// `class ReactComponentExtension extends AbstractExtension`.
#[derive(Debug, Clone, Default)]
pub struct ReactComponentExtension {
    /// The `stimulus.helper` service; `None` for the helper of the
    /// environment that renders.
    stimulus_helper: Option<Value>,
}

impl ReactComponentExtension {
    /// `new ReactComponentExtension($stimulusHelper)`, with the
    /// `stimulus.helper` service.
    #[must_use]
    pub const fn new(stimulus_helper: Value) -> Self {
        Self {
            stimulus_helper: Some(stimulus_helper),
        }
    }

    /// The Stimulus helper: a helper of `env`, else the service's, else
    /// one with the default charset.
    fn helper(&self, env: Option<&twig::Environment>) -> StimulusHelper {
        if let Some(env) = env {
            return StimulusHelper::new(Some(env));
        }
        self.stimulus_helper
            .as_ref()
            .and_then(stimulus_helper_of)
            .unwrap_or_else(|| StimulusHelper::new(None))
    }

    /// `renderReactComponent($componentName, $props, $options)`.
    ///
    /// # Errors
    ///
    /// What `StimulusAttributes` throws for the values.
    pub fn render_react_component(
        &self,
        component_name: &[u8],
        props: &PhpArray,
        options: &PhpArray,
    ) -> Result<PhpString, Error> {
        self.render(component_name, props, options, None)
    }

    fn render(
        &self,
        component_name: &[u8],
        props: &PhpArray,
        options: &PhpArray,
        env: Option<&twig::Environment>,
    ) -> Result<PhpString, Error> {
        let mut values = PhpArray::new();
        values.insert(
            Key::from("component"),
            Value::String(PhpString::from(component_name)),
        );
        if !props.is_empty() {
            values.insert(Key::from("props"), Value::Array(props.clone()));
        }
        if let Some(Value::Bool(permanent)) = options.get(&Key::from("permanent")) {
            values.insert(Key::from("permanent"), Value::Bool(*permanent));
        }

        let stimulus_attributes = self.helper(env).create_stimulus_attributes();
        stimulus_attributes.add_controller(
            CONTROLLER,
            &values,
            &PhpArray::new(),
            &PhpArray::new(),
        )?;

        stimulus_attributes.render()
    }
}

impl Extension for ReactComponentExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_ux_react::twig::react_component_extension",
            crate::twig::react_component_extension,
            [render_react_component_function]
        )
    }

    /// `getFunctions()`.
    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function(
                "react_component",
                Some(&format!("[{CLASS}, renderReactComponent]")),
            )
            .rust(
                "::symfony_ux_react::twig::react_component_extension::render_react_component_function",
                vec![
                    Parameter::required("componentName"),
                    Parameter::array_default("props"),
                    Parameter::array_default("options"),
                ],
            )
            .safe(&["html_attr"]),
        ]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The `react_component` function.
pub fn render_react_component_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let method = format!("{CLASS}::renderReactComponent");
    let mut arguments = arguments.into_iter();
    let component_name = string_argument(
        &method,
        1,
        "componentName",
        &arguments.next().unwrap_or_default(),
    )?;
    let props = array_argument(&method, 2, "props", arguments.next().as_ref())?;
    let options = array_argument(&method, 3, "options", arguments.next().as_ref())?;
    let extension = call
        .env
        .extension(CLASS)?
        .as_any()
        .and_then(|any| any.downcast_ref::<ReactComponentExtension>())
        .cloned()
        .unwrap_or_default();
    let html = extension.render(&component_name, &props, &options, Some(call.env))?;
    Ok(Value::String(html))
}
