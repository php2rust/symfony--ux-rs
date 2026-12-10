//! The `Symfony\UX\LiveComponent\Attribute` namespace: PHP attributes as
//! data.
//!
//! [`LiveComponentClass`] is a class with the attributes of its
//! methods and the `#[LiveProp]`s of the properties it declares, which is
//! what upstream reads with reflection.
//!
//! Upstream: none

pub mod as_live_component;
pub mod live_action;
pub mod live_arg;
pub mod live_listener;
pub mod live_prop;
pub mod post_hydrate;
pub mod pre_dehydrate;
pub mod pre_re_render;

use php_value::PhpArray;
use php_value::reflection::{ClassInfo, MethodInfo, Visibility};

use crate::attribute::live_arg::LiveArg;
use crate::attribute::live_listener::LiveListener;
use crate::attribute::live_prop::LiveProp;
use crate::attribute::post_hydrate::PostHydrate;
use crate::attribute::pre_dehydrate::PreDehydrate;
use crate::attribute::pre_re_render::PreReRender;

/// An attribute on a method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MethodAttribute {
    /// `#[LiveAction]`.
    LiveAction,
    /// `#[LiveListener(...)]` (a `LiveAction` too).
    LiveListener(LiveListener),
    /// `#[PostHydrate(...)]`.
    PostHydrate(PostHydrate),
    /// `#[PreDehydrate(...)]`.
    PreDehydrate(PreDehydrate),
    /// `#[PreReRender(...)]`.
    PreReRender(PreReRender),
}

/// A class, the attributes of its methods (inherited ones included) and
/// the `#[LiveProp]` of each property it declares.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveComponentClass {
    /// What `ReflectionClass` sees.
    pub info: ClassInfo,
    /// Each method's attributes, in declaration order.
    pub method_attributes: Vec<(String, MethodAttribute)>,
    /// `#[LiveProp]` of the properties the class declares, in declaration
    /// order (a parent's are its own class's).
    pub live_props: Vec<(String, LiveProp)>,
    /// `#[LiveArg]` on a method's parameter: method, parameter, attribute.
    pub live_args: Vec<(String, String, LiveArg)>,
    /// Whether the class itself carries `#[AsLiveComponent]` (a class
    /// attribute is not inherited).
    pub as_live_component: bool,
    /// The arguments of each property's `#[LiveProp]` as written
    /// (`ReflectionAttribute::getArguments()`: by name or position), the
    /// parents' included.
    pub live_prop_arguments: Vec<(String, PhpArray)>,
}

impl LiveComponentClass {
    /// A class with no method attribute.
    #[must_use]
    pub const fn new(info: ClassInfo) -> Self {
        Self {
            info,
            method_attributes: Vec::new(),
            live_props: Vec::new(),
            live_args: Vec::new(),
            as_live_component: false,
            live_prop_arguments: Vec::new(),
        }
    }

    /// The class with `#[AsLiveComponent]`.
    #[must_use]
    pub const fn with_as_live_component(mut self) -> Self {
        self.as_live_component = true;
        self
    }

    /// The class as a child of `parent`: its methods and their attributes
    /// are inherited, unless the class declares the method again.
    #[must_use]
    pub fn extends(mut self, parent: &Self) -> Self {
        let declared: Vec<String> = self.info.methods.iter().map(|m| m.name.clone()).collect();
        self.info = self.info.extends(&parent.info);
        for (method, attribute) in &parent.method_attributes {
            if !declared.iter().any(|d| d.eq_ignore_ascii_case(method)) {
                self.method_attributes
                    .push((method.clone(), attribute.clone()));
            }
        }
        for (method, parameter, live_arg) in &parent.live_args {
            if !declared.iter().any(|d| d.eq_ignore_ascii_case(method)) {
                self.live_args
                    .push((method.clone(), parameter.clone(), live_arg.clone()));
            }
        }
        for (property, arguments) in &parent.live_prop_arguments {
            if !self.live_prop_arguments.iter().any(|(p, _)| p == property) {
                self.live_prop_arguments
                    .push((property.clone(), arguments.clone()));
            }
        }
        self
    }

    /// The arguments of the `#[LiveProp]` on the property `name`, as
    /// written.
    #[must_use]
    pub fn live_prop_arguments(mut self, name: &str, arguments: PhpArray) -> Self {
        self.live_prop_arguments.push((name.to_owned(), arguments));
        self
    }

    /// `$reflection->getAttributes(LiveProp::class)[0]->getArguments()` of
    /// the property `name`.
    #[must_use]
    pub fn live_prop_arguments_of(&self, name: &str) -> Option<&PhpArray> {
        self.live_prop_arguments
            .iter()
            .find(|(property, _)| property == name)
            .map(|(_, arguments)| arguments)
    }

    /// `#[LiveArg(...)]` on the parameter `parameter` of `method`.
    #[must_use]
    pub fn live_arg(mut self, method: &str, parameter: &str, live_arg: LiveArg) -> Self {
        self.live_args
            .push((method.to_owned(), parameter.to_owned(), live_arg));
        self
    }

    /// The `#[LiveArg]`s of a method's parameter.
    pub fn live_args_of<'a>(
        &'a self,
        method: &'a str,
        parameter: &'a str,
    ) -> impl Iterator<Item = &'a LiveArg> {
        self.live_args
            .iter()
            .filter(move |(m, p, _)| m.eq_ignore_ascii_case(method) && p == parameter)
            .map(|(_, _, live_arg)| live_arg)
    }

    /// `#[LiveProp(...)]` on the property `name`.
    #[must_use]
    pub fn live_prop(mut self, name: &str, live_prop: LiveProp) -> Self {
        self.live_props.push((name.to_owned(), live_prop));
        self
    }

    /// With `attribute` on `method`.
    #[must_use]
    pub fn with(mut self, method: &str, attribute: MethodAttribute) -> Self {
        self.method_attributes.push((method.to_owned(), attribute));
        self
    }

    /// `$method->getAttributes()`: the attributes of a method.
    pub fn attributes_of<'a>(
        &'a self,
        method: &'a str,
    ) -> impl Iterator<Item = &'a MethodAttribute> {
        self.method_attributes
            .iter()
            .filter(move |(m, _)| m.eq_ignore_ascii_case(method))
            .map(|(_, attribute)| attribute)
    }

    /// `AsTwigComponent::attributeMethodsFor($attribute, $component)`:
    /// the public methods with an attribute that `matches`
    /// (`\ReflectionAttribute::IS_INSTANCEOF`).
    pub fn attribute_methods_for(
        &self,
        matches: impl Fn(&MethodAttribute) -> bool,
    ) -> Vec<&MethodInfo> {
        self.info
            .methods
            .iter()
            .filter(|method| method.visibility == Visibility::Public)
            .filter(|method| self.attributes_of(&method.name).any(&matches))
            .collect()
    }

    /// `AsTwigComponent::attributeMethodsByPriorityFor($component,
    /// $attributeClass)`: sorted by the first attribute's priority with
    /// `usort()` (stable, ascending), then reversed.
    pub fn attribute_methods_by_priority_for(
        &self,
        priority: impl Fn(&MethodAttribute) -> Option<i64>,
    ) -> Vec<&MethodInfo> {
        let priority_of = |method: &MethodInfo| {
            self.attributes_of(&method.name)
                .find_map(&priority)
                .unwrap_or_default()
        };
        let mut methods = self.attribute_methods_for(|a| priority(a).is_some());
        methods.sort_by_key(|method| priority_of(method));
        methods.reverse();
        methods
    }
}
