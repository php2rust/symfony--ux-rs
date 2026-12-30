<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Native

Private workspace crate: a port of `symfony/ux-native` v3.9.0 (`3642b893`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the path configurations of the
Hotwire Native apps (`Configuration`, `Rule`), the configuration builder
and its JSON files, the `#[AsNativeConfiguration]` /
`#[AsNativeConfigurationProvider]` attributes and the compiler pass that
reads them, the request listener that tells native requests apart, the
`ux_is_native()` Twig function, the `ux:native:build-configs` command,
the listener that serves the configurations in debug, and the bundle.
The package's `assets/` holds only an npm `package.json` (no Stimulus
controller), so nothing of it is copied.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Configuration::toArray()` and `Rule::toArray()`: the set values only, the rules as a list | `src/Configuration/*.php` | ConfigurationTest (5), RuleTest (4) |
| `ConfigurationBuilder`: `add()`, `has()`, `get()` (the object `add()` was given; a `FileNotFoundException` with PHP's message for an unknown path), `build()` (each configuration as pretty-printed JSON, unescaped slashes and Unicode, under the output directory) | `src/ConfigurationBuilder.php` | ConfigurationBuilderTest (6); the exception's message recorded from PHP (`data/kernel.json` `messages`) |
| `ConfigurationCompilerPass`: one non-shared `Configuration` service per `#[AsNativeConfiguration]` method of the classes tagged `ux_native.configuration_provider` (`InvalidArgumentException` for a static method or another return type), then one `add()` call on the builder per `ux_native.configuration` tag (`InvalidArgumentException` without a `path`) | `src/ConfigurationCompilerPass.php`, `src/Attribute/*.php` | ConfigurationCompilerPassTest (6) |
| `NativeListener`: the `_ux_is_native` request attribute, true when the `User-Agent` contains `Hotwire Native` | `src/EventListener/NativeListener.php` | NativeListenerTest (4) |
| `DevServerEventListener`: a main request for a configuration's path gets the configuration as JSON, and propagation stops | `src/EventListener/DevServerEventListener.php` | DevServerEventListenerTest (3) |
| `NativeExtension` (Twig): `isNative()` and the `ux_is_native()` function | `src/Twig/NativeExtension.php` | NativeExtensionTest (5) |
| `BuildConfigurationsCommand` (`ux:native:build-configs`) | `src/Command/BuildConfigurationsCommand.php` | Command\BuildConfigurationsCommandTest (2) |
| `UXNativeBundle`: the `output_dir` configuration (default `%kernel.project_dir%/public`), `config/services.php`, `config/debug.php` when `kernel.debug` is true, the compiler pass and the autoconfiguration of `#[AsNativeConfigurationProvider]`; the run-time services of a booted container (`service_objects`) | `src/UXNativeBundle.php`, `config/*.php` | Functional\BuildConfigurationsCommandTest (4, on upstream's `AppKernel`); `kernel_recorded` (the compiled container of `AppKernel` equals PHP's) |
| `NativeNavigator`: `isNative()`, `redirect()`, `redirectOrBack()`, `redirectOrGo()` (the historical locations of Hotwire Native; a referer of another origin is ignored) | `src/Navigation/*.php` | NavigationTest (3), NativeNavigatorTest (6) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The response of `DevServerEventListener` | a `JsonResponse` | a `Response` with the same headers and content | symfony-rs's request event holds a `Response`, which does not keep the `JsonResponse` class; DevServerEventListenerTest checks the `Content-Type` in place of `assertInstanceOf(JsonResponse::class)` |
| Reflection of the provider classes in the compiler pass | `ReflectionClass` | the container's class registry (methods, attributes, staticness, return type) | no PHP reflection |
| `ux.native.make_native_bridge_controller` (`MakeNativeBridgeController`) | a MakerBundle command | the service definition only (class name, tag, argument) | symfony/maker-bundle is not ported; no test runs the maker |
| The test kernel's `filesystem` service | symfony/filesystem's `Filesystem` | a test-side object whose `remove()` runs symfony-filesystem's | symfony-rs has no constructor for the service |
