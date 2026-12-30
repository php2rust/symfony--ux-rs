<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Vue

Private workspace crate: a port of `symfony/ux-vue` v3.9.0 (`a7309f07`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the `vue_component()` Twig
function, the `AssetMapper` compiler of the package's JavaScript,
the bundle and its extension. The package's built JavaScript
(`assets/dist`) and `assets/package.json` are copied unchanged, for
symfony-asset-mapper.

```rust
use php_value::php_array;
use symfony_ux_vue::twig::vue_component_extension::VueComponentExtension;

let html = VueComponentExtension::default()
    .render_vue_component(b"Hello", &php_array!["name" => "World"])
    .unwrap();
assert!(html.to_string_lossy().starts_with("data-controller=\"symfony--ux-vue--vue\""));
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `VueComponentExtension`: `vue_component()` (`is_safe` `html_attr`), `renderVueComponent()`: the `@symfony/ux-vue/vue` controller with the component, and the props when not empty | `src/Twig/VueComponentExtension.php` | VueComponentExtensionTest (2) |
| `VueControllerLoaderAssetCompiler`: on `loader.js`, an import per controller file the globs find under `controllers_path` (relative to the loader's public path) and the `components` map; the exceptions when the directory is missing or a file is not mapped | `src/AssetMapper/VueControllerLoaderAssetCompiler.php` | VueControllerLoaderAssetCompilerTest `testCompileDynamicallyAddsContents` |
| `VueExtension`: its configuration (`controllers_path`, `name_glob`), `load()` (`twig.extension.vue` and the compiler), `prepend()` (the package's `assets/dist` as `@symfony/ux-vue`, with `AssetMapperBundle` or FrameworkBundle's `Resources/config/asset_mapper.php`); `VueBundle`; the run-time service of a booted container (`dependency_injection::service_objects`) | `src/DependencyInjection/VueExtension.php`, `src/VueBundle.php` | VueExtensionAssetMapperTest (3; 4 cases); VueBundleTest `testBootKernel`; `kernel_recorded` (the compiled container of upstream's `TwigAppKernel` equals PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `renderVueComponent()` outside a template | the extension's `StimulusHelper` (the `twig` service's charset) | the same; in a template, a helper of the rendering environment (the same charset) | the `twig` service is not asked while it renders |
| The compiler as a service | the container makes it | no run-time constructor: the asset-mapper port makes no compiler service at run time | it is used directly |
