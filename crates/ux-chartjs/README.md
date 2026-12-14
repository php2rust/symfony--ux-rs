# Symfony UX Chart.js

Private workspace crate: a port of `symfony/ux-chartjs` v3.6.0 (`e57a7e12`), the PHP side of the
Chart.js integration. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The package's JavaScript (`assets/`) is not part of this crate: the
extension gives `AssetMapper` the path of `assets/dist` beside the crate,
as PHP gives the package's own directory.

```rust
use php_value::{PhpArray, Value, php_array};
use symfony_ux_chartjs::model::chart::Chart;
use symfony_ux_chartjs::twig::chart_extension::ChartExtension;

let chart = Chart::new(Chart::TYPE_BAR);
chart.set_data(php_array!["labels" => Value::Array(PhpArray::list([Value::from("May")]))]);
let html = ChartExtension::default()
    .render_chart(&chart, &php_array!["class" => "big"])
    .unwrap();
assert!(html.to_string_lossy().starts_with("<canvas data-controller=\"symfony--ux-chartjs--chart\""));
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Chart`: the `TYPE_*` constants, `setData()`, `setOptions()`, `setAttributes()`, `createView()`, `getDataController()`, the getters; as a PHP object, its public methods callable from templates (a setter called that way gives `null`, not `$this`) | `src/Model/Chart.php` | ChartExtensionTest `testRenderChart` |
| `ChartBuilder::createChart()`, `ChartBuilderInterface` | `src/Builder/ChartBuilder.php`, `src/Builder/ChartBuilderInterface.php` | ChartExtensionTest `testRenderChart` (the kernel's `chartjs.builder` service) |
| `ChartExtension::renderChart()`: the attributes merged into the chart's (`array_merge()`), the `data-controller` attribute as a first controller, the chart controller with its `view` value, `true` attributes as their name, `false` ones left out; the `render_chart` function (`is_safe` `html`) | `src/Twig/ChartExtension.php` | ChartExtensionTest `testRenderChart` |
| `ChartjsExtension`: the `chartjs.builder` and `chartjs.twig_extension` services and the `ChartBuilderInterface` alias; `prepend()` adds the `AssetMapper` path when `AssetMapperBundle` is registered or FrameworkBundle has `Resources/config/asset_mapper.php` | `src/DependencyInjection/ChartjsExtension.php` | ChartjsExtensionAssetMapperTest (3 tests, 2 provider cases); `kernel_recorded.rs` (the compiled container of upstream's `TwigAppKernel` is the one PHP compiles) |
| `ChartjsBundle`, booted in a kernel with FrameworkBundle, TwigBundle and StimulusBundle | `src/ChartjsBundle.php` | ChartjsBundleTest `testBootKernel` |
