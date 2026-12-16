//! The `::: tabs` / `:: tab Title` blocks: `TabsExtension`, the `Tabs`
//! and `Tab` nodes, their parsers and their renderers
//! (`@UXToolkit/markdown/tabs.html.twig`).
//!
//! Upstream: symfony/ux-toolkit src/Markdown/Extension/Tabs/TabsExtension.php src/Markdown/Extension/Tabs/Node/Tab.php src/Markdown/Extension/Tabs/Node/Tabs.php src/Markdown/Extension/Tabs/Parser/TabParser.php src/Markdown/Extension/Tabs/Parser/TabsParser.php src/Markdown/Extension/Tabs/Renderer/TabRenderer.php src/Markdown/Extension/Tabs/Renderer/TabsRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark shares parsers, renderers and the Twig environment (Rc) like PHP objects"
)]

use std::rc::Rc;

use league_commonmark::environment::{Aware, Environment, ExtensionInterface};
use league_commonmark::exception::{Error, Result};
use league_commonmark::node::{ABSTRACT_BLOCK, Node, NodeValue};
use league_commonmark::parser::block::{
    BlockContinue, BlockContinueParserInterface, BlockStart, BlockStartParserInterface,
    SharedBlockContinueParser, shared,
};
use league_commonmark::parser::{Cursor, MarkdownParserState};
use league_commonmark::renderer::{ChildNodeRendererInterface, NodeRendererInterface};
use league_commonmark::util::html_element::Html;
use php_value::{PhpArray, Value};
use twox_hash::XxHash3_64;

use super::super::twig::{SharedTwig, render, unexpected_node};

/// `Tabs::class`.
pub const TABS: &str = "Symfony\\UX\\Toolkit\\Markdown\\Extension\\Tabs\\Node\\Tabs";
/// `Tab::class`.
pub const TAB: &str = "Symfony\\UX\\Toolkit\\Markdown\\Extension\\Tabs\\Node\\Tab";

/// `final class TabsExtension implements ExtensionInterface`.
#[derive(Debug)]
pub struct TabsExtension {
    twig: SharedTwig,
}

impl TabsExtension {
    /// `new TabsExtension($twig)`.
    pub const fn new(twig: Rc<::twig::Environment>) -> Self {
        // Assert::commonMarkAvailable(): league/commonmark is linked in.
        Self {
            twig: SharedTwig(twig),
        }
    }
}

impl ExtensionInterface for TabsExtension {
    fn register(&self, environment: &Environment) -> Result<()> {
        environment
            .add_block_start_parser(Rc::new(TabsStartParser), 100)?
            .add_block_start_parser(Rc::new(TabStartParser), 90)?
            .add_renderer(
                TABS,
                Rc::new(TabsRenderer {
                    twig: self.twig.clone(),
                }),
                0,
            )?
            .add_renderer(TAB, Rc::new(TabRenderer), 0)?;
        Ok(())
    }
}

/// `final class Tabs extends AbstractBlock`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tabs;

impl Tabs {
    /// `new Tabs()` as a node.
    pub fn node() -> Node {
        Node::new(Self)
    }
}

impl NodeValue for Tabs {
    fn class_chain(&self) -> &'static [&'static str] {
        &[TABS, ABSTRACT_BLOCK]
    }
}

/// `final class Tab extends AbstractBlock`.
#[derive(Debug, Clone)]
pub struct Tab {
    title: String,
}

impl Tab {
    /// `new Tab($title)` as a node.
    pub fn node(title: &str) -> Node {
        Node::new(Self {
            title: title.to_owned(),
        })
    }

    /// `getTitle()`.
    pub fn get_title(&self) -> &str {
        &self.title
    }
}

impl NodeValue for Tab {
    fn class_chain(&self) -> &'static [&'static str] {
        &[TAB, ABSTRACT_BLOCK]
    }

    fn properties(&self) -> Vec<(&'static str, Value)> {
        vec![("title", Value::from(self.title.as_str()))]
    }
}

