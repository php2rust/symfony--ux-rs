# Symfony UX Cloudinary Image

Private workspace crate: a port of `symfony/ux-cloudinary-image` v3.6.0 (`9ad6b3c8`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The Cloudinary provider of Symfony UX Image: its provider and the
`cloudinary://` provider factory. Call `register()` once with the
container's class registry, as installing the package does in PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `CloudinaryProvider` (upload and fetch delivery, the transformation components and their value check, the `s--...--` signature with an API secret) and `CloudinaryProviderFactory` (`cloudinary://<cloud name>?origin=...&api_secret=...`, the origin check) | `src/CloudinaryProvider.php`, `src/CloudinaryProviderFactory.php` | CloudinaryProviderTest (23), CloudinaryRendererSnapshotTest (2, snapshots copied from upstream) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Installing the package | the autoloader finds the factory class | `register()` marks the bridge installed and adds the factory's constructor to the class registry | no autoloader |
| The snapshot test | extends `RendererSnapshotTestCase` (PHPUnit, spatie snapshots) | calls `symfony_ux_image::test::RendererSnapshotTestCase` with the snapshot text | Rust has no class inheritance |

`sha1()` uses the `sha1` crate (RustCrypto, as the workspace's `sha2`).
