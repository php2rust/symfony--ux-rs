//! Port of `Symfony\UX\Css\DependencyInjection\Compiler\TemplateIteratorPass`
//! (internal): gives the stylesheet dumper a template iterator that lists
//! the templates again each time it is asked.
//!
//! Upstream: symfony/ux-css src/DependencyInjection/Compiler/TemplateIteratorPass.php

use php_value::Value;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\DependencyInjection\\Compiler\\TemplateIteratorPass";

/// `TemplateIteratorPass`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TemplateIteratorPass;

impl CompilerPassInterface for TemplateIteratorPass {
    fn class(&self) -> &str {
        CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("twig.template_iterator")
            || !container.has_definition("ux_css.stylesheet_dumper")
        {
            return Ok(());
        }

        // Twig's iterator keeps the list it found first, which a
        // long-running process cannot trust
        let iterator = container
            .get_definition("twig.template_iterator")?
            .clone_object();
        iterator.set_shared(false);
        container.set_definition(".ux_css.template_iterator", iterator)?;

        let reference = Value::from(Reference::new(".ux_css.template_iterator"));
        let templates = ServiceClosureArgument::new(reference).to_value();
        container
            .get_definition("ux_css.stylesheet_dumper")?
            .replace_argument(3, templates)?;
        Ok(())
    }
}
