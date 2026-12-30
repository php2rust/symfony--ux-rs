<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony StimulusBundle

Private workspace crate: a port of `symfony/stimulus-bundle` v3.9.0 (`dde5cb42`), as installed by
symfony/demo. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The Twig side is ported: the `stimulus_controller`, `stimulus_action`
and `stimulus_target` functions and filters, for templates compiled by
[php2rust-twig](https://github.com/php2rust/twigphp--Twig-rs). The
AssetMapper side is ported for
[symfony-asset-mapper](https://github.com/php2rust/symfony--symfony-rs):
the controllers map and the compiler of the bundle's `controllers.js`.
The bundle and its dependency-injection extension wait for ports of the
symfony/dependency-injection and symfony/http-kernel bundle parts.

```rust
use php_value::{PhpArray, Value};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;

let attributes = StimulusHelper::new(None).create_stimulus_attributes();
let mut values = PhpArray::new();
values.insert("locale", Value::from("fr"));
attributes
    .add_controller(b"country-picker", &values, &PhpArray::new(), &PhpArray::new())
    .unwrap();
attributes.add_action(b"country-picker", b"refresh", Some(b"change"), &PhpArray::new()).unwrap();
assert_eq!(
    b"data-controller=\"country-picker\" data-action=\"change->country-picker#refresh\" data-country-picker-locale-value=\"fr\"",
    attributes.render().unwrap().as_bytes(),
);
```

To use the Twig functions, register `StimulusTwigExtension` (from
`symfony_stimulus_bundle::twig::stimulus_twig_extension`) in the
environment that compiles the templates and in the one that renders
them. `StimulusTwigExtension::default()` escapes with the environment
that renders the template, as the bundle's service wiring does.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `StimulusAttributes`: `addController()` (values, classes, outlets), `addAction()` (event names, parameters), `addTarget()`, `addAttribute()`, `__toString()` (names escaped with `html_attr`, values with `html`), `toArray()`, `toEscapedArray()`, `getIterator()`; name normalization (`normalizeControllerName()`, `normalizeEventName()`, `normalizeKeyName()`) and value formatting (JSON for non-scalars, `true`/`false`) | `src/Dto/StimulusAttributes.php` | StimulusAttributesTest (13 tests, 10 provider cases); oracle `normalize_key` (39), `normalize_controller` (10), `normalize_event` (14), `formatted` (24), `scenarios` (20: coercion, `TypeError`s, int-like keys, the `string` return type of `escape()`) |
| The object as a PHP object: `Stringable`, `IteratorAggregate`, its public methods callable from templates (`.toArray`, `.toEscapedArray`), the filters adding to the same object | `src/Dto/StimulusAttributes.php` | oracle `templates` (`for` loops, method calls, `same object`) |
| `StimulusHelper`: `createStimulusAttributes()`, with the given environment's escaper or a new environment's; autowired into a service by its class | `src/Helper/StimulusHelper.php` | StimulusHelperTest (2: `testCreateStimulusAttributes`, and `testIsAutowirable` on `StimulusIntegrationTestKernel`) |
| `StimulusTwigExtension`: the three functions and three filters, `is_safe` `html_attr`, PHP's coercive argument types and `TypeError` texts; compile-time argument errors | `src/Twig/StimulusTwigExtension.php` | StimulusTwigExtensionTest (7 tests, 17 provider cases); oracle `templates` (26: autoescape `html`, `js`, `html_attr`, off; `raw`, `e`; errors) |
| `UxPackageReader`, `UxPackageMetadata`: the `symfony` key of a UX package's `assets/package.json` or `Resources/assets/package.json` under `<projectDir>/vendor` | `src/Ux/UxPackageReader.php`, `src/Ux/UxPackageMetadata.php` | UxPackageReaderTest (2) |
| `ControllersMapGenerator`: the enabled controllers of `controllers.json` (fetch mode, `name` overrides, autoimports) and the `*[-_]controller.[jt]s` files of the controller paths (sorted by name, `.ts` skipped beside a `.js`, lazy by a `stimulusFetch: 'lazy'` comment), with upstream's messages | `src/AssetMapper/ControllersMapGenerator.php`, `src/AssetMapper/MappedControllerAsset.php` | ControllersMapGeneratorTest (3) |
| `AutoImportLocator`: an autoimport as a mapped asset, a file of the UX package, or a root `importmap.php` entry, with upstream's messages | `src/AssetMapper/AutoImportLocator.php`, `src/AssetMapper/MappedControllerAutoImport.php` | AutoImportLocatorTest (3) |
| `StimulusLoaderJavaScriptCompiler`: supports the bundle's `assets/dist/controllers.js`; writes the eager imports, the lazy `import()`s (with autoimports through `Promise.all()`), `isApplicationDebug`, and the controllers as dependencies | `src/AssetMapper/StimulusLoaderJavaScriptCompiler.php` | StimulusLoaderJavaScriptCompilerTest (2) |
| `StimulusExtension`: `load()` (`config/services.php`, the controllers map generator's `controller_paths` and `controllers_json`), `prepend()` (the bundle's `assets/dist` and the excluded patterns, with `AssetMapperBundle` or FrameworkBundle's `Resources/config/asset_mapper.php`), the `stimulus` tree; `StimulusBundle` (its path `vendor://symfony/stimulus-bundle`, `RemoveAssetMapperServicesCompiler`); `config/services.php`; the run-time services of a booted container (`dependency_injection::service_objects`): `stimulus.helper` (escapes with its `twig` service's charset, read when used) and `stimulus.twig_extension` | `src/DependencyInjection/StimulusExtension.php`, `src/DependencyInjection/Compiler/RemoveAssetMapperServicesCompiler.php`, `src/StimulusBundle.php`, `config/services.php` | StimulusExtensionTest (3; 4 cases); ux-live-component's `kernel_recorded` (the compiled container of its test kernel equals PHP's) and Integration LiveComponentExtensionTest |

| A whole application: `StimulusTestKernel` (FrameworkBundle with AssetMapper, TwigBundle, this bundle) renders `importmap()` with the controllers of the controller paths and of `controllers.json`, their autoimports and the module preloads of the eager ones | `tests/fixtures/StimulusTestKernel.php` | StimulusControllerLoaderFunctionalTest `testFullApplicationLoad` |

Nothing outside this table is claimed. All of the package's tests are
ported.

The test kernels (`tests/test_kernel.rs`) boot on the classes PHP
declared when `tests/data/kernel.json` was recorded (`scripts/record.sh
stimulus-kernel`). symfony-rs does not construct the AssetMapper
services at run time yet, so `tests/asset_mapper_services.rs` declares
their constructors (the asset mapper, its compilers, the importmap
generator and renderer, twig-bridge's `ImportMapRuntime`, and this
bundle's AssetMapper services), as ux-toolkit's preview kernel does.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The escaper of `StimulusAttributes` | asks the environment for its `EscaperRuntime` on each escape | a copy of the environment's `EscaperRuntime`, made with the object | `PhpObject`s are `Send + Sync` and the Twig environment is not; the `html` and `html_attr` strategies it uses cannot change |
| `(string)` of an object whose `__toString()` fails (a class or outlet that is `null`, an array or an object) | the `TypeError` of `escape()` | `PhpObject::to_php_string()` gives `None`, so Twig prints `''`; `StimulusAttributes::render()` returns the `TypeError` | `PhpObject::to_php_string()` cannot return an error |
| Where `UxPackageReader` looks for a package | Composer's `InstalledVersions::getInstallPath()`, then `<projectDir>/vendor/<package>` | `<projectDir>/vendor/<package>` | a Rust application has no Composer install data |
| `TypeError` texts | name the PHP file and line of the call (`, called in <file> on line <n>`) | without them | compiled templates have no PHP call site; the recorder removes them |
| `normalizeKeyName()` cache | a static array of normalized names | none | the result is the same; it is an optimization |
| `ControllersMapGenerator`, `AutoImportLocator` as arguments | classes, mocked in the tests | the traits `ControllersMapInterface` and `LocateAutoImport` | Rust test doubles implement a trait |
| `StimulusTestKernel`'s cache directory | `tests/fixtures/var/cache`, removed by the test first | a directory under the system's temporary one, removed by the test first | the tests do not write into the crate |
| The bundle's built JavaScript | `assets/dist/` of the package | a copy of upstream's `assets/dist/controllers.js` and `loader.js` in this crate | the compiler recognizes the file by its path |

The vectors in `tests/data/stimulus_bundle.json` were recorded with PHP
8.3.6 (`ORACLE=local scripts/record.sh stimulus-bundle`): the cloud
session had no Docker for the PHP 8.4 oracle. Record them again with
`scripts/record.sh stimulus-bundle` to confirm them on 8.4.
