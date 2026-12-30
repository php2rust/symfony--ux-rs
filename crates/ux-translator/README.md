<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Translator

Private workspace crate: a port of `symfony/ux-translator` v3.9.1 (`d8f13738`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The PHP side of the package is ported: the ICU message parser
(`Intl`), the message parameter extractors and the TypeScript printer,
`TranslationsDumper`, the cache warmer, the `ux:translator:warm-cache`
command, the bundle and its extension. The package's built JavaScript
(`assets/dist`) and `assets/package.json` are copied unchanged.

```rust
use symfony_ux_translator::message_parameters::extractor::ExtractorInterface as _;
use symfony_ux_translator::message_parameters::extractor::message_parameters_extractor::MessageParametersExtractor;

let parameters = MessageParametersExtractor
    .extract(b"Hello %name%, {{ count }} new messages")
    .unwrap();
assert_eq!(2, parameters.iter().count());
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `IntlMessageParser` (with `ErrorKind`, `Location`, `Position`, `SkeletonType`, `Type`, `Utils`): the AST of an ICU message, and its errors | `src/Intl/*.php` | IntlMessageParserTest (2 tests); the AST or error of 52 messages equals PHP's (`intl.json`) |
| `MessageParametersExtractor`, `IntlMessageParametersExtractor`, `TypeScriptMessageParametersPrinter` | `src/MessageParameters/**/*.php` | MessageParametersExtractorTest (1), IntlMessageParametersExtractorTest (3), TypeScriptMessageParametersPrinterTest (1); 44 cases equal PHP's (`message_parameters.json`) |
| `TranslationsDumper::dump()`: `index.js` and `index.d.ts` (locale fallbacks, messages, parameter types), included and excluded domains, keys patterns, and their errors | `src/TranslationsDumper.php` | TranslationsDumperTest (18 tests); 33 dumps equal PHP's (`dumper.json`) |
| `TranslationsCacheWarmer` (`isOptional()`, `warmUp()`) and `WarmCacheCommand` | `src/CacheWarmer/TranslationsCacheWarmer.php`, `src/Command/WarmCacheCommand.php` | TranslationsCacheWarmerTest, WarmCacheCommandTest; functional WarmCacheCommandTest, CacheWarmupCommandTest (1) |
| `Configuration`, `UxTranslatorExtension` (`load()`, `prepend()`: the `@symfony/ux-translator` asset path and the `var/translations` dump directory), the services (`config/services.php`), `UxTranslatorBundle`; the run-time services of a booted container (`dependency_injection::service_objects`) | `src/DependencyInjection/*.php`, `config/services.php`, `src/UxTranslatorBundle.php` | UxTranslatorExtensionAssetMapperTest (5); UxTranslatorBundleTest (2 kernels); DumpEnabledLocalesTest, DumpOnContainerBuildTest (2); `kernel_recorded` (the compiled containers of upstream's `EmptyAppKernel` and `FrameworkAppKernel` equal PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The bundle's path | `dirname(__DIR__)` of the installed package | `vendor://symfony/ux-translator` | the port has no package directory on disk |
| `Filesystem::appendToFile()` | symfony/filesystem | a local append in `TranslationsDumper` | symfony-filesystem has no `appendToFile()` yet |
| `kernel_recorded`, `FrameworkAppKernel` | `translator.default_path` is `%kernel.project_dir%/tests/Fixtures/translations` | the fixtures are embedded under `vendor://`; the test makes the `cache_vary` directories relative, as PHP does for the directories under the project directory | PHP's project directory is not here |
| DumpEnabledLocalesTest | `self::getContainer()` (the test container) | the booted kernel's container | the test reads parameters only, which both give |
