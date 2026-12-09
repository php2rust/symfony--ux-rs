//! Port of `Symfony\UX\TwigComponent\Twig\ComponentExtension` (internal):
//! the `component`, `provide` and `inject` functions, whose runtime is
//! `ComponentRuntime`, and the `component` and `props` tags.
//!
//! A build script can include this file, so it only uses `twig`.
//!
//! Upstream: symfony/ux-twig-component src/Twig/ComponentExtension.php

use std::any::Any;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Extension gives its token parsers as Rc, as PHP shares them"
)]
use std::rc::Rc;

use twig::compiler::Compiler;
use twig::extension::Extension;
use twig::node::Node;
use twig::token_parser::TokenParser;
use twig::{Error, TwigCallable};

use crate::twig::component_token_parser::ComponentTokenParser;
use crate::twig::props_token_parser::PropsTokenParser;
use crate::twig::{callables, component_node, props_node};

/// The extension's class.
pub const EXTENSION: &str = "Symfony\\UX\\TwigComponent\\Twig\\ComponentExtension";

/// `ComponentExtension`. Its runtime, `ComponentRuntime`, comes from the
/// environment's runtime loaders, as in PHP.
#[derive(Debug, Default)]
#[expect(
    clippy::disallowed_types,
    reason = "the environment's parsers share the tag parser, which counts the components of each line"
)]
pub struct ComponentExtension {
    component: Rc<ComponentTokenParser>,
}

#[expect(
    clippy::disallowed_types,
    reason = "twig's Extension gives its token parsers as Rc, as PHP shares them"
)]
impl Extension for ComponentExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        vec![self.component.clone(), Rc::new(PropsTokenParser)]
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        match node.attr_bytes("class").as_deref() {
            Some(class) if class == component_node::CLASS.as_bytes() => {
                component_node::compile(compiler, node)
            }
            Some(class) if class == props_node::CLASS.as_bytes() => {
                props_node::compile(compiler, node)
            }
            _ => Err(Error::logic(format!(
                "The extension \"{EXTENSION}\" does not compile this node."
            ))),
        }
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
