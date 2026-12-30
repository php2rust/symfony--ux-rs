<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Turbo

Private workspace crate: a port of `symfony/ux-turbo` v3.9.1 (`56c01d9a`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

The package integrates Hotwire Turbo with Symfony: the `TurboStream`
helper and `TurboStreamResponse`, Turbo Frame request detection, the
`turbo_*` Twig functions and the frame layout, the broadcasting of
Doctrine entity changes (`#[Broadcast]`, `BroadcastListener`,
`TwigBroadcaster`), and the Mercure bridge (stream sources, the
deprecated listen renderer, `TopicResolver` for the Mercure protocols
0.x and 1.0) on ports of symfony/mercure (`mercure`) and
symfony/mercure-bundle (`mercure-bundle`).

```rust
use symfony_ux_turbo::helper::turbo_stream;

assert_eq!(
    "<turbo-stream action=\"remove\" targets=\"#flash\"></turbo-stream>",
    turbo_stream::remove("#flash")
);
```

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `TurboStream` (append, prepend, replace, update, remove, before, after, refresh, action), `TurboStreamResponse`, `TurboFrame` (Turbo Frame requests and their id) | `src/Helper/TurboStream.php`, `src/TurboStreamResponse.php`, `src/TurboFrame.php` | TurboStreamTest (9), TurboFrameRequestTest (5) |
| Twig: `TurboRuntime` (`turbo_stream_from`, deprecated `turbo_stream_listen`, the renderer locators), `TwigExtension` (the `turbo_*` functions), the `@Turbo/layouts/frame.html.twig` layout | `src/Twig/*.php`, `templates/layouts/frame.html.twig` | TurboRuntimeTest (10), FrameLayoutTest (4) |
| Mercure bridge: `MercureStreamSourceRenderer`, `TurboStreamListenRenderer`, `TopicResolver`, `RegisterMercureHubsPass`, `Broadcaster` | `src/Bridge/Mercure/*.php`, `src/DependencyInjection/Compiler/RegisterMercureHubsPass.php` | MercureStreamSourceRendererTest (14), TurboStreamListenRendererTest (2), RegisterMercureHubsPassTest (6), BroadcasterTest (1) |
| `TurboBundle`, `TurboExtension` (configuration, the AssetMapper paths it prepends), `config/services.php`, `RequestListener`, the run-time services of a booted container (`service_objects`) | `src/TurboBundle.php`, `src/DependencyInjection/*.php`, `config/services.php`, `src/Request/RequestListener.php` | TurboExtensionTest (3), TurboExtensionAssetMapperTest (3), RequestListenerTest (1), TurboFrameRequestFunctionalTest (2) on upstream's `FrameworkAppKernel` recorded by `scripts/record.sh turbo-kernel` |
| Doctrine (feature `doctrine-orm`): `IdAccessor` with a `ManagerRegistry`, `BroadcastListener` (`onFlush`, `postFlush`, `#[Broadcast]` options), `ClassUtil` | `src/Broadcaster/IdAccessor.php`, `src/Doctrine/*.php`, `src/Attribute/Broadcast.php` | IdAccessorTest (2), BroadcastListenerTest (3), on entities recorded by `scripts/record.sh turbo-orm-classes` |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| `#[Broadcast]` attributes | read by reflection (or a doctrine/annotations reader) | the ones a program declares with `attribute::broadcast::declare_class_attributes()`; no annotations reader | Rust has no class reflection; doctrine/annotations is not ported |
| `BroadcastListener` broadcaster | any `BroadcasterInterface` | a `Send + Sync` broadcaster (the ORM's event listeners are shared between threads) | Rust ownership |
| `IdAccessor` manager | doctrine/persistence's `ObjectManager` | the ORM's `EntityManagerInterface` | the ORM is the one manager the port has |
| `class_exists()` of a topic class | the autoloader | `php::declare_class()` | Rust has no autoloader |
| The test kernel | twig-bridge's `ExpressionExtension` and `WebLinkExtension` | test-side stand-ins without their functions (no test template calls them) | symfony-rs does not construct them |
