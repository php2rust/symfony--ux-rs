//! Port of `Symfony\UX\Map\Twig\MapExtension` (internal): the `ux_map`
//! function, whose runtime is [`super::map_runtime::MapRuntime`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Twig/MapExtension.php

use std::any::Any;

use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::{TwigCallable, named_functions};

use super::callables;

/// `MapExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Twig\\MapExtension";

/// `final class MapExtension extends AbstractExtension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MapExtension;

impl Extension for MapExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_ux_map::twig::map_runtime",
            crate::twig::map_runtime,
            [ux_map_function]
        )
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
