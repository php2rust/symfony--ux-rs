<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX CSS

Private workspace crate: a port of `symfony/ux-css` v3.9.1 (`84da7ed7`).
MIT; Symfony source and tests copyright Fabien Potencier. The files of
`resources/` are copied unchanged from the package.
Unofficial, not affiliated with or endorsed by Symfony, PHP or Panda CSS.

`css()` and `cva()` write styles in Twig templates; the bundle writes one
stylesheet with the atomic CSS of all the templates.

## Why the engine is ported

Rust has other engines for atomic CSS (the engine of Panda CSS 2, encre-css,
cssengine, zoecss) and for CSS syntax (lightningcss). Panda publishes no
separate crate, and the others have different class names, rules and
messages. An application that is moved must keep its class names and its
stylesheet, so this crate ports the PHP engine itself.

## Contract

| Contract | Source | Evidence |
|---|---|---|
| The engine: class names, conditions, breakpoints, tokens, utilities, selectors, the reset, the stylesheet, `static_css` | `src/Engine/*.php` | Engine\*Test; the golden files that upstream recorded from Panda (Golden\*Test) |
| `CssGenerator`: `generate()` and `generateWithClassNames()`, readable and compact | `src/CssGenerator.php` | CssGeneratorTest |
| `StyleValidator`: unknown properties, conditions, tokens and values, with PHP's messages and suggestions | `src/Validation/*.php` | Validation\*Test |
| `CssClassList` (merges through `html_attr_merge`) and `Cva` | `src/CssClassList.php`, `src/Cva.php` | CssClassListTest, CvaTest |
| Twig: `css()` and `cva()`; calls with constants are resolved when the template compiles, invalid ones are syntax errors with the line of the mistake | `src/Twig/*.php` | Integration\CssFunctionTest, CvaFunctionTest, TwigComponentTest |
| `StylesheetDumper`, `StylesheetListener`, `StylesheetCacheWarmer`: the stylesheet at cache warm-up and, in debug, before a response | `src/Dumper/*.php`, `src/EventListener/*.php`, `src/CacheWarmer/*.php` | Integration\StylesheetFileTest |
| `ReferenceDumper`, `ReferenceDumpPass`: `config/reference_css.php`, byte-equal to PHP's | `src/Reference/*.php`, `src/DependencyInjection/Compiler/*.php` | Reference\*Test, Integration\ReferenceFileTest |
| `UXCssBundle`: the configuration, the services, the compiler passes | `src/UXCssBundle.php` | Integration\ConfigurationTest; `bundle_recorded.rs` compares the reference of the configuration and the service definitions with those that PHP recorded (`scripts/record.sh css-kernel`) |

Nothing outside this table is claimed. Not ported: `tests/Benchmark`,
`tools/` and `assets/test/` (the package's own development tools).

## Use

twig-rs compiles templates in a build script, so the build script needs the
configuration of `ux_css`. `CssExtension::from_config()` makes the extension
of a configuration without a container:

```rust,ignore
let css = CssExtension::from_config(&config)?;
let env = Environment::with_options(vec![Rc::new(css)], options)?;
let module = compiler::compile_set_with(&env, &files, &[], false)?;
```

A build script can depend on this crate. `build.rs` of the crate itself
shows the complete steps. Keep one source for the configuration, for example
a JSON file that the build script and the kernel both read.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Compiled templates after a change of the configuration | the container clears the compiled templates, and Twig compiles them again | the templates are a part of the program; the build script compiles them again when the configuration changes | twig-rs compiles templates to Rust |
| `config/reference_css.php` after an update of the package | written again when a file of the package changes | written again when the file of the program changes | the package is a part of the program |
| Text that is not valid UTF-8 in a style | `Style values must be valid UTF-8.` or `The class name "…" is not valid UTF-8.`, by the function that finds it | always `Style values must be valid UTF-8.` | the engine works on Rust text |
| Class of the syntax errors of `css()` and `cva()` | `CssSyntaxError`, a subclass of `Twig\Error\SyntaxError` | a `twig::Error` of the class `Twig\Error\SyntaxError`; `css_syntax_error::is()` tells them apart, and the cache warmer throws `CssSyntaxError` | twig-rs has a closed set of error classes |
| PHP closures in the configuration of `Engine` | a utility can have a closure as its `transform` | `Transforms` holds Rust functions; a configuration value cannot | no PHP closures |
