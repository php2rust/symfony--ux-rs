# Symfony UX Icons

Private workspace crate: a port of `symfony/ux-icons` v3.6.0 (`7df597be`), as installed by
symfony/demo. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The parts that do not fetch icons are ported: the `Icon` value, the
`IconFactory` (SVG files and bodies, sanitized), the `IconRenderer`
(aliases, set and suffix attributes, the `aria-hidden` rule, its cache),
the local SVG, chain, cache and auto-lock registries, the icon finders
and the cache warmer, and the `ux_icon` Twig function for
templates compiled by
[php2rust-twig](https://github.com/php2rust/twigphp--Twig-rs).
`IconFactory` parses with php2rust-dom's `Dom\XMLDocument` subset
(php2rust/compatibility-tools PR #34). The cache registry uses
symfony-rs's symfony/cache port. Iconify and the Iconify on-demand
registry use symfony-rs's symfony/http-client port (`ScopingHttpClient`
over the given client or `HttpClient::create()`). The commands are not
ported yet.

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
| `Icon` as a PHP object (`Stringable`; copied by a cache pool's deep clone) | `src/Icon.php` | CacheIconRegistryTest, IconCacheWarmerTest |
| `IconFinderInterface`, `ChainIconFinder`: the names of several finders, each once; a finder that fails after some names (a PHP generator) gives an error item | `src/IconFinderInterface.php`, `src/Finder/ChainIconFinder.php` | ChainIconFinderTest (3) |
| `CacheIconRegistry`: `get($name, $refresh)` (`get_with_refresh()`), the name check, the pool's `get()` with `beta: INF` on refresh, the in-memory icons and `reset()`, over any symfony-cache-contracts `CacheInterface` | `src/Registry/CacheIconRegistry.php` | CacheIconRegistryTest (5, 4 provider cases) |
| `IconCacheWarmer`: `warm()` (refresh, `IconNotFoundException` to `onFailure`), `isOptional()`, `warmUp()` that never fails. http-kernel's `CacheWarmerInterface` is not ported, so these are inherent methods | `src/IconCacheWarmer.php` | IconCacheWarmerTest (4) |
| `AutoLockIconRegistry`: the inner icon, written to the local directory, a write failure logged as a warning; `LocalSvgIconRegistry::add()` with symfony/filesystem's `dumpFile()` | `src/Registry/AutoLockIconRegistry.php`, `src/Registry/LocalSvgIconRegistry.php` | AutoLockIconRegistryTest (3) |
| `UXIconsExtension`: the `ux_icons` configuration tree (`icon_dir`, `default_icon_attributes`, `icon_sets` with the path/alias check, `aliases` as a string prototype, `iconify` with `on_demand`, `auto_lock` and `endpoint`, `ignore_not_found`) and `load()` (http-kernel's `ConfigurableExtension`): the service files, the `IconFinderInterface` autoconfiguration, the arguments of the registries, renderer, runtime, Iconify and lock command, the suffixes sorted longest first, and the on-demand and auto-lock registries | `src/DependencyInjection/UXIconsExtension.php`, `config/services.php`, `config/twig_component.php`, `config/asset_mapper.php` | UXIconsBundleTest (9) |
| `UXIconsBundle`: the bundle (the `ux_icons` extension; its path `vendor://symfony/ux-icons`, or the checkout's with `at()`) | `src/UXIconsBundle.php` | `kernel_recorded`: upstream's `tests/Fixtures/TestKernel.php` (FrameworkBundle, TwigBundle, TwigComponentBundle, UXIconsBundle) built on ux-icons' own install (`oracle/kernel/composer.json`, `scripts/record.sh ux-icons-kernel`); its compiled container dumps to PHP's XML |
| The services in a booted kernel: Rust constructors (`dependency_injection::register_classes()`) of `IconFactory`, `LocalSvgIconRegistry`, `ChainIconRegistry` and `ChainIconFinder` (their `tagged_iterator` read on each call), `CacheIconRegistry` (over the container's `PhpFilesAdapter` pool), `IconRenderer` and `IconCacheWarmer`, each a PHP object with its methods (`get`, `has`, `reset`, `renderIcon`, `icons`, `warm`, `warmUp`, `isOptional`); `Icon`'s `__serialize()`/`__unserialize()` for `VarExporter` (`Icon::register_serialization()`), so the pool's files hold icons. The interfaces are `Send + Sync` (a service is shared) | `src/Icon.php`, the classes named | Integration IconRendererTest (4) on upstream's `TestKernel` booted by `KernelTestCase` |
| The Twig services in a booted kernel (`dependency_injection::twig_services`, twig-bridge `service` objects, so each thread's `twig` environment makes its own): `UXIconRuntime` (also answering `renderIcon()` and `render()`, which `ComponentRuntime` calls for `<twig:ux:icon>`), `UXIconExtension`, `TemplateIconFinder` (the `twig` service's loader paths read on each `icons()`); with the feature `twig-component`, `UXIconComponent` declared to ux-twig-component. `ChainIconRegistry` creates its registries lazily, so an Iconify registry is not created before the local one answers. `build.rs` compiles the fixture templates and the `createTemplate()` strings for the test kernel | `src/Twig/UXIconRuntime.php`, `src/Twig/UXIconExtension.php`, `src/Twig/UXIconComponent.php`, `src/Finder/TemplateIconFinder.php`, `src/Registry/ChainIconRegistry.php` | Integration RenderIconsInTwigTest (1 of 3), CacheWarmupTest (1); testRenderIcons and testRenderAliasIcons are `#[ignore]`d: their icons come from the live api.iconify.design |
| `TemplateIconFinder`: the quoted `prefix:name` strings of the `*.twig` files under each `FilesystemLoader`'s paths (the main ones, then each namespace's; a chain's loaders in order) and the SVG files at the root of the icon directory, without duplicates. twig-rs loaders are not `Send`, so the finder takes the loaders' paths (`filesystem_loader_paths()`) | `src/Finder/TemplateIconFinder.php` | `template_icon_finder_test` (3 cases) against PHP's `icons()` (`scripts/record.sh template-icon-finder`) |
| `ImportIconCommand` (`ux:icons:import`): each name checked against the icon-name pattern, the sets' icons fetched in chunks, the `Imported` / `Not Found` lines, the error blocks; the files the local registry writes. The commands take a `dyn IconifyInterface` (the `Iconify` methods as a trait) | `src/Command/ImportIconCommand.php` | `commands_recorded` (6 cases) against PHP's `CommandTester` on a `MockHttpClient` (`scripts/record.sh ux-icons-commands`); upstream's tests call the live iconify.design API (pending) |
| `LockIconsCommand` (`ux:icons:lock`): the finder's names and the icon/set aliases, the icons that are not on disk (all with `--force`) fetched and saved, the verbose lines and the summary | `src/Command/LockIconsCommand.php` | `commands_recorded` (2 cases, two runs each on one directory) |
| `SearchIconCommand` (`ux:icons:search`): the set table (prefix or name match), the hint for one set, the set choice, the search with pages of 24 icons and the `Continue?` question (cursor moves), the error block (message when verbose), `interact()` and `complete()` | `src/Command/SearchIconCommand.php` | `commands_recorded` (13 cases, interactive ones with inputs) |
| `WarmCacheCommand` (`ux:icons:warm-cache`): the comment, ` Warmed icon` / ` Failed to warm (potential) icon` lines when verbose, the success block; its container constructor over the `IconCacheWarmer` service. Upstream's WarmCacheCommandTest needs the `twig` service (pending) | `src/Command/WarmCacheCommand.php` | `warm_cache_command_test` (6, upstream's assertions on an in-memory warmer) |
| `Iconify`: `metadataFor()`, `fetchIcon()` (aliases, the icon, response and set width/height for the `viewBox` with the 16 default, the `IconNotFoundException` texts for a missing set, a non-200 status, a JSON error, a missing body and a body that is not valid SVG), `fetchIcons()` (names sorted, the name and length `\InvalidArgumentException`s, the `Accept` header and `icons` query, icons with an invalid body left out), `hasIconSet()`, `getIconSets()`, `searchIcons()`, `chunk()` (lazy, with its errors when the iteration reaches them), the sets kept in the cache as `iconify-sets` | `src/Iconify.php` | IconifyTest (18) |
| `IconifyOnDemandRegistry`: `prefix:name` (else the `IconNotFoundException`), the prefix aliases. `HttpClientNotInstalledException` is n/a: the HTTP client is always a dependency | `src/Registry/IconifyOnDemandRegistry.php` | IconifyOnDemandRegistryTest (1) |

Nothing outside this table is claimed. `IconTest::testSerialize` is n/a:
it tests PHP's `serialize()` of an `Icon`, and the port has no PHP
serializer (`Icon` is `Clone`).
