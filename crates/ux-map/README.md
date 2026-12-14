# Symfony UX Map

Private workspace crate: a port of `symfony/ux-map` v3.6.0 (`f9808350`).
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
| `Map` and `Elements` (identity, removal by element or id), zoom checks, `toArray()`, `Map::fromArray()`; `MapOptionsNormalizer` (providers table, `@provider`, its exceptions) | `src/Map.php`, `src/Elements.php` and subclasses, `src/MapOptionsNormalizer.php`, `src/Exception/*` | MapTest (6), MapFactoryTest (10), MapOptionsNormalizerTest (3) |
| `Dsn`, `NullRenderer`, `NullRendererFactory`, `Renderer`, `Renderers`, `UnsupportedSchemeException`, `AbstractRendererFactory`, `AbstractRenderer` (Stimulus attributes, `@id` = `hash('xxh3', json_encode(...))`, `_generated_html` of UX icons), `RendererTestCase` and `RendererFactoryTestCase` for the bridges | `src/Renderer/*`, `src/Exception/UnsupportedSchemeException.php`, `src/Test/*` | DsnTest (2), NullRendererFactoryTest (3), NullRendererTest (1), RendererTest (2), RenderersTest (4) |
| Distance calculators and units, `Cluster`, grid and Morton clustering, `CoordinateUtils` (PHP's `round()`) | `src/Distance/*`, `src/Cluster/*`, `src/Utils/CoordinateUtils.php` | DistanceCalculatorTest (2), DistanceUnitTest (3), ClusterTest (5), GridClusteringAlgorithmTest (6), MortonClusteringAlgorithmTest (5), ClusteringPerformanceTest (3), CoordinateUtilsTest (5) |

Nothing outside this table is claimed. Pending: the Twig extension and
runtime (`ux_map()`), the `UX:Map` component, `ComponentWithMapTrait`,
`UXMapBundle` and its service files, and their kernel tests (TwigTest,
MapExtensionTest, MapComponentTest, UXMapBundleTest,
UXMapBundleAssetMapperTest: 12 tests).

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `AbstractRenderer` subclasses | a bridge renderer extends the class | a bridge renderer implements `MapRenderer` and holds an `AbstractRenderer` | Rust has no class inheritance |
| `class_exists()` of a bridge's renderer factory (`UnsupportedSchemeException`) | the autoloader | `bridges::install_bridge()` called by the bridge crate | no autoloader |
| `MapOptionsNormalizer::$providers` and the option classes | a static array and `class_exists()` | `set_provider()`, `unset_provider()`, `register_class()` | no autoloader; a bridge registers its options class |
| Mock objects in RendererTest and RenderersTest | PHPUnit mocks | small recording test doubles | no mocking library is needed for these checks |
| ClusteringPerformanceTest's points | `random_int()` | a fixed xorshift sequence | the test only times the clustering |
| `hash('xxh3', ...)` | PHP's hash extension | the [`twox-hash`](https://crates.io/crates/twox-hash) crate (`XxHash3_64`), as symfony-config uses it for xxh128 | searched crates.io for xxHash: twox-hash and xxhash-rust both implement XXH3; twox-hash is already in the dependency tree |
