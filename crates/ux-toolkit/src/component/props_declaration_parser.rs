//! `PropsDeclarationParser`: reads the `{% props %}` declaration of a
//! component template through Twig's own parser.
//!
//! Upstream: symfony/ux-toolkit src/Component/PropsDeclarationParser.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig environments and extensions are shared (Rc), as PHP shares objects"
)]

use std::any::Any;
use std::fmt;
use std::rc::Rc;

use symfony_ux_twig_component::twig::props_node;
use symfony_ux_twig_component::twig::props_token_parser::PropsTokenParser;
use twig::extension::Extension;
use twig::token_parser::TokenParser;
use twig::{Attr, Environment, Node, NodeClass, Source};

use crate::component::declared_prop::DeclaredProp;
use crate::component::props_declaration::PropsDeclaration;
use crate::regex;

/// `{%-? props ... -?%}`.
const RE_PROPS: &str = "/\\{%-?\\s*props\\b.*?-?%\\}/s";

/// `$twig->addTokenParser(new PropsTokenParser())`.
#[derive(Debug)]
struct PropsOnly;

impl Extension for PropsOnly {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\Toolkit\\Component\\PropsDeclarationParser"
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        vec![Rc::new(PropsTokenParser)]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// `final class PropsDeclarationParser`.
#[derive(Clone)]
pub struct PropsDeclarationParser {
    twig: Rc<Environment>,
}

impl fmt::Debug for PropsDeclarationParser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropsDeclarationParser")
            .finish_non_exhaustive()
    }
}

impl Default for PropsDeclarationParser {
    fn default() -> Self {
        Self::new(None)
    }
}

/// An exotic default expression: the default is documentation-only.
struct Unsupported;

impl PropsDeclarationParser {
    /// `new PropsDeclarationParser($twig)`: `None` for an isolated
    /// environment that only knows `{% props %}`.
    pub fn new(twig: Option<Rc<Environment>>) -> Self {
        Self {
            twig: twig.unwrap_or_else(Self::create_isolated_environment),
        }
    }

    /// `createIsolatedEnvironment()`.
    pub(crate) fn create_isolated_environment() -> Rc<Environment> {
        Rc::new(Environment::new(vec![Rc::new(PropsOnly)]).unwrap_or_default())
    }

    /// `parse($source)`: `None` without a `{% props %}` tag, or when the
    /// tag does not parse.
    pub fn parse(&self, source: &str) -> Option<PropsDeclaration> {
        let matches = regex::first(RE_PROPS, source)?;
        let stream = self
            .twig
            .tokenize(Source::new(matches.get(0).as_bytes(), "props"))
            .ok()?;
        let module = self.twig.parse(stream).ok()?;
        let props_node = Self::find_props_node(&module)?;

        let Some(Attr::Array(names)) = props_node.attr("names") else {
            return Some(PropsDeclaration { props: Vec::new() });
        };
        let mut props = Vec::new();
        for (_, name) in names {
            let name = name.as_bytes().unwrap_or_default().to_vec();
            let documentation = props_node::prop_documentation(&props_node, &name)
                .map(|doc| String::from_utf8_lossy(&doc).into_owned());
            let default = props_node.node(twig::Key::Str(name.clone()));
            props.push(DeclaredProp {
                name: String::from_utf8_lossy(&name).into_owned(),
                has_default: default.is_some(),
                default: default.and_then(|node| Self::render(&node).ok()),
                documentation,
            });
        }
        Some(PropsDeclaration { props })
    }

    fn find_props_node(node: &Node) -> Option<Node> {
        if node.attr_bytes("class").as_deref() == Some(props_node::CLASS.as_bytes()) {
            return Some(node.clone());
        }
        node.children()
            .iter()
            .find_map(|(_, child)| Self::find_props_node(child))
    }

    /// `render()`: a constant or an array of constants in its canonical
    /// form.
    fn render(node: &Node) -> Result<String, Unsupported> {
        if node.is(NodeClass::ConstantExpression) {
            return Ok(match node.attr("value") {
                Some(Attr::Str(value)) => {
                    format!("'{}'", String::from_utf8_lossy(&value).replace('\'', "\\'"))
                }
                Some(Attr::Bool(value)) => if value { "true" } else { "false" }.to_owned(),
                None | Some(Attr::Null) => "null".to_owned(),
                Some(value) => {
                    String::from_utf8_lossy(&value.to_php_string().unwrap_or_default()).into_owned()
                }
            });
        }

        if node.is(NodeClass::ArrayExpression) {
            let pairs = node.key_value_pairs();
            if pairs.is_empty() {
                return Ok("[]".to_owned());
            }

            if node.is_sequence() {
                let values = pairs
                    .iter()
                    .map(|(_, value)| Self::render(value))
                    .collect::<Result<Vec<_>, _>>()?;
                return Ok(format!("[{}]", values.join(", ")));
            }

            let mut parts = Vec::new();
            for (key, value) in &pairs {
                parts.push(format!(
                    "{}: {}",
                    Self::render_key(key)?,
                    Self::render(value)?
                ));
            }
            return Ok(format!("{{{}}}", parts.join(", ")));
        }

        Err(Unsupported)
    }

    fn render_key(node: &Node) -> Result<String, Unsupported> {
        if node.is(NodeClass::ConstantExpression)
            && let Some(Attr::Str(value)) = node.attr("value")
        {
            let value = String::from_utf8_lossy(&value).into_owned();
            if regex::is_match("/^[a-zA-Z_]\\w*$/", &value) {
                return Ok(value);
            }
        }
        Self::render(node)
    }
}
