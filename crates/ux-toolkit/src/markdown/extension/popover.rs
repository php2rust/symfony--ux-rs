//! The `(?)[description]` popovers: `PopoverExtension`, the `Popover`
//! node, its inline parser and its renderer
//! (`@UXToolkit/markdown/popover.html.twig`).
//!
//! Upstream: symfony/ux-toolkit src/Markdown/Extension/Popover/PopoverExtension.php src/Markdown/Extension/Popover/Node/Popover.php src/Markdown/Extension/Popover/Parser/PopoverParser.php src/Markdown/Extension/Popover/Renderer/PopoverRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark shares parsers, renderers and the Twig environment (Rc) like PHP objects"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use league_commonmark::converter::CommonMarkConverter;
use league_commonmark::environment::{Aware, Environment, ExtensionInterface};
use league_commonmark::exception::Result;
use league_commonmark::node::{ABSTRACT_INLINE, Node, NodeValue};
use league_commonmark::parser::InlineParserContext;
use league_commonmark::parser::inline::{InlineParserInterface, InlineParserMatch};
use league_commonmark::renderer::{ChildNodeRendererInterface, NodeRendererInterface};
use league_commonmark::util::html_element::Html;
use php_value::{PhpArray, Value};

use super::super::twig::{SharedTwig, render, unexpected_node};
use crate::regex;

/// `Popover::class`.
pub const POPOVER: &str = "Symfony\\UX\\Toolkit\\Markdown\\Extension\\Popover\\Node\\Popover";

/// `final class PopoverExtension implements ExtensionInterface`.
#[derive(Debug)]
pub struct PopoverExtension {
    twig: SharedTwig,
}

impl PopoverExtension {
    /// `new PopoverExtension($twig)`.
    pub const fn new(twig: Rc<::twig::Environment>) -> Self {
        // Assert::commonMarkAvailable(): league/commonmark is linked in.
        Self {
            twig: SharedTwig(twig),
        }
    }
}

impl ExtensionInterface for PopoverExtension {
    fn register(&self, environment: &Environment) -> Result<()> {
        environment
            .add_inline_parser(Rc::new(PopoverParser), 0)?
            .add_renderer(
                POPOVER,
                Rc::new(PopoverRenderer {
                    twig: self.twig.clone(),
                    counter: Cell::new(0),
                    description_converter: RefCell::new(None),
                }),
                0,
            )?;
        Ok(())
    }
}

/// `final class Popover extends AbstractInline`.
#[derive(Debug, Clone)]
pub struct Popover {
    description: String,
}

impl Popover {
    /// `new Popover($description)` as a node.
    pub fn node(description: &str) -> Node {
        Node::new(Self {
            description: description.to_owned(),
        })
    }

    /// `getDescription()`.
    pub fn get_description(&self) -> &str {
        &self.description
    }
}

impl NodeValue for Popover {
    fn class_chain(&self) -> &'static [&'static str] {
        &[POPOVER, ABSTRACT_INLINE]
    }

    fn properties(&self) -> Vec<(&'static str, Value)> {
        vec![("description", Value::from(self.description.as_str()))]
    }
}

/// `final class PopoverParser implements InlineParserInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct PopoverParser;

impl Aware for PopoverParser {}

impl InlineParserInterface for PopoverParser {
    fn get_match_definition(&self) -> InlineParserMatch {
        InlineParserMatch::string("(?)")
    }

    fn parse(&self, inline_context: &mut InlineParserContext) -> Result<bool> {
        let full_match_length = inline_context.get_full_match_length();
        let cursor = inline_context.get_cursor();
        let state = cursor.save_state();

        // The cursor is positioned at the start of "(?)"; consume it.
        cursor.advance_by(full_match_length, false);

        // A "[description]" must immediately follow, otherwise this is not our token.
        let Some(matched) = cursor.match_regex(r"/^\[(.+)\]/")? else {
            cursor.restore_state(state);
            return Ok(false);
        };

        // Strip the surrounding brackets (both are single-byte ASCII).
        let description = php_trim(matched.get(1..matched.len() - 1).unwrap_or(""));
        if description.is_empty() {
            cursor.restore_state(state);
            return Ok(false);
        }

        inline_context
            .get_container()
            .append_child(&Popover::node(description))?;

        Ok(true)
    }
}

/// `trim($string)`: PHP's default characters.
fn php_trim(string: &str) -> &str {
    string.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// `final class PopoverRenderer implements NodeRendererInterface`.
#[derive(Debug)]
pub struct PopoverRenderer {
    twig: SharedTwig,
    counter: Cell<i64>,
    description_converter: RefCell<Option<CommonMarkConverter>>,
}

impl PopoverRenderer {
    /// `new PopoverRenderer($twig)`.
    pub const fn new(twig: Rc<::twig::Environment>) -> Self {
        Self {
            twig: SharedTwig(twig),
            counter: Cell::new(0),
            description_converter: RefCell::new(None),
        }
    }

    /// `renderDescription($markdown)`: the prop description (Markdown) as
    /// inline HTML, raw HTML escaped, the enclosing paragraph unwrapped.
    fn render_description(&self, markdown: &str) -> Result<String> {
        let mut converter = self.description_converter.borrow_mut();
        if converter.is_none() {
            let mut config = PhpArray::new();
            config.insert("html_input", Value::from("escape"));
            *converter = Some(CommonMarkConverter::new(&config)?);
        }
        let Some(converter) = converter.as_ref() else {
            return Ok(String::new());
        };
        let html = php_trim(converter.convert(markdown)?.get_content()).to_owned();

        // Descriptions are single-line: unwrap the enclosing paragraph so the popover
        // renders inline content without the paragraph's default block margins.
        Ok(regex::replace(r"/^<p>(.*)<\/p>$/s", "$1", &html))
    }
}

impl Aware for PopoverRenderer {}

impl NodeRendererInterface for PopoverRenderer {
    fn render(
        &self,
        node: &Node,
        _child_renderer: &dyn ChildNodeRendererInterface,
    ) -> Result<Option<Html>> {
        let Some(description) = node
            .downcast::<Popover>()
            .map(|popover| popover.description.clone())
        else {
            return Err(unexpected_node(POPOVER, node));
        };

        self.counter.set(self.counter.get() + 1);
        let mut context = PhpArray::new();
        context.insert(
            "id",
            Value::from(format!("prop-description-{}", self.counter.get())),
        );
        context.insert(
            "description",
            Value::from(self.render_description(&description)?),
        );

        // Popover is inline: trim the template's trailing newline so it does not leak whitespace into the paragraph.
        let html = render(&self.twig, "@UXToolkit/markdown/popover.html.twig", context)?;
        Ok(Some(Html::Text(php_trim(&html).to_owned())))
    }
}
