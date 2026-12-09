//! The `Symfony\UX\TwigComponent\Attribute` namespace: PHP attributes.
//!
//! php-value's class model has no attributes, so a component's
//! attributes are given as data: [`ComponentClass`] holds the class's
//! reflection model with its `#[AsTwigComponent]`, and the members it
//! marks with `#[ExposeInTemplate]`, `#[PreMount]` and `#[PostMount]`.
//!
//! Upstream: none

pub mod as_twig_component;
pub mod expose_in_template;
pub mod from_method;
pub mod post_mount;
pub mod pre_mount;

use php_value::reflection::ClassInfo;

use self::as_twig_component::AsTwigComponent;
use self::expose_in_template::ExposeInTemplate;
use self::post_mount::PostMount;
use self::pre_mount::PreMount;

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
    /// `#[AsTwigComponent]` on the class.
    pub as_twig_component: Option<AsTwigComponent>,
    /// The public methods with `#[PreMount]`, in declaration order.
    pub pre_mounts: Vec<(String, PreMount)>,
    /// The public methods with `#[PostMount]`, in declaration order.
    pub post_mounts: Vec<(String, PostMount)>,
}

impl ComponentClass {
    /// A class with no exposed members.
    #[must_use]
    pub const fn new(info: ClassInfo) -> Self {
        Self {
            info,
            exposed_properties: Vec::new(),
            exposed_methods: Vec::new(),
            as_twig_component: None,
            pre_mounts: Vec::new(),
            post_mounts: Vec::new(),
        }
    }

    /// `#[AsTwigComponent(...)]` on the class.
    #[must_use]
    pub fn with_as_twig_component(mut self, attribute: AsTwigComponent) -> Self {
        self.as_twig_component = Some(attribute);
        self
    }

    /// `#[PreMount(...)]` on the method `name`.
    #[must_use]
    pub fn pre_mount(mut self, name: &str, attribute: PreMount) -> Self {
        self.pre_mounts.push((name.to_owned(), attribute));
        self
    }

    /// `#[PostMount(...)]` on the method `name`.
    #[must_use]
    pub fn post_mount(mut self, name: &str, attribute: PostMount) -> Self {
        self.post_mounts.push((name.to_owned(), attribute));
        self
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
