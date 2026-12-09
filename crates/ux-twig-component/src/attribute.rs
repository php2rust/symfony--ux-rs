//! The `Symfony\UX\TwigComponent\Attribute` namespace: PHP attributes.
//!
//! php-value's class model has no attributes, so a component's
//! attributes are given as data: [`ComponentClass`] lists the members a
//! class marks with `#[ExposeInTemplate]`, with the class's
//! reflection model.
//!
//! Upstream: none

pub mod expose_in_template;

use php_value::reflection::ClassInfo;

use self::expose_in_template::ExposeInTemplate;

/// A component class: its reflection model and its `#[ExposeInTemplate]`
/// members.
///
/// The members are in declaration order: properties of the class first,
/// then those of its parents, as `ReflectionClass` lists them.
#[derive(Debug, Clone)]
pub struct ComponentClass {
    /// What `ReflectionClass` sees.
    pub info: ClassInfo,
    /// The properties with `#[ExposeInTemplate]`.
    pub exposed_properties: Vec<(String, ExposeInTemplate)>,
    /// The public methods with `#[ExposeInTemplate]`.
    pub exposed_methods: Vec<(String, ExposeInTemplate)>,
}

impl ComponentClass {
    /// A class with no exposed members.
    #[must_use]
    pub const fn new(info: ClassInfo) -> Self {
        Self {
            info,
            exposed_properties: Vec::new(),
            exposed_methods: Vec::new(),
        }
    }

    /// `#[ExposeInTemplate(...)]` on the property `name`.
    #[must_use]
    pub fn expose_property(mut self, name: &str, attribute: ExposeInTemplate) -> Self {
        self.exposed_properties.push((name.to_owned(), attribute));
        self
    }

    /// `#[ExposeInTemplate(...)]` on the method `name`.
    #[must_use]
    pub fn expose_method(mut self, name: &str, attribute: ExposeInTemplate) -> Self {
        self.exposed_methods.push((name.to_owned(), attribute));
        self
    }
}
