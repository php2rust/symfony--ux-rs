//! Port of `Symfony\UX\Chartjs\Builder\ChartBuilder`: makes [`Chart`]s.
//!
//! The builder is a PHP object ([`PhpObject`]), the `chartjs.builder`
//! service: `createChart()` gives a new `Chart` object.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-chartjs src/Builder/ChartBuilder.php

use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::builder::chart_builder_interface::{self, ChartBuilderInterface};
use crate::model::chart::Chart;

/// `ChartBuilder::class`.
pub const CLASS: &str = "Symfony\\UX\\Chartjs\\Builder\\ChartBuilder";

/// `final class ChartBuilder implements ChartBuilderInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ChartBuilder;

impl ChartBuilderInterface for ChartBuilder {
    fn create_chart(&self, r#type: PhpString) -> Chart {
        Chart::new(r#type)
    }
}

impl PhpObject for ChartBuilder {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(chart_builder_interface::CLASS)
    }

    fn methods(&self) -> Vec<String> {
        vec!["createChart".to_owned()]
    }

    /// `createChart(string $type)`, with PHP's coercion of a scalar.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("createChart") {
            return None;
        }
        let r#type = match arguments.first() {
            Some(Value::String(s)) => Ok(s.clone()),
            Some(value @ (Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
                Ok(value.to_php_string().unwrap_or_default())
            }
            Some(other) => Err(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::createChart(): Argument #1 ($type) must be of type string, {} given",
                    other.debug_type()
                )
                .into_bytes(),
                0,
            )),
            None => Err(Thrown::new(
                "ArgumentCountError",
                format!(
                    "Too few arguments to function {CLASS}::createChart(), 0 passed and exactly 1 expected"
                )
                .into_bytes(),
                0,
            )),
        };
        Some(r#type.map(|r#type| Value::new_object(self.create_chart(r#type))))
    }
}
