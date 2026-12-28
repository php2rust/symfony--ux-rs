//! `RecipeDocRenderer`: a recipe's documentation, as portable Markdown
//! or as HTML with tabs and live previews.
//!
//! The Twig context of `@UXToolkit/doc/_installation.md.twig` and
//! `_api_reference.md.twig` holds arrays where PHP gives objects (the
//! recipe, the component and Stimulus controller docs, the
//! dependencies as their strings): the templates only read their
//! properties, which Twig reads the same way from an array.
//!
//! Upstream: symfony/ux-toolkit src/Doc/RecipeDocRenderer.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig and league/commonmark share their environments and extensions (Rc)"
)]

use std::cell::RefCell;
use std::fmt::{Debug, Formatter, Result as FmtResult};
use std::fs;
use std::path::Path as StdPath;
use std::rc::Rc;

use league_commonmark::converter::MarkdownConverter;
use league_commonmark::environment::{Environment, EnvironmentRef};
use league_commonmark::extension::common_mark::CommonMarkCoreExtension;
use league_commonmark::extension::common_mark::node::block::Heading;
use league_commonmark::extension::heading_permalink::HeadingPermalinkExtension;
use league_commonmark::extension::table::TableExtension;
use league_commonmark::node::Node;
use league_commonmark::node::node_iterator::FLAG_BLOCKS_ONLY;
use league_commonmark::renderer::ChildNodeRendererInterface;
use league_commonmark::renderer::html_renderer::HtmlRenderer;
use php_value::{PhpArray, Value, php_array};

use super::rendered_recipe_doc::{RenderedRecipeDoc, TableOfContentsItem};
use crate::component::ComponentDoc;
use crate::component::component_doc_parser::ComponentDocParser;
use crate::component::stimulus_controller::StimulusController;
use crate::component::stimulus_controller_doc::StimulusControllerDoc;
use crate::component::stimulus_controller_doc_parser::StimulusControllerDocParser;
use crate::exception::{Error, ErrorClass, Result};
use crate::installer::pool_resolver::PoolResolver;
use crate::kit::Kit;
use crate::markdown::CodeOptions;
use crate::markdown::extension::alert::AlertExtension;
use crate::markdown::extension::code_preview::{CodePreviewExtension, SharedPreviewUrlGenerator};
use crate::markdown::extension::fenced_code_preview::FencedCodePreviewExtension;
use crate::markdown::extension::popover::PopoverExtension;
use crate::markdown::extension::tabs::TabsExtension;
use crate::recipe::Recipe;
use crate::recipe::recipe::join;
use crate::{Assert, regex};

/// The Twig error classes, as `'static` class names.
const TWIG_ERRORS: [&str; 4] = [
    "Twig\\Error\\LoaderError",
    "Twig\\Error\\RuntimeError",
    "Twig\\Error\\SyntaxError",
    "Twig\\Error\\Error",
];

/// `final class RecipeDocRenderer`.
pub struct RecipeDocRenderer {
    twig: Rc<twig::Environment>,
    component_doc_parser: ComponentDocParser,
    stimulus_controller_doc_parser: StimulusControllerDocParser,
}

impl Debug for RecipeDocRenderer {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.debug_struct("RecipeDocRenderer").finish_non_exhaustive()
    }
}

impl RecipeDocRenderer {
    /// `new RecipeDocRenderer($twig, $componentDocParser,
    /// $stimulusControllerDocParser)`.
    pub fn new(
        twig: Rc<twig::Environment>,
        component_doc_parser: Option<ComponentDocParser>,
        stimulus_controller_doc_parser: Option<StimulusControllerDocParser>,
    ) -> Self {
        Self {
            component_doc_parser: component_doc_parser
                .unwrap_or_else(|| ComponentDocParser::new(Some(Rc::clone(&twig)))),
            stimulus_controller_doc_parser: stimulus_controller_doc_parser
                .unwrap_or(StimulusControllerDocParser),
            twig,
        }
    }

    /// `renderAsMarkdown($kit, $recipe)`.
    ///
    /// # Errors
    ///
    /// The errors of the recipe's files, of the docs and of Twig.
    pub fn render_as_markdown(&self, kit: &Kit, recipe: &Recipe) -> Result<String> {
        // Portable Markdown carries no render metadata: strip any `{json}` info string from fenced blocks.
        Ok(regex::replace(
            r"/^(```\S+)\h+\{.*\}\h*$/m",
            "$1",
            &self.render_body(kit, recipe, "markdown")?,
        ))
    }

