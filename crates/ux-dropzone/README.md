<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Dropzone

Private workspace crate: a port of `symfony/ux-dropzone` v3.9.0 (`7b159197`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the `DropzoneType` form type, the
bundle and its extension. The package's form theme
(`templates/form_theme.html.twig`), its built JavaScript and CSS
(`assets/dist`) and `assets/package.json` are copied unchanged; the
bundle embeds the form theme under `vendor://symfony/ux-dropzone`. A
Twig environment renders the theme from its compiled form (`build.rs`
shows how, with twig-bridge's form and translation definitions).

```rust
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_ux_dropzone::form::dropzone_type::DropzoneType;

assert_eq!("dropzone", DropzoneType.get_block_prefix());
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `DropzoneType`: a `FileType` (`getParent()`) with the `dropzone` block prefix; the `placeholder`, `remove_label`, `max_files`, `accept_message` and `max_files_message` options (the deprecated placeholder in `attr`), the check of the number of files, the `container_attr` and other view variables; its form theme, rendered by twig-bridge's `FormExtension` | `src/Form/DropzoneType.php`, `templates/form_theme.html.twig` | DropzoneTypeTest (42; 1 n/a); the rendering of both of DropzoneTypeTest's forms equals PHP's (`dropzone_form.json`) |
| `DropzoneExtension`: `load()` (`form.dropzone`, tagged `form.type`), `prepend()` (the `@Dropzone/form_theme.html.twig` form theme with `TwigBundle`; the package's `assets/dist` as `@symfony/ux-dropzone`, with `AssetMapperBundle` or FrameworkBundle's `Resources/config/asset_mapper.php`); `DropzoneBundle`; the run-time service of a booted container (`dependency_injection::service_objects`) | `src/DependencyInjection/DropzoneExtension.php`, `src/DropzoneBundle.php` | DropzoneExtensionAssetMapperTest (3; 4 cases); DropzoneBundleTest `testBootKernel` (3 kernels), `testFormThemeMerging`; `kernel_recorded` (the compiled containers of upstream's `EmptyAppKernel`, `FrameworkAppKernel` and `TwigAppKernel` equal PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The bundle's path | `dirname(__DIR__)` of the installed package | `vendor://symfony/ux-dropzone`, with the embedded form theme | the port has no package directory on disk |
