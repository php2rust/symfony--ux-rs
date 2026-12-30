<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Imgix Image

Private workspace crate: a port of `symfony/ux-imgix-image` v3.9.0 (`6be27d9b`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The imgix provider of Symfony UX Image: its provider and the
`imgix://` provider factory. Call `register()` once with the
container's class registry, as installing the package does in PHP.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `ImgixProvider` (the `w`, `h`, `fit`, `fm`, `q` query parameters, `auto=format` for the negotiated format, the `s` signature with a sign key) and `ImgixProviderFactory` (`imgix://<source domain>?sign_key=...`) | `src/ImgixProvider.php`, `src/ImgixProviderFactory.php` | ImgixProviderTest (14), ImgixRendererSnapshotTest (2, snapshots copied from upstream) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Installing the package | the autoloader finds the factory class | `register()` marks the bridge installed and adds the factory's constructor to the class registry | no autoloader |
| The snapshot test | extends `RendererSnapshotTestCase` (PHPUnit, spatie snapshots) | calls `symfony_ux_image::test::RendererSnapshotTestCase` with the snapshot text | Rust has no class inheritance |

`md5()` uses the `md-5` crate (RustCrypto, as the workspace's `sha2`).