    /// `renderAsHtml($kit, $recipe, $previewUrlGenerator, $environment)`.
    ///
    /// A host can inject its own `CommonMark` environment; the
    /// recipe-specific extensions are always added on top. When none is
    /// given, a standalone default is built with the Toolkit's own
    /// Markdown extensions.
    ///
    /// # Errors
    ///
    /// The errors of [`Self::render_as_markdown`] and of league/commonmark.
    pub fn render_as_html(
        &self,
        kit: &Kit,
        recipe: &Recipe,
        preview_url_generator: SharedPreviewUrlGenerator,
        environment: Option<EnvironmentRef>,
    ) -> Result<RenderedRecipeDoc> {
        Assert::common_mark_available()?;

        let environment = match environment {
            Some(environment) => environment,
            None => self.default_environment()?,
        };
        environment.add_extension(Rc::new(CodePreviewExtension::new(
            Rc::clone(&self.twig),
            Some(preview_url_generator),
        )))?;
        environment.add_extension(Rc::new(FencedCodePreviewExtension::new()))?;

        let rendered = MarkdownConverter::new(Rc::clone(&environment))
            .convert(self.render_body(kit, recipe, "html")?)?;

        Ok(RenderedRecipeDoc {
            html: rendered.get_content().to_owned(),
            table_of_contents: Self::extract_table_of_contents(
                rendered.get_document(),
                environment,
            )?,
        })
    }

    /// The standalone `CommonMark` environment of [`Self::render_as_html`].
    fn default_environment(&self) -> Result<EnvironmentRef> {
        // id-only anchors so the table of contents has ids to link to.
        let environment = Environment::new(&php_array![
            "heading_permalink" => php_array![
                "insert" => "none",
                "apply_id_to_heading" => true,
            ],
        ])?;
        environment.add_extension(Rc::new(CommonMarkCoreExtension))?;
        environment.add_extension(Rc::new(TableExtension))?;
        environment.add_extension(Rc::new(HeadingPermalinkExtension))?;
        environment.add_extension(Rc::new(AlertExtension::new(Rc::clone(&self.twig))))?;
        environment.add_extension(Rc::new(TabsExtension::new(Rc::clone(&self.twig))))?;
        environment.add_extension(Rc::new(PopoverExtension::new(Rc::clone(&self.twig))))?;
        Ok(environment)
    }

    /// `extractTableOfContents($document, $environment)`: the `<h2>`/`<h3>`
    /// nodes carry the `id` stamped by the heading-anchor extension; their
    /// inner HTML is kept (e.g. `<code>`).
    fn extract_table_of_contents(
        document: &Node,
        environment: EnvironmentRef,
    ) -> Result<Vec<TableOfContentsItem>> {
        let renderer = HtmlRenderer::new(environment);
        let mut items = Vec::new();
        for node in document.iterator(FLAG_BLOCKS_ONLY) {
            let Some(level) = node.downcast::<Heading>().map(|heading| heading.level) else {
                continue;
            };
            if ![2, 3].contains(&level) {
                continue;
            }

            let id = node.data().get_or("attributes/id", Value::Null)?;
            if id.is_null() {
                continue;
            }

            items.push(TableOfContentsItem {
                level,
                title: renderer.render_nodes(&node.children())?,
                id: id
                    .to_php_string()
                    .map_or_else(String::new, |id| id.to_string_lossy().into_owned()),
            });
        }

        Ok(items)
    }

    /// `renderBody($kit, $recipe, $format)`.
    fn render_body(&self, kit: &Kit, recipe: &Recipe, format: &str) -> Result<String> {
        let (context, has_reference) = self.build_context(kit, recipe, format)?;
        let body = recipe
            .doc
            .clone()
            .unwrap_or_else(|| Self::default_body(recipe, has_reference));

        let failure = RefCell::new(None);
        let rendered = regex::replace_callback(
            r"/^::: (?<directive>installation|api-reference)\s*$/m",
            &body,
            |matches| {
                let name = format!(
                    "@UXToolkit/doc/_{}.md.twig",
                    matches.name("directive").replace('-', "_")
                );
                match self.twig.render(name.as_bytes(), context.clone()) {
                    Ok(out) => php_trim(&String::from_utf8_lossy(&out)).to_owned(),
                    Err(error) => {
                        failure
                            .borrow_mut()
                            .get_or_insert_with(|| twig_error(&error));
                        String::new()
                    }
                }
            },
        );
        failure.into_inner().map_or(Ok(rendered), Err)
    }

