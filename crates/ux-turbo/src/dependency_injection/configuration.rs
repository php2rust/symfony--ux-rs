//! Port of `Symfony\UX\Turbo\DependencyInjection\Configuration`.
//!
//! PHP enables the Doctrine ORM integration by default when `DoctrineBundle`
//! and the ORM are installed (`class_exists(DoctrineBundle::class) &&
//! interface_exists(EntityManagerInterface::class)`): here the
//! `doctrine_installed` flag says so.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/DependencyInjection/Configuration.php

use php_value::{Value, php_array};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::{ConfigurationInterface, Error};

pub use crate::classes::CONFIGURATION as CLASS;

/// `final class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration {
    /// Whether `DoctrineBundle` and the ORM are installed.
    pub doctrine_installed: bool,
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("turbo")?;
        let root_node = tree_builder.get_root_node();
        let children = root_node.children();
        let broadcast = children
            .array_node("broadcast", None)?
            .can_be_disabled(None)?
            .children();
        broadcast
            .array_node("entity_template_prefixes", None)?
            .fix_xml_config("entity_template_prefix", None)
            .default_value(Value::Array(php_array!["App\\Entity\\" => "broadcast/"]))?
            .scalar_prototype()?
            .end()
            .end();
        let doctrine_orm = broadcast
            .array_node("doctrine_orm", None)?
            .info("Enable the Doctrine ORM integration");
        if self.doctrine_installed {
            doctrine_orm.can_be_disabled(None)?;
        } else {
            doctrine_orm.can_be_enabled(None)?;
        }
        doctrine_orm.end();
        broadcast.end().end();
        children
            .scalar_node("default_transport")?
            .default_value(Value::from("default"))?
            .end();
        children
            .array_node("mercure", None)?
            .add_defaults_if_not_set()
            .children()
            .boolean_node("ignore_cookie_domain_errors")?
            .info("Render nothing and log a warning, instead of failing, when the authorization cookie of a private stream source cannot be created because the page is served on another domain than the hub")
            .default_false()?
            .end()
            .end()
            .end();
        children.end();

        Ok(tree_builder)
    }
}
