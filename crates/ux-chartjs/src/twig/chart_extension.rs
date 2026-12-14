//! Port of `Symfony\UX\Chartjs\Twig\ChartExtension`: the `render_chart`
//! Twig function, a `<canvas>` with the chart's Stimulus controller.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-chartjs src/Twig/ChartExtension.php

use std::any::Any;

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_stimulus_bundle::dto::stimulus_attributes::{
    self, array_argument, string_argument, type_error,
};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::{Error, TwigCallable};

use crate::model::chart::{self, Chart};
use crate::twig::callables;

/// The extension's class.
pub const EXTENSION: &str = "Symfony\\UX\\Chartjs\\Twig\\ChartExtension";

/// `ChartExtension`.
///
/// In the bundle, the helper's Twig environment is the environment that
/// renders the templates. [`ChartExtension::default`] gives that without
/// a helper: a template's call uses a helper of the environment that
/// renders it.
#[derive(Debug, Clone, Default)]
pub struct ChartExtension {
    stimulus_helper: Option<StimulusHelper>,
}

impl ChartExtension {
    /// `new ChartExtension($stimulusHelper)`.
    #[must_use]
    pub const fn new(stimulus_helper: StimulusHelper) -> Self {
        Self {
            stimulus_helper: Some(stimulus_helper),
        }
    }

    /// `renderChart($chart, $attributes)`, with the helper, or without
    /// one with a helper of `new Environment(new ArrayLoader())`: merges `attributes` into the
    /// chart's (`array_merge()`), then renders the canvas.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a `data-controller` or another attribute
    /// that is not a scalar, and what `json_encode()` throws for the view.
    pub fn render_chart(&self, chart: &Chart, attributes: &PhpArray) -> Result<PhpString, Error> {
        chart.set_attributes(array_merge(&chart.get_attributes(), attributes));

        let mut controllers = PhpArray::new();
        let data_controller = chart.get_data_controller().map_err(Error::from)?;
        if let Some(data_controller) =
            data_controller.filter(|c| Value::String(c.clone()).is_truthy())
        {
            controllers.insert(Key::from(data_controller), Value::Array(PhpArray::new()));
        }
        controllers.insert(
            "@symfony/ux-chartjs/chart",
            Value::Array(php_value::php_array!["view" => Value::Array(chart.create_view())]),
        );

        let stimulus_attributes = self
            .stimulus_helper
            .clone()
            .unwrap_or_else(|| StimulusHelper::new(None))
            .create_stimulus_attributes();
        for (name, controller_values) in controllers.iter() {
            let values = match controller_values {
                Value::Array(values) => values.clone(),
                _ => PhpArray::new(),
            };
            stimulus_attributes.add_controller(
                &key_bytes(name),
                &values,
                &PhpArray::new(),
                &PhpArray::new(),
            )?;
        }

        let add_attribute = format!("{}::addAttribute", stimulus_attributes::CLASS);
        for (name, value) in chart.get_attributes().iter() {
            let name = key_bytes(name);
            if name == b"data-controller" {
                continue;
            }

            match value {
                Value::Bool(true) => stimulus_attributes.add_attribute(&name, &name)?,
                Value::Bool(false) => {}
                value => {
                    let value = string_argument(&add_attribute, 2, "value", value)?;
                    stimulus_attributes.add_attribute(&name, &value)?;
                }
            }
        }

        let mut canvas = b"<canvas ".to_vec();
        canvas.extend_from_slice(stimulus_attributes.render()?.as_bytes());
        canvas.extend_from_slice(b"></canvas>");
        Ok(PhpString::from(canvas))
    }
}

/// A key as PHP's `string` parameters take it.
fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `array_merge($a, $b)`: string keys of `b` replace `a`'s, int keys are
/// appended and renumbered.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                // a list as long as `isize::MAX` cannot be made here
                let _ = merged.push(value.clone());
            }
            Key::Str(_) => {
                merged.insert(key.clone(), value.clone());
            }
        }
    }
    merged
}

impl Extension for ChartExtension {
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

/// The `render_chart` function: `renderChart(Chart $chart, array
/// $attributes = [])` of the calling environment's extension, with a
/// helper of that environment when the extension has none.
pub fn render_chart_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let method = format!("{EXTENSION}::renderChart");
    let mut arguments = arguments.into_iter();
    let chart = arguments.next().unwrap_or_default();
    let Some(object) = chart.as_object() else {
        return Err(type_error(&method, 1, "chart", chart::CLASS, &chart));
    };
    let Some(chart) = object.downcast_ref::<Chart>() else {
        return Err(type_error(
            &method,
            1,
            "chart",
            chart::CLASS,
            &Value::Object(object.clone()),
        ));
    };
    let attributes = array_argument(&method, 2, "attributes", arguments.next().as_ref())?;

    let extension = call.env.extension(EXTENSION)?;
    let extension = ChartExtension::new(
        extension
            .as_any()
            .and_then(|any| any.downcast_ref::<ChartExtension>())
            .and_then(|extension| extension.stimulus_helper.clone())
            .unwrap_or_else(|| StimulusHelper::new(Some(call.env))),
    );
    Ok(Value::String(extension.render_chart(chart, &attributes)?))
}