    /// `defaultBody($recipe, $hasApiReference)`.
    fn default_body(recipe: &Recipe, has_api_reference: bool) -> String {
        let mut body = format!(
            "# {}\n\n## Installation\n\n::: installation\n",
            recipe.manifest.name
        );
        if has_api_reference {
            body.push_str("\n## API Reference\n\n::: api-reference\n");
        }
        body
    }

    /// `buildContext($kit, $recipe, $format)`, and whether it has an API
    /// or a Stimulus reference.
    fn build_context(&self, kit: &Kit, recipe: &Recipe, format: &str) -> Result<(PhpArray, bool)> {
        let pool = PoolResolver.resolve_for_recipe(kit, recipe)?;

        let mut files = Vec::new();
        for (recipe_absolute_path, recipe_files) in pool.get_files() {
            // The kit-global files (e.g. fonts) would otherwise be listed on every recipe page
            if *recipe_absolute_path == kit.absolute_path {
                continue;
            }

            for (_, file) in recipe_files {
                let source = join(&[recipe_absolute_path, &file.source_relative_path_name])?;
                let content = if is_file(&source) {
                    fs::read_to_string(&source).map_err(|e| Error::runtime(e.to_string()))?
                } else {
                    String::new()
                };
                let language = StdPath::new(&source)
                    .extension()
                    .map_or_else(String::new, |ext| ext.to_string_lossy().into_owned());
                let info = CodeOptions::new(Some(file.source_relative_path_name.clone()), false)
                    .to_info_json();
                files.push(Value::Array(php_array![
                    "path_name" => file.source_relative_path_name.as_str(),
                    "content" => content,
                    "language" => language,
                    "info" => info.map_or(Value::Null, Value::from),
                ]));
            }
        }

        let strings =
            |values: Vec<String>| Value::Array(PhpArray::list(values.into_iter().map(Value::from)));

        let api_reference = self.extract_api_reference(recipe)?;
        let stimulus_reference = self.extract_stimulus_controller_reference(recipe)?;
        let has_reference = !api_reference.is_empty() || !stimulus_reference.is_empty();

        let mut api = PhpArray::new();
        for (name, doc) in api_reference {
            api.insert(name.as_str(), Value::Array(component_doc(&doc)));
        }
        let mut stimulus = PhpArray::new();
        for (identifier, doc) in stimulus_reference {
            stimulus.insert(
                identifier.as_str(),
                Value::Array(stimulus_controller_doc(&doc)),
            );
        }

        let context = php_array![
            "kit_id" => basename(&kit.absolute_path),
            "recipe" => php_array![
                "name" => recipe.name.as_str(),
                "manifest" => php_array![
                    "name" => recipe.manifest.name.as_str(),
                    "versionAdded" => recipe.manifest.version_added.as_deref().map_or(Value::Null, Value::from),
                ],
            ],
            "files" => PhpArray::list(files),
            "php_package_dependencies" => strings(pool.get_php_package_dependencies().iter().map(|(_, d)| d.to_string()).collect()),
            "npm_package_dependencies" => strings(pool.get_npm_package_dependencies().iter().map(|(_, d)| d.to_string()).collect()),
            "importmap_package_dependencies" => strings(pool.get_importmap_package_dependencies().iter().map(|(_, d)| d.to_string()).collect()),
            "api_reference" => api,
            "stimulus_reference" => stimulus,
            "format" => format,
        ];
        Ok((context, has_reference))
    }

    /// `extractApiReference($recipe)`.
    fn extract_api_reference(&self, recipe: &Recipe) -> Result<Vec<(String, ComponentDoc)>> {
        let mut api_reference = Vec::new();
        for file in recipe.get_files()? {
            let source = &file.source_relative_path_name;
            let Some(component) = source
                .strip_prefix("templates/components/")
                .and_then(|rest| rest.strip_suffix(".html.twig"))
            else {
                continue;
            };

            let file_path = join(&[&recipe.absolute_path, source])?;
            if !is_file(&file_path) {
                continue;
            }

            let contents =
                fs::read_to_string(&file_path).map_err(|e| Error::runtime(e.to_string()))?;
            let component_doc = self.component_doc_parser.parse(&contents)?;
            if component_doc.props.is_empty() && component_doc.blocks.is_empty() {
                continue;
            }

            let component_name = component.replace('/', ":");
            set(&mut api_reference, component_name, component_doc);
        }

        Ok(api_reference)
    }

