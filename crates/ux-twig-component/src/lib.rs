//! Port of symfony/ux-twig-component v3.6.0: so far the `<twig:...>`
//! syntax (`TwigPreLexer`, `ComponentLexer`), `ComponentAttributes` and
//! `ComponentTemplateFinder`. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod component_attributes;
pub mod component_template_finder;
pub mod component_template_finder_interface;
pub mod twig;
