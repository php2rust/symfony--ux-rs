<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Imagor Image

Private workspace crate: a port of `symfony/ux-imagor-image` v3.9.0 (`ad5f4f32`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The Imagor provider of Symfony UX Image: its provider and the
`imagor://` provider factory. Call `register()` once with the
container's class registry, as installing the package does in PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `ImagorProvider` (the size, fit and filter segments, the encoded filter arguments, the source with or without an origin, the HMAC signature with sha1, sha256 or sha512 and its truncation, `unsafe` without a key) and `ImagorProviderFactory` (the `imagor://` DSN, with its `origin`, `signer` and `sign_truncate` options and their checks) | `src/ImagorProvider.php`, `src/ImagorProviderFactory.php` | ImagorProviderTest (12), ImagorRendererSnapshotTest (2, snapshots copied from upstream) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Installing the package | the autoloader finds the factory class | `register()` marks the bridge installed and adds the factory's constructor to the class registry | no autoloader |
| The snapshot test | extends `RendererSnapshotTestCase` (PHPUnit, spatie snapshots) | calls `symfony_ux_image::test::RendererSnapshotTestCase` with the snapshot text | Rust has no class inheritance |

`hash_hmac()` uses the `hmac`, `sha1` and `sha2` crates (RustCrypto).
