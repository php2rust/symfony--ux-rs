//! Port of `Symfony\UX\Translator\DependencyInjection\Configuration`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/DependencyInjection/Configuration.php

use php_value::numeric::is_numeric;
use php_value::{Key, PhpArray, Value};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::definition::exception::Class;
use symfony_config::{ConfigurationInterface, Error};

/// `Configuration::class`.
pub const CLASS: &str = "Symfony\\UX\\Translator\\DependencyInjection\\Configuration";

/// `class Configuration implements ConfigurationInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Configuration;

/// `\is_array($v) && is_numeric(key($v))`: an array whose first key is
/// numeric.
fn first_key_is_numeric(value: &Value) -> bool {
    value
        .as_array()
        .and_then(PhpArray::first)
        .is_some_and(|(key, _)| match key {
            Key::Int(_) => true,
            Key::Str(string) => is_numeric(string.as_bytes()),
        })
}

/// The `validate()->always()` closure of `domains`: the elements without
/// their `!`, and the type they make.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the node builder's closure takes the value"
)]
fn validate_domains(value: Value) -> Result<Value, Error> {
    let mixed = || {
        Error::new(
            Class::InvalidConfiguration,
            "You cannot mix included and excluded domains.",
        )
    };
    let array = value.as_array().cloned().unwrap_or_default();
    let mut is_exclusive = array
        .get(&Key::from("type"))
        .filter(|v| !v.is_null())
        .map(|v| {
            v.to_php_string()
                .is_some_and(|s| s.as_bytes() == b"exclusive")
        });
    let mut elements: Vec<Value> = Vec::new();
    let listed = array
        .get(&Key::from("elements"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for domain in listed.values() {
        let domain = domain.to_php_string().unwrap_or_default();
        let domain = domain.as_bytes();
        if let Some(excluded) = domain.strip_prefix(b"!") {
            if is_exclusive == Some(false) {
                return Err(mixed());
            }
            is_exclusive = Some(true);
            elements.push(Value::string(excluded));
        } else {
            if is_exclusive == Some(true) {
                return Err(mixed());
            }
            is_exclusive = Some(false);
            elements.push(Value::string(domain));
        }
    }

    if elements.is_empty() {
        return Ok(Value::Null);
    }

    // array_unique() keeps the first key of each value.
    let mut unique = PhpArray::new();
    let mut seen: Vec<&Value> = Vec::new();
    for (index, element) in elements.iter().enumerate() {
        if !seen.iter().any(|s| s.identical(element)) {
            seen.push(element);
            unique.insert(
                Key::Int(i64::try_from(index).unwrap_or(i64::MAX)),
                element.clone(),
            );
        }
    }

    let mut result = PhpArray::new();
    result.insert(
        "type",
        Value::from(if is_exclusive == Some(true) {
            "exclusive"
        } else {
            "inclusive"
        }),
    );
    result.insert("elements", Value::Array(unique));
    Ok(Value::Array(result))
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::new("ux_translator")?;
        let root_node = tree_builder.get_root_node();
        root_node
            .children()
            .scalar_node("dump_directory")?
            .info("The directory where translations and TypeScript types are dumped.")
            .default_value(Value::from("%kernel.project_dir%/var/translations"))?
            .end()
            .boolean_node("dump_typescript")?
            .info("Control whether TypeScript types are dumped alongside translations. Disable this if you do not use TypeScript (e.g. in production when using AssetMapper).")
            .default_true()?
            .end()
            .array_node("domains", None)?
            .info("List of domains to include/exclude from the generated translations. Prefix with a `!` to exclude a domain.")
            .children()
            .scalar_node("type")?
            .validate()
            .if_not_in_array(vec![Value::from("inclusive"), Value::from("exclusive")])
            .then_invalid("The type of domains has to be inclusive or exclusive")
            .end()?
            .end()
            .array_node("elements", None)?
            .scalar_prototype()?
            .end()
            .end()
            .end()
            .can_be_unset(true)
            .before_normalization()
            .if_string()
            .then(|v| {
                let mut elements = PhpArray::new();
                elements.insert("elements", Value::Array(PhpArray::list([v])));
                Ok(Value::Array(elements))
            })
            .end()?
            .before_normalization()
            .if_true_with(first_key_is_numeric)
            .then(|v| {
                let mut elements = PhpArray::new();
                elements.insert("elements", v);
                Ok(Value::Array(elements))
            })
            .end()?
            .validate()
            .always_then(validate_domains)
            .end()?
            .end()
            .array_node("keys_patterns", None)?
            .info("List of translation key patterns to include/exclude from the generated translations. Prefix with a `!` to exclude a pattern. Supports wildcards (e.g., `app.*`, `*.label`).")
            .scalar_prototype()?
            .end()
            .before_normalization()
            .if_string()
            .then(|v| Ok(Value::Array(PhpArray::list([v]))))
            .end()?
            .end()
            .end();

        Ok(tree_builder)
    }
}
