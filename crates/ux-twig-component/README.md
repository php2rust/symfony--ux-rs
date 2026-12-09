# Symfony UX TwigComponent

Private workspace crate: a port of `symfony/ux-twig-component` v3.6.0 (`2af0f266`), as installed by
symfony/demo. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The `<twig:...>` syntax is ported: `TwigPreLexer` rewrites it into Twig
tags, and `ComponentLexer` runs it before the Twig lexer of
[php2rust-twig](https://github.com/php2rust/twigphp--Twig-rs) (its
`LexerOverride` and `Environment::set_lexer()`, PR #99). The tags, nodes
and runtime wait for the component classes, which need a port of
symfony/property-access. Nothing outside this table is claimed.

| Contract | Source | Evidence |
|---|---|---|
| `TwigPreLexer`: `preLexComponents()` (components with static, dynamic, spread and boolean attributes, `<twig:block>`, the default `content` block, `<twig:component is/:is>`, verbatim, comments, Twig expressions and tags copied as they are, `\r\n`, the `SyntaxError` texts and lines) | `src/Twig/TwigPreLexer.php` | TwigPreLexerTest (2 tests, 116 provider cases) |
| `ComponentLexer`: `tokenize()` on the pre-lexed source, under the template's name and path | `src/Twig/ComponentLexer.php` | 10 templates (ComponentLexerTest's and edge cases) tokenized by PHP 8.4.27 with twig/twig v3.30.0 |
| `ComponentTemplateFinder`: `findAnonymousComponentTemplate()` (`<dir>/<name>.html.twig`, `<dir>/<name>/index.html.twig`, then `@Bundle/components/...`), over a twig `Loader`; `ComponentTemplateFinderInterface` | `src/ComponentTemplateFinder.php`, `src/ComponentTemplateFinderInterface.php` | ComponentTemplateFinderTest (4) |
| `ComponentAttributes`: `__toString()` as `html_attr` prints the attributes (nested `ns:name` keys left out, Alpine.js/Vue.js directives kept), `render()` (marks an attribute as printed), `all()`, `defaults()` (array, `StimulusAttributes` or `Traversable`; `MergeableInterface` merge, `class`/`data-controller`/`data-action` prepended), `only()`, `without()`, `remove()`, `nested()`, `has()`, `count()`; a PHP object (`Stringable`, `IteratorAggregate`, `Countable`) | `src/ComponentAttributes.php` | ComponentAttributesTest (31; 1 n/a: the missing-argument `TypeError`) |
