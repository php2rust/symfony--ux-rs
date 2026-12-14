//! Port of `Symfony\UX\Chartjs\Builder\ChartBuilderInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-chartjs src/Builder/ChartBuilderInterface.php

use php_value::PhpString;

use crate::model::chart::Chart;

/// `ChartBuilderInterface::class`.
pub const CLASS: &str = "Symfony\\UX\\Chartjs\\Builder\\ChartBuilderInterface";

/// `interface ChartBuilderInterface`.
pub trait ChartBuilderInterface {
    /// `createChart($type)`.
    fn create_chart(&self, r#type: PhpString) -> Chart;
}
