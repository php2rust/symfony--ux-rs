//! Port of `Symfony\UX\Map\Twig\UXMapComponent` (internal).
//!
//! The `UX:Map` Twig component. Its public properties only describe the
//! component's props: [`super::map_runtime::MapRuntime`] renders it (the
//! runtime is the component's `ux.twig_component.twig_renderer`), so no
//! instance is made.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Twig/UXMapComponent.php

/// `UXMapComponent::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Twig\\UXMapComponent";

/// The component's props: its public properties.
pub const PROPS: [&str; 10] = [
    "zoom",
    "minZoom",
    "maxZoom",
    "center",
    "fitBoundsToMarkers",
    "markers",
    "polygons",
    "polylines",
    "circles",
    "rectangles",
];
