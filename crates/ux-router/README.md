<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Router

Private workspace crate: a port of `symfony/ux-router` v3.9.1 (`9171b9d4`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the conversion of route
requirements to JavaScript regular expressions, the route filter, the
route normalizer, the TypeScript route printer, `RoutesDumper`, the
cache warmer, the `ux:router:warm-cache` command, the debug listener
that dumps the routes again when they change, and the bundle. The
package's built JavaScript (`assets/dist`) and `assets/package.json`
are copied unchanged.

```rust
use symfony_ux_router::javascript_regex_converter::convert;

assert_eq!(Some(b"\\d+".to_vec()), convert(b"\\d+", false));
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `JavaScriptRegexConverter::convert()`: a PCRE requirement as a JavaScript pattern, or `null` | `src/JavaScriptRegexConverter.php` | JavaScriptRegexConverterTest (44 cases) |
| `RouteFilter::isExposed()`: name patterns with `*` and `!`, the `expose` option | `src/RouteFilter.php` | RouteFilterTest (18 cases) |
| `RouteNormalizer::normalize()`: tokens, the defaults the generator uses, host tokens, schemes | `src/RouteNormalizer.php` | RouteNormalizerTest (7); UrlGeneratorParityTest: the routes of `parity.json` (the fixture of the JavaScript generator's tests) |
| `TypeScriptRoutePrinter::print()` | `src/TypeScriptRoutePrinter.php` | TypeScriptRoutePrinterTest (13 cases) |
| `RoutesDumper::dump()`: `index.js` and `index.d.ts`, and its errors | `src/RoutesDumper.php` | RoutesDumperTest (8), on upstream's committed fixtures |
| `RoutesCacheWarmer`, `WarmCacheCommand`, `RefreshRoutesListener` | `src/CacheWarmer`, `src/Command`, `src/EventListener` | RoutesCacheWarmerTest, WarmCacheCommandTest, CacheWarmupCommandTest, RefreshRoutesListenerTest (9) |
| `UXRouterBundle` (`configure()`, `prependExtension()`: the `@symfony/ux-router` asset path and the dump directory, `loadExtension()`), the services (`config/services.php`); the run-time services of a booted container (`dependency_injection::service_objects`) | `src/UXRouterBundle.php`, `config/services.php` | UXRouterBundleTest (8), UXRouterBundleAssetMapperTest (6); functional WarmupTest (the cache warm-up of tests/bootstrap.php) and DumpOnContainerBuildTest; `kernel_recorded` (the compiled containers of upstream's `EmptyAppKernel` and `FrameworkAppKernel` equal PHP's) |
| `UrlGenerator` parity | `tests/UrlGeneratorParityTest.php` | `parity.json` equals what this port and symfony-routing's `UrlGenerator` give for upstream's 61 cases (recorded again with symfony/routing 8.1.15, which refuses `.` and `..` segments) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The bundle's path | `dirname(__DIR__)` of the installed package | `vendor://symfony/ux-router` | the port has no package directory on disk |
| The router's `routes.php` resource in the test kernel | a PHP file | the port in `tests/fixture_routes.rs`, registered on the router's `PhpFileLoader` by the test kernel | PHP code cannot run here |
| Upstream's mocks (`RouterInterface`, `RoutesDumper`, `RoutesCacheWarmer`) | PHPUnit doubles | the traits `RouteCollectionSource`, `DumpRoutes` and `WarmUp`, with test doubles | Rust has no mock objects |
| tests/bootstrap.php | `cache:clear -vv` | `cache:warmup`, which runs the same cache warmers | symfony-rs has no `cache:clear` command yet |
