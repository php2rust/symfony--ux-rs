//! Port of `Symfony\UX\Notify\DependencyInjection\Configuration`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-notify src/DependencyInjection/Configuration.php

use php_value::Value;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::{ConfigurationInterface, Error};

/// `Configuration::class`.
pub const CLASS: &str = "Symfony\\UX\\Notify\\DependencyInjection\\Configuration";

/// `final class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration;

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("notify")?;
        let root_node = tree_builder.get_root_node();
        root_node
            .children()
            .scalar_node("mercure_hub")?
            .info("Mercube hub service id")
            .default_value(Value::from("mercure.hub.default"))?
            .end()
            .end();

        Ok(tree_builder)
    }
}
