//! `RenderedImage`: the `<source>` elements and `<img>` attributes of a
//! rendered image.
//!
//! Upstream: symfony/ux-image src/Renderer/RenderedImage.php

/// One `<source>` of a `<picture>`: `array{type: string, srcset: string}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// `$type`.
    pub r#type: String,
    /// `$srcset`.
    pub srcset: String,
}

/// An `<img>` attribute value: a string, or (for `style`) CSS properties
/// to values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValue {
    /// A plain attribute value.
    String(String),
    /// The `style` attribute: CSS properties to values.
    Map(Vec<(String, String)>),
}

/// `final class RenderedImage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedImage {
    /// The `<source>` elements of a `<picture>`.
    pub sources: Vec<Source>,
    /// The `<img>` attributes in order; "style" maps CSS properties to
    /// values.
    pub img_attributes: Vec<(String, AttributeValue)>,
}

impl RenderedImage {
    /// `new`: the constructor.
    pub const fn new(sources: Vec<Source>, img_attributes: Vec<(String, AttributeValue)>) -> Self {
        Self {
            sources,
            img_attributes,
        }
    }

    /// `$imgAttributes[$name]`.
    pub fn attribute(&self, name: &str) -> Option<&AttributeValue> {
        self.img_attributes
            .iter()
            .find(|(attribute, _)| attribute == name)
            .map(|(_, value)| value)
    }

    /// `$imgAttributes[$name]`, a string attribute.
    pub fn attribute_str(&self, name: &str) -> Option<&str> {
        match self.attribute(name)? {
            AttributeValue::String(value) => Some(value),
            AttributeValue::Map(_) => None,
        }
    }

    /// `$imgAttributes['style'][$property]`.
    pub fn style(&self, property: &str) -> Option<&str> {
        match self.attribute("style")? {
            AttributeValue::Map(style) => style
                .iter()
                .find(|(name, _)| name == property)
                .map(|(_, value)| value.as_str()),
            AttributeValue::String(_) => None,
        }
    }
}
