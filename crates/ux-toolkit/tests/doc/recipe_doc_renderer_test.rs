//! Port of tests/Doc/RecipeDocRendererTest.php. The kernel's `twig`
//! service is [`super::twig`]; the `KitFactory` is the real one.
//!
//! Upstream: symfony/ux-toolkit tests/Doc/RecipeDocRendererTest.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark and the renderer share their services (Rc)"
)]

use std::rc::Rc;

use league_commonmark::environment::{Aware, Environment};
use league_commonmark::exception::Result as CmResult;
use league_commonmark::extension::common_mark::CommonMarkCoreExtension;
use league_commonmark::extension::common_mark::node::block::{FENCED_CODE, FencedCode};
use league_commonmark::node::Node;
use league_commonmark::renderer::{ChildNodeRendererInterface, NodeRendererInterface};
use league_commonmark::util::html_element::Html;
use php_value::PhpArray;
use symfony_ux_toolkit::doc::RecipeDocRenderer;
use symfony_ux_toolkit::kit::Kit;
use symfony_ux_toolkit::markdown::extension::code_preview::SharedPreviewUrlGenerator;
use symfony_ux_toolkit::markdown::extension::tabs::TabsExtension;
use symfony_ux_toolkit::markdown::{CodeOptions, PreviewUrlGenerator};
use symfony_ux_toolkit::recipe::Recipe;

use super::twig;
use crate::support::{fixtures_dir, load_kit_at, local_kit_path};

/// The anonymous `PreviewUrlGenerator`.
struct FixedUrlGenerator(Option<String>);

impl PreviewUrlGenerator for FixedUrlGenerator {
    fn generate(&self, _code: &str, _options: &CodeOptions) -> Option<String> {
        self.0.clone()
    }
}

/// `previewUrlGenerator($url)`.
fn preview_url_generator(url: Option<&str>) -> SharedPreviewUrlGenerator {
    Rc::new(FixedUrlGenerator(url.map(str::to_owned)))
}

/// `renderer()`.
fn renderer() -> RecipeDocRenderer {
    RecipeDocRenderer::new(twig(), None, None)
}

/// `loadWidgetRecipe()`.
fn load_widget_recipe() -> (Kit, Recipe) {
    let kit = load_kit_at(&format!("{}/kits/render-stimulus-doc", fixtures_dir()));
    let recipe = kit.get_recipe("widget", None).cloned().unwrap();
    (kit, recipe)
}

/// `loadPostLinkRecipe()`.
fn load_post_link_recipe() -> (Kit, Recipe) {
    let kit = load_kit_at(&local_kit_path("common"));
    let recipe = kit.get_recipe("post-link", None).cloned().unwrap();
    (kit, recipe)
}

/// `new Recipe($recipe->name, $recipe->absolutePath, $recipe->manifest,
/// doc: $doc)`.
fn with_doc(recipe: &Recipe, doc: &str) -> Recipe {
    Recipe::new(
        recipe.name.clone(),
        recipe.absolute_path.clone(),
        recipe.manifest.clone(),
        Some(doc.to_owned()),
    )
    .unwrap()
}

#[test]
fn testRenderAsMarkdownResolvesExamplesAndOmitsInteractiveDirectives() {
    let (kit, recipe) = load_post_link_recipe();
    let markdown = renderer().render_as_markdown(&kit, &recipe).unwrap();

    // Install command (kit id is the kit directory name).
    assert!(markdown.contains("ux:install post-link --kit common"));
    // Portable Markdown: examples resolved to fences, no interactive directives left.
    assert!(!markdown.contains("::: example"));
    assert!(!markdown.contains("::: tabs"));
    assert!(markdown.contains("```twig"));
    assert!(markdown.contains("<twig:PostLink"));
    // No render metadata (info string) leaks into portable Markdown.
    assert!(!markdown.contains("\"preview\""));
    // API reference from the component docblocks.
    assert!(markdown.contains("## API Reference"));
    assert!(markdown.contains("<twig:PostLink>"));
}

#[test]
fn testTheInstallStepsAnnounceTheVersionTheRecipeWasAddedIn() {
    let (kit, recipe) = load_post_link_recipe();
    let markdown = renderer().render_as_markdown(&kit, &recipe).unwrap();
    assert!(markdown.contains("Available since UX Toolkit 3.4."));

    let url_generator = preview_url_generator(Some("https://preview.test/render"));
    let rendered = renderer()
        .render_as_html(&kit, &recipe, url_generator, None)
        .unwrap();
    assert!(rendered.html.contains("Available since UX Toolkit 3.4."));

    // A recipe that declares no version says nothing.
    let (kit, recipe) = load_widget_recipe();
    assert_eq!(None, recipe.manifest.version_added);
    assert!(
        !renderer()
            .render_as_markdown(&kit, &recipe)
            .unwrap()
            .contains("Available since UX Toolkit")
    );
}

#[test]
fn testRenderAsHtmlProducesTabsAndALivePreview() {
    let (kit, recipe) = load_post_link_recipe();
    let url_generator = preview_url_generator(Some("https://preview.test/render"));
    let rendered = renderer()
        .render_as_html(&kit, &recipe, url_generator, None)
        .unwrap();

    assert!(rendered.html.contains("toolkit-tabs"));
    assert!(rendered.html.contains("<iframe"));
    assert!(
        rendered
            .html
            .contains("src=\"https://preview.test/render\"")
    );
    assert!(rendered.html.contains("PostLink"));

    assert_ne!(rendered.table_of_contents.len(), 0);
    for item in &rendered.table_of_contents {
        assert!([2, 3].contains(&item.level));
        assert_ne!("", item.id);
        assert_ne!("", item.title);
    }
    assert!(
        rendered
            .table_of_contents
            .iter()
            .any(|item| item.title == "API Reference")
    );
}

