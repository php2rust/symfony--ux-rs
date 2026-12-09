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
| `MountedComponent`: name, component object, `ComponentAttributes`, input props (`LogicException` when not created from them), extra metadata and provided context (`InvalidArgumentException` for a missing key); a PHP object handle (`MountedComponentHandle`) | `src/MountedComponent.php` | through ComponentStackTest |
| `ComponentStack`: `push()`, `pop()`, `getCurrentComponent()`, `getParentComponent()`, `hasParentComponent()`, `getIterator()` (current first) | `src/ComponentStack.php` | ComponentStackTest (1) |
| `BlockStack`: `convert()` (outer blocks renamed `outer__<name>_<mt_rand>`) and `__call()` (`call()`: the new name or `outer__block_fallback`). PHP reads the `Template` objects of the call stack with `debug_backtrace()`; here the caller gives them as `TemplateFrame`s (name and embedded index), innermost first. twig-rs keeps no such stack yet, so the component nodes that pass it are not ported | `src/BlockStack.php` | no upstream unit test; unit tests of the backtrace scan |
| `ComponentMetadata`: the getters over the configuration array (`getName()`, `getTemplate()`, `getTemplateFromMethod()`, `getClass()`, `getServiceId()`, `isPublicPropsExposed()`, `isAnonymous()`, `getAttributesVar()`, the mount hooks, `get()`) | `src/ComponentMetadata.php` | through ComponentFactoryTest |
| `ComponentFactory`: `metadataFor()` (configuration, anonymous templates, the class map, the "Did you mean" message with PHP's `levenshtein()`), `create()`, `get()`, `mountFromObject()` (`PreMountEvent`, `#[PreMount]` hooks, `mount()` with its parameters from the data, the other data written with the property accessor, `PostMountEvent` and `#[PostMount]` hooks, the attributes), `reset()`. PHP's Twig `Environment` argument is its `EscaperRuntime` here | `src/ComponentFactory.php` | ComponentFactoryTest (unit, 3); the kernel tests are pending |
| `AnonymousComponent`, `PreMountEvent`, `PostMountEvent` | `src/AnonymousComponent.php`, `src/Event/PreMountEvent.php`, `src/Event/PostMountEvent.php` | through ComponentFactory |
| `ComponentProperties`: `getProperties()` (public properties on request, `#[ExposeInTemplate]` properties through their getter or the property accessor, methods, `destruct`), `warmup()` and the cache item, the `LogicException` for exposed methods with required parameters. The attributes come as data (`attribute::ComponentClass`), as php-value's class model has no attributes | `src/ComponentProperties.php`, `src/Attribute/ExposeInTemplate.php` | the kernel tests (pending) |
| `ComputedPropertiesProxy`: `__call()` (public property, `ArrayAccess` offset, then `name()`, `getName()`, `isName()`, `hasName()` computed once; the `InvalidArgumentException` and `LogicException` texts) | `src/ComputedPropertiesProxy.php` | ComputedPropertiesProxyTest (8) |
