# Symfony UX React

Private workspace crate: a port of `symfony/ux-react` v3.6.0 (`f691d6e4`), the PHP side of the
React integration. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

`assets/dist` holds upstream's built JavaScript (the `.js` files, kept as
is): the extension gives it to `AssetMapper`, and the compiler rewrites
its `components.js`.

```rust
use php_value::php_array;
use symfony_ux_react::twig::react_component_extension::ReactComponentExtension;

let html = ReactComponentExtension::default()
    .render_react_component(b"Hello", &php_array!["name" => "Fabien"])
    .unwrap();
assert_eq!(
    "data-controller=\"symfony--ux-react--react\" data-symfony--ux-react--react-component-value=\"Hello\" data-symfony--ux-react--react-props-value=\"{&quot;name&quot;:&quot;Fabien&quot;}\"",
    html.to_string_lossy()
);
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `ReactComponentExtension::renderReactComponent()`: the `@symfony/ux-react/vue` controller with its `component` value and, when there are props, its `props` value; the `react_component` function (`is_safe` `html_attr`) | `src/Twig/ReactComponentExtension.php` | ReactComponentExtensionTest (2) |
| `ReactControllerLoaderAssetCompiler`: supports the package's `assets/dist/components.js`; imports each file of the controllers directory that matches the name globs (by its public path, relative to the loader's), named by its relative path without extension; upstream's message for a file with no asset | `src/AssetMapper/ReactControllerLoaderAssetCompiler.php` | ReactControllerLoaderAssetCompilerTest (1) |
| `ReactExtension`: the `controllers_path` and `name_glob` configuration, the `twig.extension.react` service and the compiler service; `prepend()` adds the `AssetMapper` path when `AssetMapperBundle` is registered or FrameworkBundle has `Resources/config/asset_mapper.php` | `src/DependencyInjection/ReactExtension.php` | ReactExtensionAssetMapperTest (3 tests, 2 provider cases); `kernel_recorded.rs` (the compiled container of upstream's `TwigAppKernel` is the one PHP compiles) |
| `ReactBundle`, booted in a kernel with StimulusBundle, FrameworkBundle and TwigBundle | `src/ReactBundle.php` | ReactBundleTest `testBootKernel` |

The compiler service has no run-time constructor yet: a booted
container that compiles assets with it is not ported.
