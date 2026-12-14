# Symfony UX Vue.js

Private workspace crate: a port of `symfony/ux-vue` v3.6.0 (`f3f8184c`), the PHP side of the
Vue.js integration. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

`assets/dist` holds upstream's built JavaScript (the `.js` files, kept as
is): the extension gives it to `AssetMapper`, and the compiler rewrites
its `components.js`.

```rust
use php_value::php_array;
use symfony_ux_vue::twig::vue_component_extension::VueComponentExtension;

let html = VueComponentExtension::default()
    .render_vue_component(b"Hello", &php_array!["name" => "Fabien"])
    .unwrap();
assert_eq!(
    "data-controller=\"symfony--ux-vue--vue\" data-symfony--ux-vue--vue-component-value=\"Hello\" data-symfony--ux-vue--vue-props-value=\"{&quot;name&quot;:&quot;Fabien&quot;}\"",
    html.to_string_lossy()
);
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `VueComponentExtension::renderVueComponent()`: the `@symfony/ux-vue/vue` controller with its `component` value and, when there are props, its `props` value; the `vue_component` function (`is_safe` `html_attr`) | `src/Twig/VueComponentExtension.php` | VueComponentExtensionTest (2) |
| `VueControllerLoaderAssetCompiler`: supports the package's `assets/dist/components.js`; imports each file of the controllers directory that matches the name globs (by its public path, relative to the loader's), named by its relative path without extension; upstream's message for a file with no asset | `src/AssetMapper/VueControllerLoaderAssetCompiler.php` | VueControllerLoaderAssetCompilerTest (1) |
| `VueExtension`: the `controllers_path` and `name_glob` configuration, the `twig.extension.vue` service and the compiler service; `prepend()` adds the `AssetMapper` path when `AssetMapperBundle` is registered or FrameworkBundle has `Resources/config/asset_mapper.php` | `src/DependencyInjection/VueExtension.php` | VueExtensionAssetMapperTest (3 tests, 2 provider cases); `kernel_recorded.rs` (the compiled container of upstream's `TwigAppKernel` is the one PHP compiles) |
| `VueBundle`, booted in a kernel with StimulusBundle, FrameworkBundle and TwigBundle | `src/VueBundle.php` | VueBundleTest `testBootKernel` |

The compiler service has no run-time constructor yet: a booted
container that compiles assets with it is not ported.
