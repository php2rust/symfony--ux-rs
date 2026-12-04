# Symfony StimulusBundle

Private workspace crate: a port of `symfony/stimulus-bundle` v3.6.0 (`3a042de9`), as installed by
symfony/demo. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The Twig side is ported: the `stimulus_controller`, `stimulus_action`
and `stimulus_target` functions and filters, for templates compiled by
[php2rust-twig](https://github.com/php2rust/twigphp--Twig-rs). The
AssetMapper loader, the bundle and its dependency-injection extension
wait for ports of symfony/asset-mapper, symfony/dependency-injection and
symfony/http-kernel bundles.

```rust
use php_value::{PhpArray, Value};
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;

let attributes = StimulusHelper::new(None).create_stimulus_attributes();
let mut values = PhpArray::new();
values.insert("locale", Value::from("fr"));
attributes
    .add_controller(b"country-picker", &values, &PhpArray::new(), &PhpArray::new())
    .unwrap();
attributes.add_action(b"country-picker", b"refresh", Some(b"change"), &PhpArray::new()).unwrap();
assert_eq!(
    b"data-controller=\"country-picker\" data-action=\"change->country-picker#refresh\" data-country-picker-locale-value=\"fr\"",
    attributes.render().unwrap().as_bytes(),
);
```

To use the Twig functions, register `StimulusTwigExtension` (from
`symfony_stimulus_bundle::twig::stimulus_twig_extension`) in the
environment that compiles the templates and in the one that renders
them. `StimulusTwigExtension::default()` escapes with the environment
that renders the template, as the bundle's service wiring does.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `StimulusAttributes`: `addController()` (values, classes, outlets), `addAction()` (event names, parameters), `addTarget()`, `addAttribute()`, `__toString()` (names escaped with `html_attr`, values with `html`), `toArray()`, `toEscapedArray()`, `getIterator()`; name normalization (`normalizeControllerName()`, `normalizeEventName()`, `normalizeKeyName()`) and value formatting (JSON for non-scalars, `true`/`false`) | `src/Dto/StimulusAttributes.php` | StimulusAttributesTest (13 tests, 10 provider cases); oracle `normalize_key` (39), `normalize_controller` (10), `normalize_event` (14), `formatted` (24), `scenarios` (20: coercion, `TypeError`s, int-like keys, the `string` return type of `escape()`) |
| The object as a PHP object: `Stringable`, `IteratorAggregate`, its public methods callable from templates (`.toArray`, `.toEscapedArray`), the filters adding to the same object | `src/Dto/StimulusAttributes.php` | oracle `templates` (`for` loops, method calls, `same object`) |
| `StimulusHelper`: `createStimulusAttributes()`, with the given environment's escaper or a new environment's | `src/Helper/StimulusHelper.php` | StimulusHelperTest `testCreateStimulusAttributes` |
| `StimulusTwigExtension`: the three functions and three filters, `is_safe` `html_attr`, PHP's coercive argument types and `TypeError` texts; compile-time argument errors | `src/Twig/StimulusTwigExtension.php` | StimulusTwigExtensionTest (7 tests, 17 provider cases); oracle `templates` (26: autoescape `html`, `js`, `html_attr`, off; `raw`, `e`; errors) |
| `UxPackageReader`, `UxPackageMetadata`: the `symfony` key of a UX package's `assets/package.json` or `Resources/assets/package.json` under `<projectDir>/vendor` | `src/Ux/UxPackageReader.php`, `src/Ux/UxPackageMetadata.php` | UxPackageReaderTest (2) |

Nothing outside this table is claimed. Pending: `src/AssetMapper/*`,
`src/DependencyInjection/*`, `src/StimulusBundle.php`,
`config/services.php`, and StimulusHelperTest `testIsAutowirable` (it
boots a kernel).

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The escaper of `StimulusAttributes` | asks the environment for its `EscaperRuntime` on each escape | a copy of the environment's `EscaperRuntime`, made with the object | `PhpObject`s are `Send + Sync` and the Twig environment is not; the `html` and `html_attr` strategies it uses cannot change |
| `(string)` of an object whose `__toString()` fails (a class or outlet that is `null`, an array or an object) | the `TypeError` of `escape()` | `PhpObject::to_php_string()` gives `None`, so Twig prints `''`; `StimulusAttributes::render()` returns the `TypeError` | `PhpObject::to_php_string()` cannot return an error |
| Where `UxPackageReader` looks for a package | Composer's `InstalledVersions::getInstallPath()`, then `<projectDir>/vendor/<package>` | `<projectDir>/vendor/<package>` | a Rust application has no Composer install data |
| `TypeError` texts | name the PHP file and line of the call (`, called in <file> on line <n>`) | without them | compiled templates have no PHP call site; the recorder removes them |
| `normalizeKeyName()` cache | a static array of normalized names | none | the result is the same; it is an optimization |

The vectors in `tests/data/stimulus_bundle.json` were recorded with PHP
8.3.6 (`ORACLE=local scripts/record.sh stimulus-bundle`): the cloud
session had no Docker for the PHP 8.4 oracle. Record them again with
`scripts/record.sh stimulus-bundle` to confirm them on 8.4.
