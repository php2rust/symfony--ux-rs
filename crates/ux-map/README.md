<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Map

Private workspace crate: a port of `symfony/ux-map` v3.9.0 (`79ddbf11`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

Maps (center, zoom, markers, polygons, polylines, circles, rectangles,
info windows, icons) and their array form for the Stimulus controller of
a bridge, the renderer base that turns a map into the controller's
`<div>`, the renderer DSNs and factories, distances and clustering.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Point`, `InfoWindow`, `Marker`, `Polygon`, `Polyline`, `Circle`, `Rectangle`, `Icon` (`UrlIcon`, `SvgIcon`, `UxIcon`): checks and messages, `toArray()` (PHP arrays: same keys, order, int/float types), `fromArray()` with `new self(...$array)` binding and PHP's coercive types and `TypeError`s | `src/Point.php`, `src/InfoWindow.php`, `src/Marker.php`, `src/Polygon.php`, `src/Polyline.php`, `src/Circle.php`, `src/Rectangle.php`, `src/Icon/*` | PointTest (4), InfoWindowTest (1), MarkerTest (1), PolygonTest (5), CircleTest (5), RectangleTest (4), IconTest (4) |
| `Map` and `Elements` (identity, removal by element or id), zoom checks, `toArray()`, `Map::fromArray()`; `MapOptionsNormalizer` (providers table, `@provider`, its exceptions) | `src/Map.php`, `src/Elements.php` and subclasses, `src/MapOptionsNormalizer.php`, `src/Exception/*` | MapTest (6), ElementsTest (9), MapFactoryTest (10), MapOptionsNormalizerTest (3) |
| `Dsn`, `NullRenderer`, `NullRendererFactory`, `Renderer`, `Renderers`, `UnsupportedSchemeException`, `AbstractRendererFactory`, `AbstractRenderer` (Stimulus attributes, `@id` = `hash('xxh3', json_encode(...))`, `_generated_html` of UX icons), `RendererTestCase` and `RendererFactoryTestCase` for the bridges | `src/Renderer/*`, `src/Exception/UnsupportedSchemeException.php`, `src/Test/*` | DsnTest (2), NullRendererFactoryTest (3), NullRendererTest (1), RendererTest (2), RenderersTest (4) |
| `ux_map()` (`MapExtension`, `MapRuntime::renderMap()`: argument checks, `htmlAttrValue()` of the attributes, the map from its parts), the `UX:Map` component (`MapRuntime::render()` as its renderer), `UXMapBundle` (configuration, service files, NullRenderer default, `prependExtension()` asset path), with three recorded test kernels | `src/Twig/*`, `src/UXMapBundle.php`, `config/*`, `tests/Kernel/*` | TwigTest (1), MapExtensionTest (4), MapComponentTest (2), UXMapBundleTest (2 x 2 kernels), UXMapBundleAssetMapperTest (3); `kernel_recorded.rs`: the compiled containers of the 3 kernels equal PHP's (`scripts/record.sh map-kernel`) |
| Distance calculators and units, `Cluster`, grid and Morton clustering, `CoordinateUtils` (PHP's `round()`) | `src/Distance/*`, `src/Cluster/*`, `src/Utils/CoordinateUtils.php` | DistanceCalculatorTest (2), DistanceUnitTest (3), ClusterTest (5), GridClusteringAlgorithmTest (8), MortonClusteringAlgorithmTest (7), ClusteringPerformanceTest (3), CoordinateUtilsTest (5) |
| `ComponentWithMapTrait`: a map as a live prop (`getMap()`, `initializeMap()`, `hydrateMap()`, `dehydrateMap()`) | `src/Live/ComponentWithMapTrait.php` | `component_with_map_recorded.rs`: the props, checksums and errors equal those of PHP with the Live Component hydrator (`scripts/record.sh map-live`) |

Nothing outside this table is claimed. Not ported: the run-time
constructors of the bridges' renderer factories in a kernel (the
`google://` and `leaflet://` DSNs; the bridges' own tests make their
factories directly).

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `AbstractRenderer` subclasses | a bridge renderer extends the class | a bridge renderer implements `MapRenderer` and holds an `AbstractRenderer` | Rust has no class inheritance |
| `ComponentWithMapTrait` | a PHP trait with a property and attributes | a Rust trait: the component holds the property, and its class metadata declares the attributes | Rust traits have no fields and no attributes at run time |
| `class_exists()` of a bridge's renderer factory (`UnsupportedSchemeException`) | the autoloader | `bridges::install_bridge()` called by the bridge crate | no autoloader |
| `MapOptionsNormalizer::$providers` and the option classes | a static array and `class_exists()` | `set_provider()`, `unset_provider()`, `register_class()` | no autoloader; a bridge registers its options class |
| Mock objects in RendererTest and RenderersTest | PHPUnit mocks | small recording test doubles | no mocking library is needed for these checks |
| ClusteringPerformanceTest's points | `random_int()` | a fixed xorshift sequence | the test only times the clustering |
| `hash('xxh3', ...)` | PHP's hash extension | the [`twox-hash`](https://crates.io/crates/twox-hash) crate (`XxHash3_64`), as symfony-config uses it for xxh128 | searched crates.io for xxHash: twox-hash and xxhash-rust both implement XXH3; twox-hash is already in the dependency tree |
| Mock renderer in TwigTest, MapExtensionTest, MapComponentTest | PHPUnit mock with `->with($map, $attributes)` | a recording `RendererInterface` double; the map is compared by all its fields (`assertEquals()`), the attributes with `identical()` | no mocking library is needed for these checks |
| TwigTest's `'test'` template | an `ArrayLoader` put in front of the `twig` service's loader | the same source given to `createTemplate()` | templates are compiled ahead by `build.rs`; the render and its context are the same |
| `ux_map.renderers` (`Renderer::fromStrings()`) | made when the service is created | made when it is first used (`DeferredRenderers`) | the factories come from a `tagged_iterator`, which the container cannot make while it creates a service |
| `UXMapBundleTest` reads `Renderers::$default` and `$renderers` | a closure bound to the object | `Renderers::default_renderer()` and `renderers()` | Rust has no private-property access by reflection |
