<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Notify

Private workspace crate: a port of `symfony/ux-notify` v3.9.0 (`4d947dd1`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the `stream_notifications()` Twig
function and its runtime, the bundle and its extension. The package's
built JavaScript (`assets/dist`) and `assets/package.json` are copied
unchanged, for symfony-asset-mapper. The Mercure hub comes from the
mercure-bundle port.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `NotifyRuntime::renderStreamNotifications()`: a `<div>` with the `@symfony/ux-notify/notify` controller (and the `data-controller` of the options), its `topics` (`https://symfony.com/notifier` for `[]`), the hub's public URL, and `protocolVersion` `1.0` for a hub of the Mercure protocol 1.0 | `src/Twig/NotifyRuntime.php` | NotifyRuntimeTest (2; 4 cases) |
| `NotifyExtension` (Twig): `stream_notifications()` (`is_safe` `html`) | `src/Twig/NotifyExtension.php` | none upstream; the function's arguments are type-checked as PHP's |
| `NotifyExtension`: its configuration (`mercure_hub`), `load()` (`notify.twig_extension`, `notify.twig_runtime`), `prepend()` (the package's `assets/dist` as `@symfony/ux-notify`, with `AssetMapperBundle` or FrameworkBundle's `Resources/config/asset_mapper.php`); `NotifyBundle`; the run-time services of a booted container (`service_objects`) | `src/DependencyInjection/*.php`, `src/NotifyBundle.php` | NotifyExtensionAssetMapperTest (3; 4 cases); NotifyBundleTest `testBootKernel`; `kernel_recorded` (the compiled container of upstream's `TwigAppKernel` equals PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `interface_exists(AssetMapperInterface::class)` in `prepend()` | the autoloader | a lookup in the container's class registry | no autoloader |
| The test kernel's `WebLinkExtension` (Twig) | twig-bridge's | a stand-in without functions | twig-bridge's is not ported; no test template calls it |