    /// `extractStimulusControllerReference($recipe)`.
    fn extract_stimulus_controller_reference(
        &self,
        recipe: &Recipe,
    ) -> Result<Vec<(String, StimulusControllerDoc)>> {
        let mut stimulus_reference = Vec::new();
        for file in recipe.get_files()? {
            let source = &file.source_relative_path_name;
            if !StimulusController::is_filename(source)
                || !source.starts_with("assets/controllers/")
            {
                continue;
            }

            let file_path = join(&[&recipe.absolute_path, source])?;
            let Some(contents) = is_file(&file_path)
                .then(|| fs::read_to_string(&file_path).ok())
                .flatten()
            else {
                continue;
            };

            let identifier = StimulusController::identifier(source);
            let controller_doc = self
                .stimulus_controller_doc_parser
                .parse(&contents, &identifier);
            if controller_doc.is_empty() {
                continue;
            }

            set(&mut stimulus_reference, identifier, controller_doc);
        }

        Ok(stimulus_reference)
    }
}

/// `$array[$key] = $value` on an ordered list of pairs.
fn set<T>(array: &mut Vec<(String, T)>, key: String, value: T) {
    match array.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => array.push((key, value)),
    }
}

/// `is_file($path)`.
fn is_file(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file())
}

/// `basename($path)`.
fn basename(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .to_owned()
}

/// `trim($string)`: PHP's default characters.
fn php_trim(string: &str) -> &str {
    string.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// A Twig error as the Toolkit reports it.
fn twig_error(error: &twig::Error) -> Error {
    let class = TWIG_ERRORS
        .into_iter()
        .find(|class| *class == error.class())
        .unwrap_or("Twig\\Error\\Error");
    Error::new(
        ErrorClass::Other(class),
        String::from_utf8_lossy(error.message()).into_owned(),
    )
}

/// An optional string as a Twig value.
fn nullable(value: Option<&String>) -> Value {
    value.map_or(Value::Null, |value| Value::from(value.as_str()))
}

/// A `ComponentDoc` as the templates read it.
fn component_doc(doc: &ComponentDoc) -> PhpArray {
    let props = doc.props.iter().map(|prop| {
        Value::Array(php_array![
            "name" => prop.name.as_str(),
            "type" => prop.r#type.as_str(),
            "description" => prop.description.as_str(),
            "default" => nullable(prop.default.as_ref()),
        ])
    });
    let blocks = doc.blocks.iter().map(|block| {
        Value::Array(php_array![
            "name" => block.name.as_str(),
            "description" => block.description.as_str(),
        ])
    });
    php_array![
        "props" => PhpArray::list(props),
        "blocks" => PhpArray::list(blocks),
    ]
}

/// A `StimulusControllerDoc` as the templates read it.
fn stimulus_controller_doc(doc: &StimulusControllerDoc) -> PhpArray {
    let values = doc.values.iter().map(|value| {
        Value::Array(php_array![
            "name" => value.name.as_str(),
            "attribute" => value.attribute.as_str(),
            "type" => value.r#type.as_str(),
            "default" => nullable(value.default.as_ref()),
            "description" => value.description.as_str(),
        ])
    });
    let named = |name: &str, description: &str| {
        Value::Array(php_array!["name" => name, "description" => description])
    };
    let attributed = |name: &str, attribute: &str, description: &str| {
        Value::Array(php_array![
            "name" => name,
            "attribute" => attribute,
            "description" => description,
        ])
    };
    php_array![
        "values" => PhpArray::list(values),
        "targets" => PhpArray::list(doc.targets.iter().map(|t| named(&t.name, &t.description))),
        "classes" => PhpArray::list(doc.classes.iter().map(|c| attributed(&c.name, &c.attribute, &c.description))),
        "outlets" => PhpArray::list(doc.outlets.iter().map(|o| attributed(&o.name, &o.attribute, &o.description))),
        "actions" => PhpArray::list(doc.actions.iter().map(|a| named(&a.name, &a.description))),
    ]
}
