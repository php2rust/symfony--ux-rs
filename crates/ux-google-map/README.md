# Symfony UX Google Map

Private workspace crate: a port of `symfony/ux-google-map` v3.6.0 (`4e83488f`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The Google Maps bridge of Symfony UX Map: `GoogleOptions` (map id,
gestures, the four controls), the `google://` renderer and its factory.
Call `register()` once, as installing the package does in PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `GoogleOptions` and the `Option` classes and enums: `toArray()`, `fromArray()` (with `new self(...$array)` binding and PHP's type errors) | `src/GoogleOptions.php`, `src/Option/*` | GoogleOptionsTest (2), ControlPositionTest, GestureHandlingTest, MapTypeControlStyleTest, MapTypeControlOptionsTest, FullscreenControlOptionsTest, StreetViewControlOptionsTest, ZoomControlOptionsTest (1 each) |
| `GoogleRenderer` (provider options, default map id, `__toString()` with the masked key) and `GoogleRendererFactory` (DSN options, API key check) | `src/Renderer/*` | GoogleRendererTest (22 snapshots, copied from upstream), GoogleRendererFactoryTest (6) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The renderer | extends `AbstractRenderer` | implements `MapRenderer` and holds an `AbstractRenderer` | Rust has no class inheritance |
| `new GoogleRenderer(...)` | named constructor arguments | a `GoogleRendererOptions` struct after the two services | Rust has no named arguments |
| `tapOptions()` without a map id | sets the default map id on the options object the caller passed | the map gets a copy of the options with the id set; the caller's object does not change | options are shared read-only (`Arc`) |
| Installing the package | the autoloader finds the classes | `register()` adds `GoogleOptions` to the options normalizer and marks the bridge installed | no autoloader |
