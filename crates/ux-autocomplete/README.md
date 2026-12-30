<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Autocomplete

Private workspace crate: a port of `symfony/ux-autocomplete` v3.9.1 (`2b73e2a8`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The package turns a form choice field into an autocomplete field: the
`autocomplete` option of `ChoiceType`/`EntityType`, the
`#[AsEntityAutocompleteField]` form types (`BaseEntityAutocompleteType`),
the autocompleters behind them (wrapped entity and choice types, or a
custom `AutocompleterInterface`), and the `ux_entity_autocomplete` JSON
endpoint (`AutocompleteController`) that searches Doctrine entities. It
runs on the symfony-rs form, Doctrine bridge and security crates and on
the ports of DoctrineBundle and Foundry (tests).

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `ChecksumCalculator` (the HMAC of the extra options) | `src/Checksum/ChecksumCalculator.php` | ChecksumCalculatorTest (5) |
| Form side: `AutocompleteChoiceTypeExtension` (the `autocomplete*` options and view variables), `AsEntityAutocompleteField`, `BaseEntityAutocompleteType`, `AutocompleteChoiceType`, `AutocompleteTypeTrait`, the wrapped autocompleters | `src/Form/*.php` | AsEntityAutocompleteFieldTest (1), AutocompleteChoiceTypeExtensionTest (3), AutocompleteFormRenderingTest (10), BaseEntityAutocompleteTypeTest (7) |
| `AutocompleteResultsExecutor` (security check, Doctrine query, pagination, options-aware and generic autocompleters), `AutocompleterRegistry`, `AutocompleteResults` | `src/AutocompleteResultsExecutor.php`, `src/AutocompleterRegistry.php`, `src/AutocompleteResults.php` | Unit AutocompleteResultsExecutorTest (6), Integration AutocompleteResultsExecutorTest (1) |
| Doctrine: `EntityMetadata`, `EntityMetadataFactory`, `EntitySearchUtil` (searchable fields, associations, `LIKE` escaping), `DoctrineRegistryWrapper` | `src/Doctrine/*.php` | EntityMetadataTest (6), EntityMetadataFactoryTest (1), EntitySearchUtilTest (6) |
| `AutocompleteBundle`, `AutocompleteExtension` (services, the AssetMapper paths it prepends), `AutocompleteFormTypePass`, `config/routes.php`, `AutocompleteController`, the run-time services of a booted container (`service_objects`) | `src/AutocompleteBundle.php`, `src/DependencyInjection/*.php`, `config/routes.php`, `src/Controller/AutocompleteController.php` | AutocompleteFormTypePassTest (1), AutocompleteExtensionAssetMapperTest (3), WiringTest (4), ChoiceFieldAutocompleterTest (10), CustomAutocompleterTest (8), DirectAutocompleterTest (4), FieldAutocompleterTest (22), on upstream's test `Kernel` recorded by `scripts/record.sh autocomplete-kernel` |
| The translations of the bundle (`AutocompleteBundle` domain, 61 languages) | `translations/*.xlf` | TranslationFilesTest (2) |

Nothing outside this table is claimed. `EntityMetadataTest::testIsEmbeddedClassProperty` is empty upstream (`markTestIncomplete()`), so it is n/a.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `#[AsEntityAutocompleteField]` | read by reflection | the attributes a program declares with `as_autocomplete_field::declare_class_attribute()` | Rust has no class reflection |
| `filter_query` callables | receive the `QueryBuilder` | receive it through a thread-local slot (`QueryBuilder` is not `Send`) | Rust ownership |
| `security` option with `$this` | the form type object | a generic object that names the form type's class | the form type is not a PHP object |
| MakerBundle's `make:autocomplete-field` | registered when MakerBundle is installed | not ported | no upstream test uses it |
| The test kernel (tests only) | symfony/form's types take the translator; FrameworkBundle constructs `UploadValidatorExtension` | the form types get a null translator and `UploadValidatorExtension` has a test-side constructor | symfony-rs does not construct a translator for the form types or the extension |
| Functional tests (tests only) | zenstruck/browser | a small browser over `WebTestCase` (`tests/browser.rs`); `assertJsonMatches()` evaluates JMESPath with the `jmespath` crate | zenstruck/browser is not ported; the tests use a few of its methods |
