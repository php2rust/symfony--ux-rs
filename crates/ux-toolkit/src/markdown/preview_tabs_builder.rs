//! `PreviewTabsBuilder`: the "Preview" and "Code" tabs of a code block.
//!
//! Upstream: symfony/ux-toolkit src/Markdown/PreviewTabsBuilder.php

use league_commonmark::exception::Result;
use league_commonmark::extension::common_mark::node::block::FencedCode;
use league_commonmark::node::Node;

use super::CodeOptions;
use super::extension::code_preview::CodePreview;
use super::extension::tabs::{Tab, Tabs};

/// `final class PreviewTabsBuilder`.
#[derive(Debug, Clone, Copy)]
pub struct PreviewTabsBuilder;

impl PreviewTabsBuilder {
    /// `build($code, $options, $language)`: a `Tabs` node with a
    /// "Preview" tab (a `CodePreview`) and a "Code" tab (a `FencedCode`
    /// whose info string carries the language and the options the host
    /// styles the code with).
    ///
    /// # Errors
    ///
    /// When a node cannot be appended (never for new nodes).
    pub fn build(code: &str, options: &CodeOptions, language: &str) -> Result<Node> {
        let tabs = Tabs::node();

        let preview_tab = Tab::node("Preview");
        preview_tab.append_child(&CodePreview::node(code, options.clone()))?;
        tabs.append_child(&preview_tab)?;

        let code_tab = Tab::node("Code");
        let mut fenced_code = FencedCode::new(3, "`", 0);
        fenced_code.info = Some(
            options
                .to_info_json()
                .map_or_else(|| language.to_owned(), |json| format!("{language} {json}")),
        );
        code.clone_into(&mut fenced_code.literal);
        code_tab.append_child(&Node::new(fenced_code))?;
        tabs.append_child(&code_tab)?;

        Ok(tabs)
    }
}
