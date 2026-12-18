//! Port of `Symfony\UX\Icons\Twig\UXIconComponent`.
//!
//! The class of the `UX:Icon` Twig component (`<twig:ux:icon name="..." />`), which
//! `config/twig_component.php` registers. ux-twig-component mounts it and
//! reads its one property, `name`; the rendering is
//! `UXIconRuntime::render()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/Twig/UXIconComponent.php

use php_value::reflection::{ClassInfo, PropertyInfo};

/// `UXIconComponent::class`.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Twig\\UXIconComponent";

/// `final class UXIconComponent { public string $name; }`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UXIconComponent {
    /// `$name`: the icon's name.
    pub name: String,
}

/// The class as reflection reads it: its one public property, `name`.
#[must_use]
pub fn class_info() -> ClassInfo {
    let mut info = ClassInfo::new(CLASS);
    let mut name = PropertyInfo::new("name");
    CLASS.clone_into(&mut name.class);
    info.properties.push(name);
    info
}
