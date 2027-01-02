//! Port of `Symfony\UX\Chartjs\Twig\ChartExtension`: the `render_chart()`
//! Twig function.
//!
//! `renderChart()` adds the given attributes to the chart's (it changes
//! the chart), and renders a `<canvas>` with the chart's view as the
//! value of the `@symfony/ux-chartjs/chart` Stimulus controller, after
//! the chart's own `data-controller`.
//!
//! The extension's Stimulus helper is the `stimulus.helper` service,
//! which escapes with the charset of the `twig` service. A template's
//! call uses a helper of the environment that renders it: the same
//! charset, without asking the `twig` service while it renders.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-chartjs src/Twig/ChartExtension.php

use std::any::Any;

use php_value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_stimulus_bundle::dependency_injection::service_objects::stimulus_helper_of;
use symfony_stimulus_bundle::dto::stimulus_attributes::{
    self, array_argument, string_argument, type_error,
};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{Error, TwigCallable, named_functions};

use crate::model::chart::{self, Chart};

/// `ChartExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Chartjs\\Twig\\ChartExtension";

/// The Stimulus controller of the chart.
const CONTROLLER: &str = "@symfony/ux-chartjs/chart";

/// `class ChartExtension extends AbstractExtension`.
#[derive(Debug, Clone, Default)]
pub struct ChartExtension {
    /// The `stimulus.helper` service; `None` for the helper of the
    /// environment that renders.
    stimulus_helper: Option<Value>,
}

impl ChartExtension {
    /// `new ChartExtension($stimulusHelper)`, with the `stimulus.helper`
    /// service.
    #[must_use]
    pub const fn new(stimulus_helper: Value) -> Self {
        Self {
            stimulus_helper: Some(stimulus_helper),
        }
    }

    /// The Stimulus helper: the service's, else a helper of `env`, else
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

    /// `renderChart($chart, $attributes)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError`s for a `data-controller` or an attribute value
    /// that is not a string (after coercion).
    pub fn render_chart(&self, chart: &Chart, attributes: &PhpArray) -> Result<PhpString, Error> {
        self.render(chart, attributes, None)
    }

    fn render(
        &self,
        chart: &Chart,
        attributes: &PhpArray,
        env: Option<&twig::Environment>,
    ) -> Result<PhpString, Error> {
        // array_merge(): string keys are replaced, int keys renumbered
        let mut merged = PhpArray::new();
        for (key, value) in chart.get_attributes().iter().chain(attributes.iter()) {
            match key {
                Key::Int(_) => {
                    merged.push(value.clone()).map_err(|_| {
                        Error::exception(
                            "Error",
                            "Cannot add element to the array as the next element is already occupied",
                        )
                    })?;
                }
                Key::Str(_) => {
                    merged.insert(key.clone(), value.clone());
                }
            }
        }
        chart.set_attributes(merged);

        let mut controllers = PhpArray::new();
        if let Some(data_controller) = chart.get_data_controller()?
            && !data_controller.as_bytes().is_empty()
            && data_controller.as_bytes() != b"0"
        {
            controllers.insert(Key::from(data_controller), Value::Array(PhpArray::new()));
        }
        controllers.insert(
            Key::from(CONTROLLER),
            Value::Array(php_array!["view" => chart.create_view()]),
        );

        let stimulus_attributes = self.helper(env).create_stimulus_attributes();
        let add_controller = format!("{}::addController", stimulus_attributes::CLASS);
        for (name, controller_values) in controllers.iter() {
            let values = array_argument(
                &add_controller,
                2,
                "controllerValues",
                Some(controller_values),
            )?;
            stimulus_attributes.add_controller(
                &key_bytes(name),
                &values,
                &PhpArray::new(),
                &PhpArray::new(),
            )?;
        }

        let add_attribute = format!("{}::addAttribute", stimulus_attributes::CLASS);
        for (name, value) in chart.get_attributes().iter() {
            if matches!(name, Key::Str(s) if s.as_bytes() == b"data-controller") {
                continue;
            }
            let name = key_bytes(name);
            match value {
                Value::Bool(true) => stimulus_attributes.add_attribute(&name, &name)?,
                Value::Bool(false) => {}
                other => {
                    let value = string_argument(&add_attribute, 2, "value", other)?;
                    stimulus_attributes.add_attribute(&name, &value)?;
                }
            }
        }

        let mut html = b"<canvas ".to_vec();
        html.extend_from_slice(stimulus_attributes.render()?.as_bytes());
        html.extend_from_slice(b"></canvas>");
        Ok(PhpString::from(html))
    }
}

/// A key as the string PHP gives it.
fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

impl Extension for ChartExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_ux_chartjs::twig::chart_extension",
            crate::twig::chart_extension,
            [render_chart_function]
        )
    }

    /// `getFunctions()`.
    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("render_chart", Some(&format!("[{CLASS}, renderChart]")))
                .rust(
                    "::symfony_ux_chartjs::twig::chart_extension::render_chart_function",
                    vec![
                        Parameter::required("chart"),
                        Parameter::array_default("attributes"),
                    ],
                )
                .safe(&["html"]),
        ]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The `render_chart` function.
pub fn render_chart_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let method = format!("{CLASS}::renderChart");
    let mut arguments = arguments.into_iter();
    let chart = arguments.next().unwrap_or_default();
    let Some(object) = chart.as_object() else {
        return Err(type_error(&method, 1, "chart", chart::CLASS, &chart));
    };
    let Some(chart_object) = object.downcast_ref::<Chart>() else {
        return Err(type_error(&method, 1, "chart", chart::CLASS, &chart));
    };
    let attributes = array_argument(&method, 2, "attributes", arguments.next().as_ref())?;
    let extension = call
        .env
        .extension(CLASS)?
        .as_any()
        .and_then(|any| any.downcast_ref::<ChartExtension>())
        .cloned()
        .unwrap_or_default();
    let html = extension.render(chart_object, &attributes, Some(call.env))?;
    Ok(Value::String(html))
}
