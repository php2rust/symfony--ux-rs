<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX React

Private workspace crate: a port of `symfony/ux-react` v3.9.0 (`ee3c3dd6`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the `react_component()` Twig
function, the two `AssetMapper` compilers of the package's JavaScript,
the bundle and its extension. The package's built JavaScript
(`assets/dist`) and `assets/package.json` are copied unchanged, for
symfony-asset-mapper.

```rust
use php_value::{PhpArray, php_array};
use symfony_ux_react::twig::react_component_extension::ReactComponentExtension;

let html = ReactComponentExtension::default()
    .render_react_component(b"Hello", &php_array!["name" => "World"], &PhpArray::new())
    .unwrap();
assert!(html.to_string_lossy().starts_with("data-controller=\"symfony--ux-react--react\""));
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `ReactComponentExtension`: `react_component()` (`is_safe` `html_attr`), `renderReactComponent()`: the `@symfony/ux-react/react` controller with the component, the props when not empty, and `permanent` when it is a bool | `src/Twig/ReactComponentExtension.php` | ReactComponentExtensionTest (3; 6 cases) |
| `ReactControllerLoaderAssetCompiler`: on `loader.js`, an import per controller file the globs find under `controllers_path` (relative to the loader's public path) and the `components` map; the exceptions when the directory is missing or a file is not mapped | `src/AssetMapper/ReactControllerLoaderAssetCompiler.php` | ReactControllerLoaderAssetCompilerTest `testCompileDynamicallyAddsContents` |
| `ReactReplaceProcessEnvAssetCompiler`: `process.env.NODE_ENV` in the package's `render_controller.js`, as `'development'` (debug) or `'production'` | `src/AssetMapper/ReactReplaceProcessEnvAssetCompiler.php` | none upstream; `kernel_recorded` (its service) |
| `ReactExtension`: its configuration (`controllers_path`, `name_glob`), `load()` (`twig.extension.react` and the two compilers), `prepend()` (the package's `assets/dist` as `@symfony/ux-react`, with `AssetMapperBundle` or FrameworkBundle's `Resources/config/asset_mapper.php`); `ReactBundle`; the run-time service of a booted container (`dependency_injection::service_objects`) | `src/DependencyInjection/ReactExtension.php`, `src/ReactBundle.php` | ReactExtensionAssetMapperTest (3; 4 cases); ReactBundleTest `testBootKernel`; `kernel_recorded` (the compiled container of upstream's `TwigAppKernel` equals PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `renderReactComponent()` outside a template | the extension's `StimulusHelper` (the `twig` service's charset) | the same; in a template, a helper of the rendering environment (the same charset) | the `twig` service is not asked while it renders |
| The compilers as services | the container makes them | no run-time constructor: the asset-mapper port makes no compiler service at run time | they are used directly |
