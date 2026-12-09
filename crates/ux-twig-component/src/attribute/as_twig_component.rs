//! Port of `Symfony\UX\TwigComponent\Attribute\AsTwigComponent`: marks
//! a class as a component, with its name, template, whether its public
//! properties are exposed and its attributes variable.
//!
//! Upstream: symfony/ux-twig-component src/Attribute/AsTwigComponent.php

use php_value::{PhpArray, Value};

use crate::attribute::from_method::FromMethod;

/// `string|FromMethod|null $template`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Template {
    /// `null`: the template comes from the name.
    #[default]
    Default,
    /// A template path.
    Path(String),
    /// `new FromMethod(...)`.
    FromMethod(FromMethod),
}

/// `#[AsTwigComponent(...)]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsTwigComponent {
    /// `$name`.
    pub name: Option<String>,
    /// `$template`.
    pub template: Template,
    /// `$exposePublicProps`.
    pub expose_public_props: bool,
    /// `$attributesVar`.
    pub attributes_var: String,
}

impl Default for AsTwigComponent {
    fn default() -> Self {
        Self {
            name: None,
            template: Template::Default,
            expose_public_props: true,
            attributes_var: "attributes".to_owned(),
        }
    }
}

impl AsTwigComponent {
    /// `#[AsTwigComponent('name')]`.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self {
            name: Some(name.to_owned()),
            ..Self::default()
        }
    }

    /// With `template: '...'`.
    #[must_use]
    pub fn template(mut self, template: &str) -> Self {
        self.template = Template::Path(template.to_owned());
        self
    }

    /// With `template: new FromMethod('...')`.
    #[must_use]
    pub fn template_from_method(mut self, method: &str) -> Self {
        self.template = Template::FromMethod(FromMethod::new(method));
        self
    }

    /// With `exposePublicProps: ...`.
    #[must_use]
    pub const fn expose_public_props(mut self, expose: bool) -> Self {
        self.expose_public_props = expose;
        self
    }

    /// With `attributesVar: '...'`.
    #[must_use]
    pub fn attributes_var(mut self, name: &str) -> Self {
        name.clone_into(&mut self.attributes_var);
        self
    }

    /// `serviceConfig()`.
    #[must_use]
    pub fn service_config(&self) -> PhpArray {
        let mut config = PhpArray::new();
        config.insert("key", self.name.as_deref().map_or(Value::Null, Value::from));
        config.insert("expose_public_props", Value::Bool(self.expose_public_props));
        config.insert("attributes_var", Value::from(self.attributes_var.as_str()));

        match &self.template {
            Template::FromMethod(from_method) => {
                config.insert(
                    "template_from_method",
                    Value::from(from_method.method.as_str()),
                );
            }
            Template::Path(template) => config.insert("template", Value::from(template.as_str())),
            Template::Default => config.insert("template", Value::Null),
        }

        config
    }

    /// The `twig.component` tag that `TwigComponentExtension` adds for
    /// the attribute: `array_filter($attribute->serviceConfig())`.
    #[must_use]
    pub fn tag(&self) -> PhpArray {
        let mut tag = PhpArray::new();
        for (key, value) in self.service_config().iter() {
            if value.is_truthy() {
                tag.insert(key.clone(), value.clone());
            }
        }
        tag
    }
}
