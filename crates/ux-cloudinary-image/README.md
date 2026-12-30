<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Cloudinary Image

Private workspace crate: a port of `symfony/ux-cloudinary-image` v3.9.1 (`b342cc52`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The Cloudinary provider of Symfony UX Image: its provider and the
`cloudinary://` provider factory. Call `register()` once with the
container's class registry, as installing the package does in PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `CloudinaryProvider` (upload and fetch delivery, the transformation components and their value check, the `s--...--` signature with an API secret) and `CloudinaryProviderFactory` (`cloudinary://<cloud name>?origin=...&api_secret=...`, the origin check) | `src/CloudinaryProvider.php`, `src/CloudinaryProviderFactory.php` | CloudinaryProviderTest (27), CloudinaryRendererSnapshotTest (2, snapshots copied from upstream) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Installing the package | the autoloader finds the factory class | `register()` marks the bridge installed and adds the factory's constructor to the class registry | no autoloader |
| The snapshot test | extends `RendererSnapshotTestCase` (PHPUnit, spatie snapshots) | calls `symfony_ux_image::test::RendererSnapshotTestCase` with the snapshot text | Rust has no class inheritance |

`sha1()` uses the `sha1` crate (RustCrypto, as the workspace's `sha2`).
