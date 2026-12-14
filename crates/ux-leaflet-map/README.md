# Symfony UX Leaflet Map

Private workspace crate: a port of `symfony/ux-leaflet-map` v3.6.0 (`d329178c`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The Leaflet bridge of Symfony UX Map: `LeafletOptions` (tile layer,
attribution and zoom controls), the `leaflet://` renderer and its
factory. Call `register()` once, as installing the package does in PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `LeafletOptions`, `TileLayer`, `AttributionControlOptions`, `ZoomControlOptions`, `ControlPosition`: `toArray()`, `fromArray()` (with `new self(...$array)` binding and PHP's type errors) | `src/LeafletOptions.php`, `src/Option/*` | LeafletOptionsTest (3), TileLayerTest (1), AttributionControlOptionsTest (2), ZoomControlOptionsTest (2) |
| `LeafletRenderer` (the map `<div>` with its Stimulus attributes) and `LeafletRendererFactory` | `src/Renderer/*` | LeafletRendererTest (16 snapshots, copied from upstream), LeafletRendererFactoryTest (4) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The renderer | extends `AbstractRenderer` | implements `MapRenderer` and holds an `AbstractRenderer` | Rust has no class inheritance |
| Installing the package | the autoloader finds the classes | `register()` adds `LeafletOptions` to the options normalizer and marks the bridge installed | no autoloader |
