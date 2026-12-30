<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Pagination

Private workspace crate: a port of `symfony/ux-pagination` v3.9.0 (`4dac1a82`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

Offset, lookahead and cursor pagination of arrays and callables, with
page navigation, page URLs (query parameter, route, request query
string), signed cursors, an info line, and Twig themes (`default`,
`bootstrap`, `tailwind`) with the `ux_pagination()` function.

```rust
use symfony_ux_pagination::test::{PaginatorFactory, PaginatorFactoryArgs};
use symfony_ux_pagination::{NumberedPaginationInterface as _, PaginationInterface as _};
use php_value::{PhpArray, Value};

let paginator = PaginatorFactory::create(PaginatorFactoryArgs {
    default_per_page: 2,
    ..PaginatorFactoryArgs::default()
})
.unwrap();
let source = Value::Array(PhpArray::list((1..=5).map(Value::Int)));
let pagination = paginator.paginate(source, Some(2), None).unwrap();
assert_eq!(vec![Value::Int(3), Value::Int(4)], pagination.get_items().unwrap());
assert_eq!(Some("/?page=3".to_owned()), pagination.get_next_url().unwrap());
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| The exceptions (classes, messages, HTTP status codes) | `src/Exception/*.php` | ExceptionInterfaceTest, ExceptionValueTest, OutOfRangePageExceptionTest |
| `Navigation` (sliding, fixed and full modes, gaps, the page limit), `PageLink`, `PaginationUrlGenerator` (query parameter, route, base path, query string policies, cursor URLs, absolute URLs) | `src/Navigation/*.php` | NavigationTest, PageLinkTest, PaginationUrlGeneratorTest |
| The array and callable adapters (offset, lookahead, cursor slices; cursor values of arrays, objects, getters and dates) | `src/Adapter/ArrayPaginationAdapter.php`, `src/Adapter/CallablePaginationAdapter.php`, `src/Adapter/CursorValuesTrait.php` | ArrayPaginationAdapterTest, CallablePaginationAdapterTest, CursorValuesTraitTest, ArrayCursorInvariantTest |
| `CursorCodec` (HMAC-SHA256 signed base64url tokens), `CursorOrder`, `CursorBoundary`, `CursorSlice` | `src/Cursor/*.php` | CursorCodecTest, CursorValueObjectTest |
| `Pagination`, `CursorPagination`, `PaginationInfoFormatter` | `src/Pagination.php`, `src/CursorPagination.php`, `src/PaginationInfoFormatter.php` | PaginationTest, CursorPaginationTest, PaginationInfoFormatterTest |
| `PaginationBuilder`, `CursorPaginationBuilder`, `Paginator`, `PaginatorInterface`, `Test\PaginatorFactory` (the page and cursor of the request, `BadRequestHttpException` for an invalid page) | `src/PaginationBuilder.php`, `src/CursorPaginationBuilder.php`, `src/Paginator.php`, `src/PaginatorInterface.php`, `src/Test/PaginatorFactory.php` | PaginationBuilderTest, CursorPaginationBuilderTest, PaginatorTest, PaginatorInterfaceTest, PaginatorFactoryTest |
| `PaginationRenderer`, `PaginationExtension` (`ux_pagination()`, `render()`), the themes; the result classes as objects in templates | `src/Twig/*.php`, `templates/theme/*.html.twig` | PaginationRendererTest, PaginationExtensionTest, TemplateIntegrationTest |
| `DoctrineDbalAdapter` (offset, lookahead and cursor slices of a DBAL `QueryBuilder`, its count query, the cursor context of the SQL and its parameters, cursor parameter names that keep the application's), with the `doctrine-dbal` feature | `src/Adapter/DoctrineDbalAdapter.php` | DoctrineDbalAdapterTest, DoctrineDbalCursorInvariantTest, CursorPaginationBuilderTest (DBAL row), UXPaginationExtensionTest (DBAL row) |
| `DoctrineOrmAdapter` (offset, lookahead and cursor slices of an ORM `QueryBuilder`, Doctrine's `Paginator` for fetch-joined collections, its count query with `DISTINCT` only for collection or unknown joins, the rejection of `GROUP BY`, `HAVING` and several roots, the cursor fields and their identifier tie-breakers, date cursor values, the cursor context of the DQL and its parameters with entity identifiers), with the `doctrine-orm` feature | `src/Adapter/DoctrineOrmAdapter.php` | DoctrineOrmAdapterTest, DoctrineCursorInvariantTest, UXPaginationExtensionTest (ORM row) |
| `ComponentWithPaginationTrait` (the page live prop and its URL parameter, the cached result, the page actions, the captured page route, the link attributes of the live action), with the `live-component` feature | `src/LiveComponent/ComponentWithPaginationTrait.php` | ComponentWithPaginationTraitTest |
| `UXPaginationBundle` (configuration tree and its validation, named paginators and their autowiring aliases, the cursor secret, the adapter tag and priorities, the Twig renderer and themes, the AssetMapper path), `config/services.php`, `config/twig.php` | `src/UXPaginationBundle.php`, `config/*.php` | ConfigurationTest, UXPaginationExtensionTest, CursorSecretLifecycleTest, UXPaginationBundleAssetMapperTest, UXPaginationBundleTest |

| The whole chain in a real kernel (`FrameworkBundle`, `TwigBundle`, `StimulusBundle`, `TwigComponentBundle`, `LiveComponentBundle`, `UXPaginationBundle`): autowiring and named paginators, a controller argument, the Twig function and the `<twig:ux:pagination>` component with translations and themes, the bundle template override, an ORM `QueryBuilder`, cursor rendering, and live component actions with `ComponentWithPaginationTrait` | `src/UXPaginationBundle.php`, `src/Twig/PaginationExtension.php`, `src/LiveComponent/ComponentWithPaginationTrait.php` | UXPaginationIntegrationTest |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| Items and sources | `mixed` | `php_value::Value` | the port keeps PHP's values |
| `instanceof` on adapters and results | `instanceof OffsetAdapterInterface` ... | `as_offset()`, `as_lookahead()`, `as_cursor()`, `as_numbered()` | Rust has no `instanceof` on trait objects |
| Named arguments of constructors and `PaginatorFactory::create()` | named arguments | `*Args` structs with `Default` or `new(required...)` | Rust has no named arguments |
| `fromCallbacks()` | `fromCallbacks` | `call_from_callbacks` | the `from_` prefix is for constructors in Rust |
| Templates | compiled at run time by Twig | compiled ahead of time by `twig::compiler` (the tests' build.rs) | the Twig port has no run-time compiler |
| `map()`, `throwOnOutOfRange()` from templates | callable | not callable | one takes a PHP callable, the other returns the object itself |
| A third-party `PaginationInterface` in the renderer | any object | an object whose class is registered with `register_pagination_class()` | a PHP object value cannot be cast to a Rust trait |
| Service classes in the container | PHP objects | `register_classes()` adds their constructors to the DI class registry | the DI port builds services from registered Rust constructors |
| A DBAL `QueryBuilder` source | the builder object, cloned by each call | `DbalQueryBuilderObject`: the connection and a closure that sets up a new builder for each call | DBAL's Rust builder borrows its connection |
| An ORM `QueryBuilder` source | the builder object, cloned by each call | the Doctrine bridge's `QueryBuilderObject`: a closure that makes a new builder for each call | the ORM's Rust builder is not `Send`, and services and sources are shared across threads |
| Test entities (`tests/Fixtures/Entity`) | PHP classes | declared from `tests/data/orm_classes.json` (recorded through PHP's reflection by `oracle/recorders/pagination_orm_classes.php`), with their method bodies in `tests/adapter/orm_support.rs` | Rust has no run-time class declaration |
| Database calls of the adapters | synchronous | the async DBAL and ORM calls run to the end at their first poll; a driver that suspends gives a `LogicException` | the adapter API is synchronous, as PHP's is; `pdo_sqlite`, `pdo_mysql` and `pdo_pgsql` finish at the first poll |
| `class_exists(Doctrine\DBAL\Query\QueryBuilder::class)`, `class_exists(Doctrine\ORM\QueryBuilder::class)` | the installed packages | the `doctrine-dbal` and `doctrine-orm` cargo features | Rust has no run-time class lookup |
| `ComponentWithPaginationTrait` | a trait with properties and attributes | a Rust trait over the component's `PaginationState`; `with_trait_attributes()` adds the trait's `#[LiveProp]`s, `#[LiveAction]`s and `#[LiveArg]` to a component's class | Rust traits have no fields, and the port's class model has no attributes |
| The integration test's kernel | PHP's classes, autoloaded | the classes PHP declared, recorded by `oracle/recorders/pagination_kernel.php` (`tests/data/kernel.json`), with the Rust constructors of their services; the fixture components' methods in `tests/integration/kernel_fixtures.rs` | Rust has no run-time class declaration |
| `#[AsTwigFunction]` on `PaginationExtension` | `AttributeExtension` reads the attributes | the test kernel constructs `AttributeExtension` for `PaginationExtension` with its `ux_pagination` callable | symfony-rs has no constructor for `AttributeExtension` |
| Reflection tests (`#[\SensitiveParameter]`, return types, absent methods) | reflection | `Debug` hides the secret; the compiler checks the signatures | Rust has no reflection |
