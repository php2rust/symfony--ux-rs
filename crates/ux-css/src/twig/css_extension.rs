//! Port of `Symfony\UX\Css\Twig\CssExtension` (internal).
//!
//! An application compiles its templates before it runs. Its build script
//! gives the compiler [`CssExtension::from_config`], with the `ux_css`
//! configuration of the application.
//!
//! Upstream: symfony/ux-css src/Twig/CssExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "the validator shares its engine, as PHP shares objects"
)]

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, Value};
use twig::TwigCallable;
use twig::extension::Extension;
use twig::node_visitor::NodeVisitor;

use crate::dependency_injection::panda_config_converter;
use crate::engine::Engine;
use crate::exception::Error;
use crate::twig::css_callables;
use crate::twig::css_node_visitor::CssNodeVisitor;
use crate::validation::StyleValidator;
use crate::{php, resources};

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\Twig\\CssExtension";

/// `CssExtension`.
#[derive(Debug, Clone)]
pub struct CssExtension {
    node_visitor: CssNodeVisitor,
}

impl CssExtension {
    /// `new CssExtension($nodeVisitor)`.
    #[must_use]
    pub const fn new(node_visitor: CssNodeVisitor) -> Self {
        Self { node_visitor }
    }

    /// The extension that a build script needs, from the `ux_css`
    /// configuration of the application.
    pub fn from_config(config: &PhpArray) -> Result<Self, Error> {
        let project = project_config(config)?;
        let is_strict = |option: &str| php::get(config, option).is_none_or(Value::is_truthy);
        let engine = Arc::new(Engine::from_project_config(&project));
        let validator = Arc::new(
            StyleValidator::new(Arc::clone(&engine))
                .strict_tokens(is_strict("strict_tokens"))
                .strict_property_values(is_strict("strict_property_values")),
        );
        Ok(Self::new(CssNodeVisitor::new(
            Box::new(move || Ok(Arc::clone(&engine))),
            Box::new(move || Ok(Arc::clone(&validator))),
        )))
    }

    /// The node visitor that resolves `css()` and `cva()`.
    #[must_use]
    pub const fn node_visitor(&self) -> &CssNodeVisitor {
        &self.node_visitor
    }
}

/// The project config of the `ux_css` configuration, with the default
/// tokens that it names.
pub fn project_config(config: &PhpArray) -> Result<PhpArray, Error> {
    let mut config = config.clone();
    let defaults = config.remove(&"default_tokens".into());
    if defaults.is_some_and(|defaults| defaults == Value::from("panda")) {
        let empty = PhpArray::new();
        let tokens = php::get_array(&config, "tokens").unwrap_or(&empty);
        let defaults = php::get_array(&resources::PANDA_TOKENS, "tokens").unwrap_or(&empty);
        let tokens = panda_config_converter::merge_tokens(defaults.clone(), tokens);
        config.insert("tokens", Value::Array(tokens));
    }
    panda_config_converter::convert(&config)
}

impl Extension for CssExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        css_callables::functions()
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        vec![Box::new(self.node_visitor.traversal())]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
