//! Port of `Symfony\UX\TwigComponent\ComponentMetadata`: the
//! configuration of one component (its name, template, class, service
//! and mount hooks), as the bundle's compiler pass writes it.
//!
//! Upstream: symfony/ux-twig-component src/ComponentMetadata.php

use php_value::{Key, PhpArray, PhpString, Value};
use twig::Error;

/// `ComponentMetadata`.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentMetadata {
    config: PhpArray,
}

/// `$this->config[$key] ?? null`.
fn entry<'a>(config: &'a PhpArray, key: &str) -> Option<&'a Value> {
    config.get(&Key::from(key)).filter(|v| !v.is_null())
}

/// A `string` return value: a string entry, or PHP's `TypeError`.
fn string(config: &PhpArray, key: &str, method: &str) -> Result<PhpString, Error> {
    match config.get(&Key::from(key)) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(value @ (Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
            Ok(value.to_php_string().unwrap_or_default())
        }
        other => Err(Error::exception(
            "TypeError",
            format!(
                "Symfony\\UX\\TwigComponent\\ComponentMetadata::{method}(): Return value must be of type string, {} returned",
                other.map_or_else(|| "null".to_owned(), Value::debug_type)
            ),
        )),
    }
}

/// A list of method names (`pre_mount`, `mount`, `post_mount`).
fn names(config: &PhpArray, key: &str) -> Vec<String> {
    match entry(config, key) {
        Some(Value::Array(list)) => list
            .values()
            .filter_map(Value::to_php_string)
            .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
            .collect(),
        _ => Vec::new(),
    }
}

impl ComponentMetadata {
    /// `new ComponentMetadata($config)`.
    #[must_use]
    pub const fn new(config: PhpArray) -> Self {
        Self { config }
    }

    /// `getName()`: `config['key']`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the key is missing.
    pub fn name(&self) -> Result<PhpString, Error> {
        string(&self.config, "key", "getName")
    }

    /// `getTemplate()`: the component's Twig template.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the key is missing.
    pub fn template(&self) -> Result<PhpString, Error> {
        string(&self.config, "template", "getTemplate")
    }

    /// `getTemplateFromMethod()`: the method name to fetch the template
    /// dynamically.
    #[must_use]
    pub fn template_from_method(&self) -> Option<PhpString> {
        entry(&self.config, "template_from_method").and_then(Value::to_php_string)
    }

    /// `getClass()`: the component's class.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the key is missing.
    pub fn class(&self) -> Result<PhpString, Error> {
        string(&self.config, "class", "getClass")
    }

    /// `getServiceId()`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` when the key is missing.
    pub fn service_id(&self) -> Result<PhpString, Error> {
        string(&self.config, "service_id", "getServiceId")
    }

    /// `isPublicPropsExposed()`.
    #[must_use]
    pub fn is_public_props_exposed(&self) -> bool {
        entry(&self.config, "expose_public_props").is_some_and(Value::is_truthy)
    }

    /// `isAnonymous()`: no `service_id`.
    #[must_use]
    pub fn is_anonymous(&self) -> bool {
        entry(&self.config, "service_id").is_none()
    }

    /// `getAttributesVar()`: `attributes` by default.
    #[must_use]
    pub fn attributes_var(&self) -> PhpString {
        entry(&self.config, "attributes_var")
            .and_then(Value::to_php_string)
            .unwrap_or_else(|| PhpString::from("attributes"))
    }

    /// `getPreMounts()`.
    #[must_use]
    pub fn pre_mounts(&self) -> Vec<String> {
        names(&self.config, "pre_mount")
    }

    /// `getMounts()`.
    #[must_use]
    pub fn mounts(&self) -> Vec<String> {
        names(&self.config, "mount")
    }

    /// `getPostMounts()`.
    #[must_use]
    pub fn post_mounts(&self) -> Vec<String> {
        names(&self.config, "post_mount")
    }

    /// `getDirectWrites()` (internal): the public properties that can be
    /// assigned without the property accessor.
    #[must_use]
    pub fn direct_writes(&self) -> PhpArray {
        match entry(&self.config, "direct_writes") {
            Some(Value::Array(properties)) => properties.clone(),
            _ => PhpArray::new(),
        }
    }

    /// `getMountParameters()` (internal): the parameters of the `mount()`
    /// method, true when the parameter has a default value.
    #[must_use]
    pub fn mount_parameters(&self) -> Option<PhpArray> {
        match entry(&self.config, "mount_parameters") {
            Some(Value::Array(parameters)) => Some(parameters.clone()),
            _ => None,
        }
    }

    /// `get($key, $default)`.
    #[must_use]
    pub fn get(&self, key: &str, default: Value) -> Value {
        entry(&self.config, key).cloned().unwrap_or(default)
    }
}