#[test]
fn testACustomDocMdControlsTheLayoutAndInjectsGeneratedContent() {
    let (kit, recipe) = load_post_link_recipe();

    // A recipe can ship a README.md that drives the layout, adds its own prose, and drops in the
    // generated pieces with directives.
    let recipe = with_doc(
        &recipe,
        "## Installation\n\nA custom note before the install steps.\n\n::: installation",
    );

    let markdown = renderer().render_as_markdown(&kit, &recipe).unwrap();

    assert!(markdown.contains("A custom note before the install steps."));
    assert!(markdown.contains("ux:install post-link --kit common"));
    // The `::: installation` directive is replaced by the generated steps.
    assert!(!markdown.contains("::: installation"));
    // Nothing the author did not ask for: no Demo, no API reference.
    assert!(!markdown.contains("## API Reference"));
    assert!(!markdown.contains("```twig"));
}

#[test]
fn testRenderAsMarkdownIncludesStimulusControllerApiReference() {
    let (kit, recipe) = load_widget_recipe();
    let markdown = renderer().render_as_markdown(&kit, &recipe).unwrap();

    assert!(markdown.contains("## API Reference"));
    // The controller identifier is derived from the `*_controller.js` filename.
    assert!(markdown.contains("`data-controller=\"widget\"`"));
    // Value: name/type from the code, `data-*` attribute derived (camelCase to kebab-case), description from the `@value` tag.
    assert!(markdown.contains("`data-widget-auto-close-value`"));
    assert!(markdown.contains("Delay in milliseconds before the widget closes."));
    // Target from `static targets`, described by the `@target` tag.
    assert!(markdown.contains("| `panel` |"));
    // Class from `static classes`, rendered by its derived `data-*-class` attribute and `@css-class` description.
    assert!(
        markdown.contains("| `data-widget-open-class` | Applied to the widget while it is open. |")
    );
    // Outlet from `static outlets`, rendered by its derived `data-*-outlet` attribute and `@outlet` description.
    assert!(markdown.contains(
        "| `data-widget-status-outlet` | Linked status controller updated when the widget toggles. |"
    ));
    // Actions are opt-in from `@action` tags, each bounded to its own description.
    assert!(markdown.contains("| `toggle` | Toggles the widget open state. |"));
}

#[test]
fn testRenderAsHtmlIncludesStimulusControllerApiReference() {
    let (kit, recipe) = load_widget_recipe();
    let url_generator = preview_url_generator(Some("https://preview.test/render"));
    let html = renderer()
        .render_as_html(&kit, &recipe, url_generator, None)
        .unwrap()
        .html;

    // The Stimulus API reference must also render on the HTML path (tables, not just Markdown).
    assert!(html.contains("<table"));
    assert!(html.contains("data-controller"));
    assert!(html.contains("data-widget-auto-close-value"));
    assert!(html.contains("panel"));
    assert!(html.contains("data-widget-open-class"));
    assert!(html.contains("data-widget-status-outlet"));
    assert!(html.contains("toggle"));
    assert!(html.contains("Toggles the widget open state."));
}

/// The anonymous fenced-code renderer: `<pre data-info="...">`.
#[derive(Debug)]
struct InfoRenderer;

impl Aware for InfoRenderer {}

impl NodeRendererInterface for InfoRenderer {
    fn render(
        &self,
        node: &Node,
        _child_renderer: &dyn ChildNodeRendererInterface,
    ) -> CmResult<Option<Html>> {
        let info = node
            .downcast::<FencedCode>()
            .and_then(|code| code.info.clone())
            .unwrap_or_default();
        // htmlspecialchars($info, ENT_QUOTES)
        let escaped = info
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('\'', "&#039;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        Ok(Some(Html::Text(format!(
            "<pre data-info=\"{escaped}\"></pre>"
        ))))
    }
}

#[test]
fn testHtmlInstallationStepsCarryTheFileNameInTheInfoString() {
    let (kit, recipe) = load_post_link_recipe();
    // A doc with only the install directive: no previews/alerts, so a small environment is enough.
    let recipe = with_doc(&recipe, "## Installation\n\n::: installation");
    let url_generator = preview_url_generator(None);

    // Mirror the host: a fenced-code renderer that surfaces the info string so we can assert the
    // filename travels with the block (as ux.symfony.com's renderer reads it back).
    let environment = Environment::new(&PhpArray::new()).unwrap();
    environment
        .add_extension(Rc::new(CommonMarkCoreExtension))
        .unwrap();
    environment
        .add_extension(Rc::new(TabsExtension::new(twig())))
        .unwrap();
    environment
        .add_renderer(FENCED_CODE, Rc::new(InfoRenderer), 10)
        .unwrap();

    let html = renderer()
        .render_as_html(&kit, &recipe, url_generator, Some(environment))
        .unwrap()
        .html;

    assert!(
        html.contains("&quot;filename&quot;:&quot;templates/components/PostLink.html.twig&quot;")
    );
}
