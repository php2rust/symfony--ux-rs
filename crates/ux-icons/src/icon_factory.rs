//! Port of `Symfony\UX\Icons\IconFactory`: icons read from SVG files or
//! built from an SVG body, sanitized against script injection.
//!
//! Upstream: symfony/ux-icons src/IconFactory.php

use std::fs;
use std::path::Path;

use php_dom::NodeType;
use php_dom::modern::{XmlDocument, XmlOptions};
use php_pcre::Pcre;
use php_value::{PhpArray, Value};

use crate::exception::Error;
use crate::icon::Icon;

/// `IconFactory::SVG_NAMESPACE`.
pub const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Lower-cased local names of the elements that are always dropped.
const FORBIDDEN_ELEMENTS: [&str; 6] = [
    "script",
    "foreignobject",
    "iframe",
    "object",
    "embed",
    "handler",
];

/// Lower-cased local names of the SMIL animation elements.
const ANIMATION_ELEMENTS: [&str; 4] = ["animate", "set", "animatetransform", "animatemotion"];

type NodeId = php_dom::NodeId;

/// `IconFactory` (final, stateless).
#[derive(Debug, Clone, Default)]
pub struct IconFactory;

impl IconFactory {
    /// `new IconFactory()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `fromFile($filename)`: the icon of an SVG file, its `<svg>` element's
    /// attributes (namespace declarations included) and its sanitized
    /// children serialized as HTML5.
    ///
    /// # Errors
    ///
    /// `\RuntimeException` when the file cannot be read or is empty, is not
    /// valid SVG, has no or more than one `<svg>`, or has an empty `<svg>`.
    #[expect(
        clippy::wrong_self_convention,
        clippy::unused_self,
        reason = "PHP's instance method `fromFile()`: services receive an IconFactory and call it"
    )]
    pub fn from_file(&self, filename: &Path) -> Result<Icon, Error> {
        let shown = filename.display();
        let svg = fs::read(filename)
            .ok()
            .filter(|bytes| !bytes.is_empty())
            .ok_or_else(|| {
                Error::Runtime(format!("The icon file \"{shown}\" could not be read."))
            })?;
        let mut document = Self::parse(
            &svg,
            format!("The icon file \"{shown}\" does not contain a valid SVG."),
        )?;
        let svg_element = Self::single_svg_element(&document, &shown.to_string())?;
        Self::sanitize_element(&mut document, svg_element);
        let inner_svg = Self::inner_svg(&document, svg_element);
        if inner_svg.is_empty() {
            return Err(Error::Runtime(format!(
                "The icon file \"{shown}\" contains an empty SVG."
            )));
        }
        let mut attributes = PhpArray::new();
        for a in document.attributes(svg_element) {
            attributes.insert(a.name.as_str(), Value::from(a.value.as_str()));
        }
        Ok(Icon::new(inner_svg, attributes))
    }

    /// `fromBody($body, $attributes)`: the icon of an SVG body (the
    /// content of an `<svg>` element). A body that needs no sanitizing is
    /// kept as given, byte for byte.
    ///
    /// # Errors
    ///
    /// `\RuntimeException` when the body is not valid SVG.
    #[expect(
        clippy::wrong_self_convention,
        clippy::unused_self,
        reason = "PHP's instance method `fromBody()`: services receive an IconFactory and call it"
    )]
    pub fn from_body(&self, body: &str, attributes: PhpArray) -> Result<Icon, Error> {
        const MESSAGE: &str = "The icon body is not valid SVG.";
        let wrapped = format!(
            "<svg xmlns=\"{SVG_NAMESPACE}\" xmlns:xlink=\"http://www.w3.org/1999/xlink\">{body}</svg>"
        );
        let mut document = Self::parse(wrapped.as_bytes(), MESSAGE.to_owned())?;
        let svg_element = document
            .document_element()
            .ok_or_else(|| Error::Runtime(MESSAGE.to_owned()))?;
        if !Self::sanitize_element(&mut document, svg_element) {
            return Ok(Icon::new(body, attributes));
        }
        Ok(Icon::new(
            Self::inner_svg(&document, svg_element),
            attributes,
        ))
    }

    /// `parse()`: `LIBXML_NONET | LIBXML_NOERROR | LIBXML_NOBLANKS`.
    fn parse(svg: &[u8], error_message: String) -> Result<XmlDocument, Error> {
        XmlDocument::create_from_string(svg, XmlOptions { no_blanks: true })
            .map_err(|_| Error::Runtime(error_message))
    }

    /// `sanitizeElement()`: whether anything was removed.
    fn sanitize_element(document: &mut XmlDocument, element: NodeId) -> bool {
        let mut modified = Self::sanitize_attributes(document, element);
        let mut children = Vec::new();
        let mut raw_nodes = Vec::new();
        for &child in document.children(element) {
            match document.node_type(child) {
                NodeType::Element => children.push(child),
                NodeType::CData | NodeType::ProcessingInstruction => raw_nodes.push(child),
                _ => {}
            }
        }
        for child in raw_nodes {
            if document.remove_child(element, child).is_ok() {
                modified = true;
            }
        }
        for child in children {
            let name = document
                .local_name(child)
                .unwrap_or_default()
                .to_ascii_lowercase();
            if FORBIDDEN_ELEMENTS.contains(&name.as_str())
                || (ANIMATION_ELEMENTS.contains(&name.as_str())
                    && Self::animates_dangerous_attribute(document, child))
            {
                if document.remove_child(element, child).is_ok() {
                    modified = true;
                }
                continue;
            }
            if name == "style" {
                if Self::sanitize_attributes(document, child) {
                    modified = true;
                }
                if preg_match(b"#</\\s*style#i", document.text_content(child).as_bytes())
                    && document.remove_child(element, child).is_ok()
                {
                    modified = true;
                }
                continue;
            }
            if Self::sanitize_element(document, child) {
                modified = true;
            }
        }
        modified
    }

    /// `sanitizeAttributes()`: whether an attribute was removed.
    fn sanitize_attributes(document: &mut XmlDocument, element: NodeId) -> bool {
        let dangerous: Vec<usize> = document
            .attributes(element)
            .iter()
            .enumerate()
            .filter(|(_, a)| is_dangerous_attribute(&a.name, &a.value))
            .map(|(i, _)| i)
            .collect();
        for &index in dangerous.iter().rev() {
            document.remove_attribute_node(element, index);
        }
        !dangerous.is_empty()
    }

    /// `singleSvgElement()`.
    fn single_svg_element(document: &XmlDocument, filename: &str) -> Result<NodeId, Error> {
        let svg_elements = document.get_elements_by_tag_name(document.root(), "svg");
        match svg_elements.as_slice() {
            [] => Err(Error::Runtime(format!(
                "The icon file \"{filename}\" does not contain a valid SVG."
            ))),
            [one] => Ok(*one),
            _ => Err(Error::Runtime(format!(
                "The icon file \"{filename}\" contains more than one SVG."
            ))),
        }
    }

    /// `innerSvg()`: the children (comments and text left out) serialized
    /// as HTML5.
    fn inner_svg(document: &XmlDocument, svg_element: NodeId) -> String {
        document
            .children(svg_element)
            .iter()
            .filter(|&&node| {
                !matches!(document.node_type(node), NodeType::Comment | NodeType::Text)
            })
            .map(|&node| document.save_html(node))
            .collect()
    }

    /// `animatesDangerousAttribute()`.
    fn animates_dangerous_attribute(document: &XmlDocument, element: NodeId) -> bool {
        let attribute_name = document
            .get_attribute(element, "attributeName")
            .unwrap_or_default()
            .to_ascii_lowercase();
        attribute_name.starts_with("on")
            || attribute_name == "href"
            || attribute_name == "xlink:href"
    }
}

