# Symfony UX Icons

Private workspace crate: a port of `symfony/ux-icons` v3.6.0 (`7df597be`), as installed by
symfony/demo. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The parts that do not fetch icons are ported: the `Icon` value, the
`IconFactory` (SVG files and bodies, sanitized), the `IconRenderer`
(aliases, set and suffix attributes, the `aria-hidden` rule, its cache),
the local SVG and chain registries, and the `ux_icon` Twig function for
templates compiled by
[php2rust-twig](https://github.com/php2rust/twigphp--Twig-rs).
`IconFactory` parses with php2rust-dom's `Dom\XMLDocument` subset
(php2rust/compatibility-tools PR #34, pinned to its commit until it
merges). The Iconify registry, the cache registry and the commands wait
for ports of symfony/http-client, symfony/cache and symfony/console.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `Icon`: `idToName()`, `nameToId()`, `isValidId()`, `isValidName()`, `toHtml()` (attribute escaping, `true`/`false` attributes), `withAttributes()`, `getInnerSvg()`, `getAttributes()` | `src/Icon.php` | IconTest (12 tests, 161 provider cases) |
| `IconFactory`: `fromFile()` (attributes of the single `<svg>` with namespace declarations first, children serialized as HTML5, the `RuntimeException` texts), `fromBody()` (a safe body kept byte for byte), the sanitizing (forbidden elements, SMIL animations of `on*`/`href`, `on*` attributes, script-capable `href` schemes, CDATA and processing instructions, `</style` breakouts) | `src/IconFactory.php` | IconFactoryTest (7 tests, 60 provider cases); php2rust-dom's 86 PHP 8.4.27 `Dom\XMLDocument` cases |
| `IconRenderer`: `renderIcon()` with default, set, suffix and given attributes, aliases, `aria-hidden` when no `aria-label`/`aria-labelledby`/`title`, the render cache and `reset()` | `src/IconRenderer.php` | IconRendererTest (19 tests, 52 provider cases) |
| `ChainIconRegistry`: the first registry that has the icon, `IconNotFoundException` otherwise | `src/Registry/ChainIconRegistry.php` | used by IconRendererTest |
| `LocalSvgIconRegistry`: `get()` from `<iconDir>/<name>.svg` or an icon set's directory (`prefix:name`), `IconNotFoundException` texts, `has()` | `src/Registry/LocalSvgIconRegistry.php` | LocalSvgIconRegistryTest (3 tests, 15 provider cases) |
| `IconNotFoundException`, `IconRegistryInterface`, `IconRendererInterface` | `src/Exception/IconNotFoundException.php`, `src/IconRegistryInterface.php`, `src/IconRendererInterface.php` | InMemoryIconRegistryTest (3) |
| `UXIconRuntime`: `renderIcon()`, ignore-not-found with a logger warning, attribute values | `src/Twig/UXIconRuntime.php` | UXIconRuntimeTest (2) |
| `UXIconExtension`: the `ux_icon` function, `is_safe` `html` | `src/Twig/UXIconExtension.php` | compiled in `src/twig/callables.rs` |

Nothing outside this table is claimed. `IconTest::testSerialize` is n/a:
it tests PHP's `serialize()` of an `Icon`, and the port has no PHP
serializer (`Icon` is `Clone`).
`LocalSvgIconRegistry::add()` (used by the import command) is not
ported yet: it needs symfony/filesystem's `dumpFile()`.
