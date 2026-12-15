//! Port of `Symfony\UX\Cropperjs\DependencyInjection\Configuration`: the
//! `cropperjs` tree (`driver`, `driver_service`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-cropperjs src/DependencyInjection/Configuration.php

use php_value::Value;
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::{ConfigurationInterface, Error};

/// `Configuration::class`.
pub const CLASS: &str = "Symfony\\UX\\Cropperjs\\DependencyInjection\\Configuration";

/// `final class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration;

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("cropperjs")?;

        tree_builder
            .get_root_node()
            .children()
            .enum_node("driver")?
            .info("The Intervention Image driver used for server-side cropping.")
            .values(vec![
                Value::from("gd"),
                Value::from("imagick"),
                Value::from("vips"),
            ])?
            .default_value(Value::from("gd"))?
            .end()
            .scalar_node("driver_service")?
            .info("Service id of a custom Intervention\\Image\\Interfaces\\DriverInterface. When set, it takes precedence over \"driver\".")
            .default_null()?
            .end()
            .end();

        Ok(tree_builder)
    }
}