/// `isDangerousAttribute()`.
fn is_dangerous_attribute(name: &str, value: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if name.starts_with("on") {
        return true;
    }
    if name == "href" || name == "xlink:href" {
        let url = preg_replace(br"/[\s\x00-\x1F]+/", value.as_bytes()).to_ascii_lowercase();
        if !preg_match(b"#^[a-z][a-z0-9+.-]*:#", &url) {
            return false;
        }
        if preg_match(b"#^(?:https?|mailto|tel):#", &url) {
            return false;
        }
        return !preg_match(
            b"#^data:image/(?:png|jpe?g|gif|webp|bmp|avif)(?:[;,]|$)#",
            &url,
        );
    }
    false
}

/// `preg_match($pattern, $subject)` as a condition: PHP's `false` (an
/// error) is falsy.
fn preg_match(pattern: &[u8], subject: &[u8]) -> bool {
    Pcre::new(pattern)
        .ok()
        .and_then(|re| re.is_match(subject).ok())
        .unwrap_or(false)
}

/// `preg_replace($pattern, '', $subject) ?? ''`.
fn preg_replace(pattern: &[u8], subject: &[u8]) -> Vec<u8> {
    Pcre::new(pattern)
        .ok()
        .and_then(|re| re.replace(subject, b"").ok())
        .unwrap_or_default()
}
