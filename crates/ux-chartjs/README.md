<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Chart.js

Private workspace crate: a port of `symfony/ux-chartjs` v3.9.0 (`c1d7ad46`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the chart model, the builder,
the `render_chart()` Twig function, the bundle and its extension. The
package's built JavaScript (`assets/dist`) and `assets/package.json` are
copied unchanged, for symfony-asset-mapper.

```rust
use php_value::{PhpArray, php_array};
use symfony_ux_chartjs::model::chart::Chart;
use symfony_ux_chartjs::twig::chart_extension::ChartExtension;

let chart = Chart::new(Chart::TYPE_BAR);
chart.set_data(php_array!["labels" => PhpArray::list(["A".into()])]);
let html = ChartExtension::default()
    .render_chart(&chart, &php_array!["class" => "chart"])
    .unwrap();
assert!(html.to_string_lossy().starts_with("<canvas data-controller=\"symfony--ux-chartjs--chart\""));
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Chart`: the `TYPE_*` constants, `setData()`, `setOptions()`, `setAttributes()`, `createView()`, `getDataController()` (the `?string` return type), the getters; as a PHP object, its public methods with PHP's coercive argument types | `src/Model/Chart.php` | ChartExtensionTest |
| `ChartBuilder`: `createChart()` (as the PHP object of the `chartjs.builder` service too) | `src/Builder/ChartBuilder.php`, `src/Builder/ChartBuilderInterface.php` | ChartExtensionTest |
| `ChartExtension`: `render_chart()` (`is_safe` `html`), `renderChart()`: the attributes merged into the chart's, the chart's `data-controller` before the `@symfony/ux-chartjs/chart` controller with the chart's view, the other attributes (`true` as the name, `false` left out) | `src/Twig/ChartExtension.php` | ChartExtensionTest `testRenderChart` |
| `ChartjsExtension`: `load()` (`chartjs.builder`, its `ChartBuilderInterface` alias, `chartjs.twig_extension`), `prepend()` (the package's `assets/dist` as `@symfony/ux-chartjs`, with `AssetMapperBundle` or FrameworkBundle's `Resources/config/asset_mapper.php`); `ChartjsBundle`; the run-time services of a booted container (`dependency_injection::service_objects`) | `src/DependencyInjection/ChartjsExtension.php`, `src/ChartjsBundle.php` | ChartjsExtensionAssetMapperTest (3; 4 cases); ChartjsBundleTest `testBootKernel`; `kernel_recorded` (the compiled container of upstream's `TwigAppKernel` equals PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The setters as PHP methods | `setData()`, `setOptions()` and `setAttributes()` return `$this` | they return `null` when called as PHP methods (the Rust methods return `&Self`) | a PHP object cannot hand out its own handle |
| `renderChart()` outside a template | the extension's `StimulusHelper` (the `twig` service's charset) | the same; in a template, a helper of the rendering environment (the same charset) | the `twig` service is not asked while it renders |
