<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Image

Private workspace crate: a port of `symfony/ux-image` v3.9.0 (`60c14ec7`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The package renders responsive images through an image CDN: a provider
(chosen by a DSN) builds each URL, a renderer builds the `<img>` or
`<picture>` with its `srcset`, `sizes` and layout style, and the
`ux_image()`, `ux_picture()` and `ux_image_url()` Twig functions and the
`<twig:ux:image>` and `<twig:ux:picture>` components print them. The CDN
providers are separate packages (bridges); without one, the null
provider returns the original path.

```rust
use symfony_ux_image::{GenerateOptions, ImageUrlGenerator};
use symfony_ux_image::provider::null_provider::NullProvider;
use std::sync::Arc;

let generator = ImageUrlGenerator::new(Arc::new(NullProvider));
assert_eq!("/hero.jpg", generator.generate("/hero.jpg", GenerateOptions::default()).unwrap());
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `ImageTransformation`, `Fit`, `Layout`, `ImagePresets` (validation, merge of a preset with given options), `ImageUrlGenerator::generate()` (presets, default quality, the `fit=cover` default, operations checked against the installed and the active provider, formats checked against the provider) | `src/ImageTransformation.php`, `src/Fit.php`, `src/Layout.php`, `src/ImagePresets.php`, `src/ImageUrlGenerator.php` | ImageTransformationTest (6), ImagePresetsTest (13), ImageUrlGeneratorTest (23) |
| Providers: `Dsn`, `AbstractProviderFactory` (options through symfony/options-resolver), `ProviderResolver::fromString()` (`""` and `"0"` are `null://null`), `NullProvider`, `NullProviderFactory`, `PathEncoder`, the exceptions (`UnsupportedSchemeException` names the bridge to install) | `src/Provider/*.php`, `src/Exception/*.php` | DsnTest (7), AbstractProviderFactoryTest (5), ProviderResolverTest (2), NullProviderTest (1), PathEncoderTest (1), UnsupportedSchemeExceptionTest (3) |
| Renderer: `LayoutResolver` (breakpoints, `sizes`, style), `RenderOptions`, `ImageRenderer::render()` and `renderPicture()`, `RenderedImage` | `src/Renderer/*.php` | LayoutResolverTest (15), RenderOptionsTest (8), ImageRendererTest (36) |
| Twig: `RenderOptionsFactory`, `ImageMarkup`, `ImageRuntime` (`ux_image`, `ux_picture`, `ux_image_url`), `ImageExtension`, the `Image` and `Picture` components (`ImageProps`, the `#[PostMount]` style normalisation) and their templates | `src/Twig/*.php`, `src/Twig/Components/*.php`, `templates/components/*.html.twig` | RenderOptionsFactoryTest (9), ImageRuntimeTest (23), ImageComponentTest (11) |
| `UXImageBundle` (configuration tree, `loadExtension()`: the Twig and component services only with TwigBundle and ux-twig-component, one tagged factory per installed bridge), `ProviderNamesPass`, the config files, the run-time services of a booted container (`dependency_injection::service_objects`) | `src/UXImageBundle.php`, `src/DependencyInjection/ProviderNamesPass.php`, `config/*.php` | UXImageExtensionTest (27), UXImageBundleTest (1), BundleInitializationTest (8, on upstream's `TestKernel` recorded by `scripts/record.sh image-kernel`) |
| `RendererSnapshotTestCase` (the provider snapshot test case of the bridges: `test::RendererSnapshotTestCase::test_rendered_urls()` and `test_rendered_picture_urls()` take the provider, the options and the snapshot text) | `src/Test/RendererSnapshotTestCase.php` | the snapshot tests of the four bridge crates (`ux-cloudflare-image`, `ux-cloudinary-image`, `ux-imgix-image`, `ux-keycdn-image`) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `ux_image.provider` | `fromString()` resolves the DSN when the container makes the service, so an unsupported DSN fails then | the provider resolves its DSN on first use; `generateUrl()` returns the error, and the other methods answer as an empty provider | the container cannot make the factories of the resolver's `tagged_iterator` while it makes the provider |
| Installed bridges | `class_exists()` of each bridge's factory class | a bridge crate's `register()` calls `dependency_injection::service_objects::register_bridge()` (which calls `provider::bridges::install()` and adds the factory's constructor); tests can set the list per thread (`bridges::set_for_thread()`) | Rust has no autoloader |
| `TypeError` messages | end with `, called in <file> on line <n>` | the message stops before it | no PHP files or lines |
| The bundle's path | `dirname(__DIR__)` of the installed package | `vendor://symfony/ux-image`, or the path given to `UxImageBundle::at()` | the port has no package directory on disk |
