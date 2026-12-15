//! The `> [!NOTE]` alerts: `AlertExtension`, the `Alert` node, its
//! parser and its renderer (`@UXToolkit/markdown/alert.html.twig`).
//!
//! Upstream: symfony/ux-toolkit src/Markdown/Extension/Alert/AlertExtension.php src/Markdown/Extension/Alert/Node/Alert.php src/Markdown/Extension/Alert/Parser/AlertParser.php src/Markdown/Extension/Alert/Renderer/AlertRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark shares parsers, renderers and the Twig environment (Rc) like PHP objects"
)]

use std::rc::Rc;

use league_commonmark::environment::{Aware, Environment, ExtensionInterface};
use league_commonmark::exception::Result;
use league_commonmark::node::{ABSTRACT_BLOCK, Node, NodeValue};
use league_commonmark::parser::block::{
    BlockContinue, BlockContinueParserInterface, BlockStart, BlockStartParserInterface,
    SharedBlockContinueParser, shared,
};
use league_commonmark::parser::{Cursor, MarkdownParserState};
use league_commonmark::renderer::{ChildNodeRendererInterface, NodeRendererInterface};
use league_commonmark::util::html_element::Html;
use php_value::{PhpArray, Value};

use super::super::twig::{SharedTwig, render, unexpected_node};
use crate::regex;

/// `Alert::class`.
pub const ALERT: &str = "Symfony\\UX\\Toolkit\\Markdown\\Extension\\Alert\\Node\\Alert";

/// `final class AlertExtension implements ExtensionInterface`.
#[derive(Debug)]
pub struct AlertExtension {
    twig: SharedTwig,
}

impl AlertExtension {
    /// `new AlertExtension($twig)`.
    pub const fn new(twig: Rc<twig::Environment>) -> Self {
        // Assert::commonMarkAvailable(): league/commonmark is linked in.
        Self {
            twig: SharedTwig(twig),
        }
    }
}

impl ExtensionInterface for AlertExtension {
    fn register(&self, environment: &Environment) -> Result<()> {
        environment
            .add_block_start_parser(Rc::new(AlertStartParser), 100)?
            .add_renderer(
                ALERT,
                Rc::new(AlertRenderer {
                    twig: self.twig.clone(),
                }),
                0,
            )?;
        Ok(())
    }
}

/// `final class Alert extends AbstractBlock`.
#[derive(Debug, Clone)]
pub struct Alert {
    r#type: String,
}

impl Alert {
    /// `new Alert($type)` as a node.
    pub fn node(r#type: &str) -> Node {
        Node::new(Self {
            r#type: r#type.to_owned(),
        })
    }

    /// `getType()`.
    pub fn get_type(&self) -> &str {
        &self.r#type
    }
}

impl NodeValue for Alert {
    fn class_chain(&self) -> &'static [&'static str] {
        &[ALERT, ABSTRACT_BLOCK]
    }

    fn properties(&self) -> Vec<(&'static str, Value)> {
        vec![("type", Value::from(self.r#type.as_str()))]
    }
}

/// `final class AlertParser extends AbstractBlockContinueParser`.
#[derive(Debug)]
pub struct AlertParser {
    block: Node,
}

impl AlertParser {
    /// `new AlertParser($type)`.
    pub fn new(r#type: &str) -> Self {
        Self {
            block: Alert::node(r#type),
        }
    }
}

impl BlockContinueParserInterface for AlertParser {
    fn get_block(&self) -> Node {
        self.block.clone()
    }

    fn is_container(&self) -> bool {
        true
    }

    fn can_contain(&self, _child_block: &Node) -> bool {
        true
    }

    fn try_continue(
        &mut self,
        cursor: &mut Cursor,
        _active_block_parser: &SharedBlockContinueParser,
    ) -> Result<Option<BlockContinue>> {
        if cursor.is_blank() {
            return Ok(BlockContinue::none());
        }

        cursor.advance_to_next_non_space_or_tab();
        if cursor.get_current_character() != Some(">") {
            return Ok(BlockContinue::none());
        }

        cursor.advance();
        if cursor.get_current_character() == Some(" ") {
            cursor.advance();
        }

        Ok(Some(BlockContinue::at(cursor)))
    }
}

/// `AlertParser::createBlockStartParser()`: the anonymous
/// `BlockStartParserInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AlertStartParser;

impl Aware for AlertStartParser {}

impl BlockStartParserInterface for AlertStartParser {
    fn try_start(
        &self,
        cursor: &mut Cursor,
        _parser_state: &MarkdownParserState,
    ) -> Result<Option<BlockStart>> {
        if cursor.is_indented() {
            return Ok(BlockStart::none());
        }

        let Some(matched) =
            cursor.match_regex(r"/^>\s*\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*$/i")?
        else {
            return Ok(BlockStart::none());
        };

        let captures = regex::first(r"/\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]/i", &matched);
        let r#type = captures.map_or_else(String::new, |c| c.get(1).to_ascii_lowercase());

        Ok(Some(
            BlockStart::of(vec![shared(AlertParser::new(&r#type))]).at(cursor),
        ))
    }
}

/// `final class AlertRenderer implements NodeRendererInterface`.
#[derive(Debug)]
pub struct AlertRenderer {
    twig: SharedTwig,
}

impl AlertRenderer {
    /// `new AlertRenderer($twig)`.
    pub const fn new(twig: Rc<twig::Environment>) -> Self {
        Self {
            twig: SharedTwig(twig),
        }
    }
}

impl Aware for AlertRenderer {}

impl NodeRendererInterface for AlertRenderer {
    fn render(
        &self,
        node: &Node,
        child_renderer: &dyn ChildNodeRendererInterface,
    ) -> Result<Option<Html>> {
        let Some(variant) = node
            .downcast::<Alert>()
            .map(|alert| alert.get_type().to_owned())
        else {
            return Err(unexpected_node(ALERT, node));
        };

        let mut context = PhpArray::new();
        context.insert("variant", Value::from(variant));
        context.insert(
            "content",
            Value::from(child_renderer.render_nodes(&node.children())?),
        );

        Ok(Some(Html::Text(render(
            &self.twig,
            "@UXToolkit/markdown/alert.html.twig",
            context,
        )?)))
    }
}
