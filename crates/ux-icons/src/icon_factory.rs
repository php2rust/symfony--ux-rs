//! Port of `Symfony\UX\Icons\IconFactory`: icons read from SVG files or
//! built from an SVG body, sanitized against script injection.
//!
//! Upstream: symfony/ux-icons src/IconFactory.php

use std::path::Path;

use php_dom::NodeType;
use php_dom::modern::{XmlDocument, XmlOptions};
use php_pcre::Pcre;
use php_value::{PhpArray, Value};
use symfony_finder::fs;

use crate::exception::Error;
use crate::icon::Icon;

/// `IconFactory::SVG_NAMESPACE`.
pub const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Lower-cased local names of the elements of SVG that icons can need. Any
/// other element is removed: `<script>` or `<foreignObject>`, start tags
/// after which browsers parse HTML instead of SVG, like `<p>` or `<font>`,
/// and elements that could become HTML elements, like `<frame>` or
/// `<noscript>` when a live component is re-rendered.
const ALLOWED_ELEMENTS: [&str; 61] = [
    "a",
    "animate",
    "animatemotion",
    "animatetransform",
    "circle",
    "clippath",
    "defs",
    "desc",
    "ellipse",
    "feblend",
    "fecolormatrix",
    "fecomponenttransfer",
    "fecomposite",
    "feconvolvematrix",
    "fediffuselighting",
    "fedisplacementmap",
    "fedistantlight",
    "fedropshadow",
    "feflood",
    "fefunca",
    "fefuncb",
    "fefuncg",
    "fefuncr",
    "fegaussianblur",
    "feimage",
    "femerge",
    "femergenode",
    "femorphology",
    "feoffset",
    "fepointlight",
    "fespecularlighting",
    "fespotlight",
    "fetile",
    "feturbulence",
    "filter",
    "g",
    "image",
    "line",
    "lineargradient",
    "marker",
    "mask",
    "metadata",
    "mpath",
    "path",
    "pattern",
    "polygon",
    "polyline",
    "radialgradient",
    "rect",
    "set",
    "stop",
    "style",
    "svg",
    "switch",
    "symbol",
    "text",
    "textpath",
    "title",
    "tspan",
    "use",
    "view",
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
        let svg = fs::read(filename.as_os_str().as_encoded_bytes())
            .ok()
            .filter(|bytes| !bytes.is_empty())
            .ok_or_else(|| {
                Error::Runtime(format!("The icon file \"{shown}\" could not be read."))
            })?;
        let mut document = Self::parse(
            &svg,
            format!("The icon file \"{shown}\" does not contain a valid SVG."),
        )?;
        if let Some(element) = document.document_element() {
            Self::replace_entity_references(&mut document, element);
        }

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
        // Some libxml versions stop parsing at a NUL byte after the root element. A body could
        // close the wrapping <svg> before the NUL byte, and the rest would not be sanitized.
        if body.contains('\0') {
            return Err(Error::Runtime(MESSAGE.to_owned()));
        }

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
        let is_style = lower_local_name(document, element) == "style";
        for &child in document.children(element) {
            match document.node_type(child) {
                NodeType::Element => children.push(child),
                // The tree is parsed as XML but serialized as HTML, which has no CDATA sections
                // and processing instructions, and browsers end a comment at "<!-->" or "<!--->",
                // so what follows it would be live markup. The CSS of a <style> element is kept,
                // which the "</style>" check below covers.
                NodeType::ProcessingInstruction | NodeType::Comment => raw_nodes.push(child),
                NodeType::CData if !is_style => raw_nodes.push(child),
                // Written out again as escaped text, as save_html() writes any CDATA section:
                // the raw one could end a <noscript> around the icon
                NodeType::CData if document.data(child).is_some_and(|css| css.contains('<')) => {
                    modified = true;
                }
                _ => {}
            }
        }
        for child in raw_nodes {
            if document.remove_child(element, child).is_ok() {
                modified = true;
            }
        }
        for child in children {
            let name = lower_local_name(document, child);
            // An XHTML <style>, <xmp>, <noembed>... is serialized as raw text, turning
            // "&lt;img onerror=...&gt;" into live markup, while the browser parses it as SVG.
            if !matches!(document.namespace_uri(child), None | Some(SVG_NAMESPACE))
                || !ALLOWED_ELEMENTS.contains(&name.as_str())
                || (ANIMATION_ELEMENTS.contains(&name.as_str())
                    && Self::animates_dangerous_attribute(document, child))
            {
                if document.remove_child(element, child).is_ok() {
                    modified = true;
                }
                continue;
            }
            // <style> is kept (themes rely on it, e.g. prefers-color-scheme). Unlike in HTML, an
            // SVG <style> can have child elements, so it is sanitized like any other element, and
            // dropped on a "</style>" breakout attempt.
            if name == "style"
                && preg_match(b"#</\\s*style#i", document.text_content(child).as_bytes())
            {
                if document.remove_child(element, child).is_ok() {
                    modified = true;
                }
                continue;
            }
            // Browsers parse the content of <title> and <desc> as HTML, so only their text is kept
            if matches!(name.as_str(), "title" | "desc")
                && Self::remove_child_elements(document, child)
            {
                modified = true;
            }
            if Self::sanitize_element(document, child) {
                modified = true;
            }
        }
        modified
    }

    /// `removeChildElements()`: whether an element was removed.
    fn remove_child_elements(document: &mut XmlDocument, element: NodeId) -> bool {
        let children: Vec<NodeId> = document
            .children(element)
            .iter()
            .copied()
            .filter(|&child| document.node_type(child) == NodeType::Element)
            .collect();
        for &child in &children {
            let _ = document.remove_child(element, child);
        }
        !children.is_empty()
    }

    /// `replaceEntityReferences()`: entities declared in the DTD of a file
    /// are not replaced while parsing, and their references would be
    /// written out as `&name;`, which browsers read as HTML character
    /// references instead. The attributes have them replaced already.
    fn replace_entity_references(document: &mut XmlDocument, element: NodeId) {
        for child in document.children(element).to_vec() {
            match document.node_type(child) {
                NodeType::EntityReference => {
                    let _ = document.remove_child(element, child);
                }
                NodeType::Element => Self::replace_entity_references(document, child),
                _ => {}
            }
        }
    }

    /// `sanitizeAttributes()`: whether an attribute was removed.
    fn sanitize_attributes(document: &mut XmlDocument, element: NodeId) -> bool {
        let dangerous: Vec<usize> = document
            .attributes(element)
            .iter()
            .enumerate()
            // The local name is what matters, since XML parsers resolve prefixes and saveHtml()
            // writes XLink attributes as "xlink:...", so "q:href" or "x:onload" have to be checked
            // too. Other prefixes are written as is, so "data-x:y" is a data-* attribute for
            // browsers.
            .filter(|(_, a)| {
                is_dangerous_attribute(&a.local_name, &a.value)
                    || a.name.to_ascii_lowercase().starts_with("data-")
            })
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
        document
            .attributes(element)
            .iter()
            // HTML parsers read attribute names case-insensitively, so "ATTRIBUTENAME" is
            // "attributeName" there
            .filter(|a| a.local_name.eq_ignore_ascii_case("attributename"))
            .any(|a| {
                // A SMIL animation can install an event handler (on*) or a script-capable URL
                // (href, whatever its prefix, -> "javascript:...") onto its target element.
                let name = a
                    .value
                    .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
                    .to_ascii_lowercase();
                let name = name
                    .rsplit_once(':')
                    .map_or(name.as_str(), |(_, name)| name);
                name.starts_with("on") || name == "href"
            })
    }
}

/// `strtolower($element->localName)`.
fn lower_local_name(document: &XmlDocument, element: NodeId) -> String {
    document
        .local_name(element)
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// `isDangerousAttribute()`.
fn is_dangerous_attribute(name: &str, value: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if name.starts_with("on") {
        return true;
    }
    // Stimulus, Turbo and LiveComponent run code from data-* attributes, like data-controller or
    // data-action
    if name.starts_with("data-") {
        return true;
    }
    // saveHtml() writes "<" raw in attribute values, which could end a <noscript> around the icon
    if value.contains('<') {
        return true;
    }
    // saveHtml() writes elements without their prefix, so where icons are parsed as XML, like in the
    // Google Maps bridge of ux-map, they take the default namespace in scope, which must remain SVG
    if name == "xmlns" && value != SVG_NAMESPACE {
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
