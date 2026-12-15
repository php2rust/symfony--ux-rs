//! The live previews of code: `CodePreviewExtension`, the `CodePreview`
//! node and its renderer (`@UXToolkit/markdown/code_preview.html.twig`).
//!
//! Upstream: symfony/ux-toolkit src/Markdown/Extension/CodePreview/CodePreviewExtension.php src/Markdown/Extension/CodePreview/Node/CodePreview.php src/Markdown/Extension/CodePreview/Renderer/CodePreviewRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark shares renderers, the Twig environment and the URL generator (Rc) like PHP objects"
)]

use std::fmt;
use std::rc::Rc;

use league_commonmark::environment::{Aware, Environment, ExtensionInterface};
use league_commonmark::exception::Result;
use league_commonmark::node::{ABSTRACT_BLOCK, Node, NodeValue};
use league_commonmark::renderer::{ChildNodeRendererInterface, NodeRendererInterface};
use league_commonmark::util::html_element::Html;
use php_value::{PhpArray, Value};

use super::super::twig::{SharedTwig, render, unexpected_node};
use crate::markdown::{CodeOptions, PreviewUrlGenerator};

/// `CodePreview::class`.
pub const CODE_PREVIEW: &str =
    "Symfony\\UX\\Toolkit\\Markdown\\Extension\\CodePreview\\Node\\CodePreview";

/// A shared `?PreviewUrlGenerator`.
pub type SharedPreviewUrlGenerator = Rc<dyn PreviewUrlGenerator>;

/// `final class CodePreviewExtension implements ExtensionInterface`.
#[derive(Debug)]
pub struct CodePreviewExtension {
    renderer: Rc<CodePreviewRenderer>,
}

impl CodePreviewExtension {
    /// `new CodePreviewExtension($twig, $urlGenerator)`.
    pub fn new(
        twig: Rc<::twig::Environment>,
        url_generator: Option<SharedPreviewUrlGenerator>,
    ) -> Self {
        // Assert::commonMarkAvailable(): league/commonmark is linked in.
        Self {
            renderer: Rc::new(CodePreviewRenderer::new(twig, url_generator)),
        }
    }
}

impl ExtensionInterface for CodePreviewExtension {
    fn register(&self, environment: &Environment) -> Result<()> {
        // A new CodePreviewRenderer on the same services.
        environment.add_renderer(
            CODE_PREVIEW,
            Rc::new(CodePreviewRenderer {
                twig: self.renderer.twig.clone(),
                url_generator: self.renderer.url_generator.clone(),
            }),
            0,
        )?;
        Ok(())
    }
}

/// `final class CodePreview extends AbstractBlock`.
#[derive(Debug, Clone)]
pub struct CodePreview {
    code: String,
    options: CodeOptions,
}

impl CodePreview {
    /// `new CodePreview($code, $options)`.
    pub fn new(code: &str, options: CodeOptions) -> Self {
        Self {
            code: code.to_owned(),
            options,
        }
    }

    /// `new CodePreview($code, $options)` as a node.
    pub fn node(code: &str, options: CodeOptions) -> Node {
        Node::new(Self::new(code, options))
    }

    /// `getCode()`.
    pub fn get_code(&self) -> &str {
        &self.code
    }

    /// `getOptions()`.
    pub const fn get_options(&self) -> &CodeOptions {
        &self.options
    }
}

impl NodeValue for CodePreview {
    fn class_chain(&self) -> &'static [&'static str] {
        &[CODE_PREVIEW, ABSTRACT_BLOCK]
    }

    fn properties(&self) -> Vec<(&'static str, Value)> {
        vec![("code", Value::from(self.code.as_str()))]
    }
}

/// `final class CodePreviewRenderer implements NodeRendererInterface`.
pub struct CodePreviewRenderer {
    twig: SharedTwig,
    url_generator: Option<SharedPreviewUrlGenerator>,
}

impl fmt::Debug for CodePreviewRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodePreviewRenderer")
            .field("twig", &self.twig)
            .field("url_generator", &self.url_generator.is_some())
            .finish()
    }
}

impl CodePreviewRenderer {
    /// `new CodePreviewRenderer($twig, $urlGenerator)`.
    pub const fn new(
        twig: Rc<::twig::Environment>,
        url_generator: Option<SharedPreviewUrlGenerator>,
    ) -> Self {
        Self {
            twig: SharedTwig(twig),
            url_generator,
        }
    }
}

impl Aware for CodePreviewRenderer {}

impl NodeRendererInterface for CodePreviewRenderer {
    fn render(
        &self,
        node: &Node,
        _child_renderer: &dyn ChildNodeRendererInterface,
    ) -> Result<Option<Html>> {
        let Some((code, options)) = node
            .downcast::<CodePreview>()
            .map(|preview| (preview.code.clone(), preview.options.clone()))
        else {
            return Err(unexpected_node(CODE_PREVIEW, node));
        };

        let preview_url = self
            .url_generator
            .as_ref()
            .and_then(|generator| generator.generate(&code, &options));

        let mut context = PhpArray::new();
        context.insert("previewUrl", preview_url.map_or(Value::Null, Value::from));
        context.insert("code", Value::from(code));

        Ok(Some(Html::Text(render(
            &self.twig,
            "@UXToolkit/markdown/code_preview.html.twig",
            context,
        )?)))
    }
}
