<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony--ux-rs

## Purpose

The main purpose of php2rust is to support the migration of applications
built on PHP's Symfony framework to Rust. The long-term goal is to replace
all non-Rust code in those applications while preserving application behavior.

Dependencies are ported as separate projects to keep the code modular,
reduce complexity, and make each component easier to develop and maintain.

**These ports are migration components, not drop-in replacements for PHP
packages.** They provide building blocks for converting applications to Rust;
they are not intended to be installed in an existing PHP application as
package substitutes. Supported behavior is limited to each project's
documented scope.

An unofficial Rust port of the [Symfony UX](https://github.com/symfony/ux) packages, one crate per package: first the ones symfony/demo installs, then the other packages of the symfony/ux monorepo. StimulusBundle (all of its tests), TwigComponent and UX Icons are ported (the UX Icons tests that call the live Iconify API are skipped when it cannot be reached); LiveComponent is ported (its 2 n/a tests fail in PHP itself). The upstream revisions are recorded in `parity/packages.tsv`; the current scope of each is in its crate README: [StimulusBundle](crates/stimulus-bundle/README.md), [TwigComponent](crates/ux-twig-component/README.md), [LiveComponent](crates/ux-live-component/README.md), [Icons](crates/ux-icons/README.md), [Chart.js](crates/ux-chartjs/README.md), [React](crates/ux-react/README.md), [Vue](crates/ux-vue/README.md), [Translator](crates/ux-translator/README.md), [Router](crates/ux-router/README.md), [CalendarLink](crates/ux-calendar-link/README.md), [Map](crates/ux-map/README.md) and its [Leaflet](crates/ux-leaflet-map/README.md) and [Google Maps](crates/ux-google-map/README.md) bridges (all of their tests ported), [Dropzone](crates/ux-dropzone/README.md) (one upstream test fails in PHP itself) and [Inspector](crates/ux-inspector/README.md) (all of its tests). [Pagination](crates/ux-pagination/README.md) is ported (all of its tests), [Cropper.js](crates/ux-cropperjs/README.md) is ported (3 tests for intervention/image 2 are n/a; images go through the `image` crate), [Toolkit](crates/ux-toolkit/README.md) is ported (all of its tests, on ports of league/commonmark, tailwind-merge-php, twig-tailwind-extra and symfonycasts/tailwind-bundle), [Turbo](crates/ux-turbo/README.md) and [Notify](crates/ux-notify/README.md) are ported (all of their tests, on ports of symfony/mercure and symfony/mercure-bundle), [Autocomplete](crates/ux-autocomplete/README.md) is ported (all of its tests; one empty upstream test is n/a), [Native](crates/ux-native/README.md) is ported (all of its tests), and [Image](crates/ux-image/README.md) is ported with its [Cloudflare](crates/ux-cloudflare-image/README.md), [Cloudinary](crates/ux-cloudinary-image/README.md), [Imagor](crates/ux-imagor-image/README.md), [imgix](crates/ux-imgix-image/README.md), [IPX](crates/ux-ipx-image/README.md) and [KeyCDN](crates/ux-keycdn-image/README.md) bridges (all of their tests). [CSS](crates/ux-css/README.md) and [Upload](crates/ux-upload/README.md) are ported (the tests that do not apply to Rust are in `parity/symfony`).

## Checks

There is no hosted CI. Run every gate locally, from any directory:

```sh
python scripts/port_check.py
```

It runs `cargo +nightly fmt --check` (rustfmt.toml has nightly-only options),
clippy with `-D warnings` (the workspace has no optional features, so
this covers `--all-features`), `cargo test --workspace --all-features`,
the script tests and the sources, parity and classes checks.
It reuses `dev_check.py full`, which runs the same with
the pinned toolchain's `cargo fmt`. Every check runs even after a
failure; the failures are listed at the end.

Not affiliated with or endorsed by the Symfony project. See LICENSE and LICENSE-UPSTREAM for the MIT licenses and copyright notices.