/// `trim($string)`: PHP's default characters.
fn php_trim(string: &str) -> &str {
    string.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// `final class TabParser extends AbstractBlockContinueParser`.
#[derive(Debug)]
pub struct TabParser {
    block: Node,
}

impl TabParser {
    /// `new TabParser($title)`.
    pub fn new(title: &str) -> Self {
        Self {
            block: Tab::node(title),
        }
    }
}

impl BlockContinueParserInterface for TabParser {
    fn get_block(&self) -> Node {
        self.block.clone()
    }

    fn is_container(&self) -> bool {
        true
    }

    fn can_contain(&self, child_block: &Node) -> bool {
        !child_block.is_instance_of(TAB)
    }

    fn try_continue(
        &mut self,
        cursor: &mut Cursor,
        _active_block_parser: &SharedBlockContinueParser,
    ) -> Result<Option<BlockContinue>> {
        if cursor.is_blank() {
            return Ok(Some(BlockContinue::at(cursor)));
        }

        let remaining = cursor.get_remainder();
        if remaining.starts_with(":: tab ") || remaining == ":::" {
            return Ok(BlockContinue::none());
        }

        Ok(Some(BlockContinue::at(cursor)))
    }
}

/// `TabParser::createBlockStartParser()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TabStartParser;

impl Aware for TabStartParser {}

impl BlockStartParserInterface for TabStartParser {
    fn try_start(
        &self,
        cursor: &mut Cursor,
        _parser_state: &MarkdownParserState,
    ) -> Result<Option<BlockStart>> {
        if cursor.is_indented() {
            return Ok(BlockStart::none());
        }

        let Some(start) = cursor.match_regex("/^:: tab .+/")? else {
            return Ok(BlockStart::none());
        };

        // trim(substr($start, 7))
        let title = php_trim(start.get(7..).unwrap_or(""));
        Ok(Some(
            BlockStart::of(vec![shared(TabParser::new(title))]).at(cursor),
        ))
    }
}

/// `final class TabsParser extends AbstractBlockContinueParser`.
#[derive(Debug)]
pub struct TabsParser {
    tabs: Node,
    finished: bool,
}

impl Default for TabsParser {
    fn default() -> Self {
        Self::new()
    }
}

impl TabsParser {
    /// `new TabsParser()`.
    pub fn new() -> Self {
        Self {
            tabs: Tabs::node(),
            finished: false,
        }
    }
}

impl BlockContinueParserInterface for TabsParser {
    fn get_block(&self) -> Node {
        self.tabs.clone()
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
        if self.finished {
            return Ok(BlockContinue::none());
        }

        if cursor.is_blank() {
            return Ok(Some(BlockContinue::at(cursor)));
        }

        if cursor.match_regex("/^:::$/")?.is_some() {
            self.finished = true;
        }

        Ok(Some(BlockContinue::at(cursor)))
    }
}

/// `TabsParser::createBlockStartParser()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TabsStartParser;

impl Aware for TabsStartParser {}

impl BlockStartParserInterface for TabsStartParser {
    fn try_start(
        &self,
        cursor: &mut Cursor,
        _parser_state: &MarkdownParserState,
    ) -> Result<Option<BlockStart>> {
        if cursor.is_indented() {
            return Ok(BlockStart::none());
        }

        if cursor.match_regex("/^::: tabs/")?.is_none() {
            return Ok(BlockStart::none());
        }

        Ok(Some(
            BlockStart::of(vec![shared(TabsParser::new())]).at(cursor),
        ))
    }
}

/// `final class TabRenderer implements NodeRendererInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TabRenderer;

impl Aware for TabRenderer {}

impl NodeRendererInterface for TabRenderer {
    fn render(
        &self,
        node: &Node,
        child_renderer: &dyn ChildNodeRendererInterface,
    ) -> Result<Option<Html>> {
        if !node.is::<Tab>() {
            return Err(unexpected_node(TAB, node));
        }

        Ok(Some(Html::Text(
            child_renderer.render_nodes(&node.children())?,
        )))
    }
}

/// `final class TabsRenderer implements NodeRendererInterface`.
#[derive(Debug)]
pub struct TabsRenderer {
    twig: SharedTwig,
}

impl TabsRenderer {
    /// `new TabsRenderer($twig)`.
    pub const fn new(twig: Rc<::twig::Environment>) -> Self {
        Self {
            twig: SharedTwig(twig),
        }
    }
}

impl Aware for TabsRenderer {}

impl NodeRendererInterface for TabsRenderer {
    fn render(
        &self,
        node: &Node,
        child_renderer: &dyn ChildNodeRendererInterface,
    ) -> Result<Option<Html>> {
        if !node.is::<Tabs>() {
            return Err(unexpected_node(TABS, node));
        }

        let mut tabs = Vec::new();
        for child in node.children() {
            let Some(title) = child.downcast::<Tab>().map(|tab| tab.title.clone()) else {
                continue;
            };
            let mut tab = PhpArray::new();
            // hash('xxh3', $title)
            tab.insert(
                "id",
                Value::from(format!("{:016x}", XxHash3_64::oneshot(title.as_bytes()))),
            );
            tab.insert("title", Value::from(title));
            tab.insert(
                "content",
                Value::from(child_renderer.render_nodes(&child.children())?),
            );
            tabs.push(tab);
        }

        let Some(active_tab_id) = tabs.first().and_then(|tab| tab.get(&"id".into()).cloned())
        else {
            return Err(Error::Php {
                class: "RuntimeException",
                message: format!("The \"{TABS}\" block must contain at least one \"{TAB}\" block."),
            });
        };

        let mut context = PhpArray::new();
        context.insert(
            "tabs",
            Value::Array(PhpArray::list(tabs.into_iter().map(Value::Array))),
        );
        context.insert("active_tab_id", active_tab_id);

        Ok(Some(Html::Text(render(
            &self.twig,
            "@UXToolkit/markdown/tabs.html.twig",
            context,
        )?)))
    }
}
