# Symfony UX KeyCDN Image

Private workspace crate: a port of `symfony/ux-keycdn-image` v3.6.0 (`21d1b1ff`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The KeyCDN provider of Symfony UX Image: its provider and the
`keycdn://` provider factory. Call `register()` once with the
container's class registry, as installing the package does in PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `KeyCdnProvider` (the query parameters, the `token` of a zone with a secure token) and `KeyCdnProviderFactory` (`keycdn://<host>?secure_token=...`) | `src/KeyCdnProvider.php`, `src/KeyCdnProviderFactory.php` | KeyCdnProviderTest (21), KeyCdnRendererSnapshotTest (2, snapshots copied from upstream) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Installing the package | the autoloader finds the factory class | `register()` marks the bridge installed and adds the factory's constructor to the class registry | no autoloader |
| The snapshot test | extends `RendererSnapshotTestCase` (PHPUnit, spatie snapshots) | calls `symfony_ux_image::test::RendererSnapshotTestCase` with the snapshot text | Rust has no class inheritance |

`md5()` uses the `md-5` crate (RustCrypto, as the workspace's `sha2`).
