<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony UX Inspector

Private workspace crate: a port of `symfony/ux-inspector` v3.9.0 (`d7ef57f0`).
MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

A browser inspector for Stimulus controllers, Live Components and Turbo
frames. While `kernel.debug` is true, a response listener puts a
`<script type="module">` tag into each HTML page and a `<ux-inspector>`
element into its body; a route (`/_ux/inspector.js`) serves the bundled
module (`assets/dist/inspector.js`, a copy of upstream's built file).

## Contract

| Contract | Source | Evidence |
|---|---|---|
| `InjectInspectorListener`: which responses get the tags (HTML only, main requests, not excluded paths, not XHR, Turbo frames or streams, downloads, redirections, fragments), where they go (the first real `<head>`/`<body>` pair, raw-text elements skipped, case-insensitive tags), the escaped script URL and `data-config` JSON | `src/EventListener/InjectInspectorListener.php` | InjectInspectorListenerTest (36) |
| `UXInspectorBundle`: configuration (`enabled`, `pull_tab`, `exclude_paths`, `ignore_selectors`), the services and their arguments, the controller only when enabled, `enabled` false outside debug | `src/UXInspectorBundle.php` | ConfigurationTest (6), UXInspectorExtensionTest (18) |
| `InspectorRouteLoader`, `config/routes.php` (a `service` route import, with a prefix), `InspectorController` (`BinaryFileResponse`, `private, no-cache`, xxh128 `ETag`, 304), the run-time services of a booted container (`dependency_injection::service_objects`) | `src/Routing/InspectorRouteLoader.php`, `config/routes.php`, `src/Controller/InspectorController.php` | InspectorTest (5; testDoesNotRegisterAnAssetMapperPath creates `test.asset_mapper` with the test's constructors of the `asset_mapper` services, `tests/asset_mapper_services.rs`, as symfony-rs has none yet); `kernel_recorded` (the compiled container of upstream's `InspectorKernel` equals PHP's) |

Nothing outside this table is claimed.

## Known differences from PHP

| Area | PHP | This port | Why |
|---|---|---|---|
| The bundle's path | `dirname(__DIR__)` of the installed package | `vendor://symfony/ux-inspector` | the port has no package directory on disk |
| `InjectInspectorListenerTest`'s `Dom\HTMLDocument` checks | PHP's HTML5 parser (lexbor) | the [`scraper`](https://crates.io/crates/scraper) crate (html5ever), test-only | an HTML5 parser with CSS selectors; searched crates.io for HTML5 parsers: html5ever (through scraper) is the maintained, spec-following one |
| The test kernel's error pages | `CliErrorRenderer` (PHPUnit runs in the CLI) | `HtmlErrorRenderer` (`APP_RUNTIME_MODE=web=1`) | symfony-rs has no `CliErrorRenderer` constructor; the tests check only the status codes of those pages |
