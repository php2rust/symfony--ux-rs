//! Port of `Symfony\UX\TwigComponent\ComponentProperties`: the variables
//! a component gives its template (its public properties when asked,
//! and the members marked `#[ExposeInTemplate]`).
//!
//! PHP reads the attributes with reflection; here they come from the
//! [`ComponentClass`] of each class. The class metadata keeps PHP's
//! array shape, so the cache pool holds the same value. Only its `direct`
//! key is not there: PHP reads the properties that have it without the
//! property accessor, to save time, and gets the same value.
//!
//! Upstream: symfony/ux-twig-component src/ComponentProperties.php

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use php_value::reflection::{ParameterKind, engine};
use php_value::{Key, Object, PhpArray, PhpString, Value};
use psr_cache::CacheItemInterface;
use symfony_cache::AdapterInterface;
use symfony_property_access::{PathArg, PropertyAccessorInterface};
use twig::Error;

use crate::attribute::ComponentClass;

/// `CACHE_KEY`.
const CACHE_KEY: &[u8] = b"ux.twig_component.component_properties";

/// `ComponentProperties`.
pub struct ComponentProperties {
    property_accessor: Box<dyn PropertyAccessorInterface>,
    cache: Option<Box<dyn AdapterInterface>>,
    /// The component classes, for `loadClassMetadata()`.
    classes: HashMap<String, ComponentClass>,
    /// `$classMetadata`: class to `['properties' => ..., 'methods' =>
    /// ...]`, or `null` until it is loaded.
    class_metadata: Mutex<PhpArray>,
}

fn poisoned() -> Error {
    Error::exception("Error", "The ComponentProperties state is not available")
}

/// `$array[$key]`, as an array.
fn array_at<'a>(array: &'a PhpArray, key: &str) -> Option<&'a PhpArray> {
    match array.get(&Key::from(key)) {
        Some(Value::Array(a)) => Some(a),
        _ => None,
    }
}

/// `$array[$key] ?? null`, as a string.
fn string_at(array: &PhpArray, key: &str) -> Option<String> {
    match array.get(&Key::from(key)) {
        Some(Value::String(s)) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        _ => None,
    }
}

/// `$array[$key] ?? false`, truthy.
fn flag_at(array: &PhpArray, key: &str) -> bool {
    array.get(&Key::from(key)).is_some_and(Value::is_truthy)
}

/// `[...$properties, ...$value]`.
fn spread(properties: &mut PhpArray, value: &Value) -> Result<(), Error> {
    let Value::Array(value) = value else {
        return Err(Error::exception(
            "Error",
            format!(
                "Only arrays and Traversables can be unpacked, {} given",
                value.debug_type()
            ),
        ));
    };
    for (key, item) in value.iter() {
        match key {
            Key::Int(_) => {
                let _ = properties.push(item.clone());
            }
            Key::Str(_) => properties.insert(key.clone(), item.clone()),
        }
    }
    Ok(())
}

/// `lcfirst($text)`.
fn lcfirst(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_lowercase().to_string() + chars.as_str()
    })
}

impl ComponentProperties {
    /// `new ComponentProperties($propertyAccessor, $classMetadata,
    /// $cache)`: the metadata in the cache, completed with
    /// `class_metadata`.
    ///
    /// # Errors
    ///
    /// The cache's errors.
    pub fn new(
        property_accessor: Box<dyn PropertyAccessorInterface>,
        classes: Vec<ComponentClass>,
        class_metadata: &PhpArray,
        cache: Option<Box<dyn AdapterInterface>>,
    ) -> Result<Self, Error> {
        let mut metadata = PhpArray::new();
        if let Some(cache) = &cache {
            let item = cache
                .get_item(CACHE_KEY)
                .map_err(|e| Error::exception("Exception", e.to_string()))?;
            if item.is_hit()
                && let Value::Array(cached) = item.get()
            {
                metadata = cached;
            }
        }
        for (class, value) in class_metadata.iter() {
            if !metadata.contains_key(class) {
                metadata.insert(class.clone(), value.clone());
            }
        }

        Ok(Self {
            property_accessor,
            cache,
            classes: classes
                .into_iter()
                .map(|class| (class.info.name.clone(), class))
                .collect(),
            class_metadata: Mutex::new(metadata),
        })
    }

    fn metadata(&self) -> Result<MutexGuard<'_, PhpArray>, Error> {
        self.class_metadata.lock().map_err(|_| poisoned())
    }

    /// `$this->classMetadata[$class] ??= $this->loadClassMetadata($class)`.
    fn class_metadata_for(&self, class: &str) -> Result<PhpArray, Error> {
        if let Some(Value::Array(metadata)) = self.metadata()?.get(&Key::from(class)) {
            return Ok(metadata.clone());
        }
        let metadata = self.load_class_metadata(class)?;
        self.metadata()?
            .insert(Key::from(class), Value::Array(metadata.clone()));
        Ok(metadata)
    }

    /// `getProperties($component, $publicProps)`.
    ///
    /// # Errors
    ///
    /// What the getters and the property accessor throw, and the
    /// `LogicException` of an exposed method with required parameters.
    pub fn get_properties(
        &self,
        component: &Object,
        public_props: bool,
    ) -> Result<PhpArray, Error> {
        let metadata = self.class_metadata_for(component.class())?;

        // get_object_vars($component) from outside the class: the names of the other properties are mangled
        let mut properties: PhpArray = if public_props {
            component
                .properties()
                .iter()
                .filter(|(name, _)| !name.bytes().starts_with(b"\0"))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect()
        } else {
            PhpArray::new()
        };

        let empty = PhpArray::new();
        for (property_name, property) in array_at(&metadata, "properties").unwrap_or(&empty).iter()
        {
            let Value::Array(property) = property else {
                continue;
            };
            let property_name = property_name.bytes();
            let value = if let Some(getter) = string_at(property, "getter") {
                engine::call(component, &getter, &[])?
            } else {
                let path = String::from_utf8_lossy(&property_name).into_owned();
                self.property_accessor
                    .get_value(&Value::Object(component.clone()), PathArg::String(&path))
                    .map_err(|e| Error::from(e.to_thrown()))?
            };
            if flag_at(property, "destruct") {
                spread(&mut properties, &value)?;
            } else {
                let name = property
                    .get(&Key::from("name"))
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                properties.insert(Key::from(name), value);
            }
        }

        for (method_name, method) in array_at(&metadata, "methods").unwrap_or(&empty).iter() {
            let Value::Array(method) = method else {
                continue;
            };
            let method_name = String::from_utf8_lossy(&method_name.bytes()).into_owned();
            let value = engine::call(component, &method_name, &[])?;
            if flag_at(method, "destruct") {
                spread(&mut properties, &value)?;
            } else {
                let name = method
                    .get(&Key::from("name"))
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                properties.insert(Key::from(name), value);
            }
        }

        Ok(properties)
    }

    /// `warmup()`: loads the metadata of every class again and saves it in
    /// the cache.
    ///
    /// # Errors
    ///
    /// `loadClassMetadata()`'s errors and the cache's.
    pub fn warmup(&self) -> Result<(), Error> {
        let Some(cache) = &self.cache else {
            return Ok(());
        };

        let classes: Vec<Key> = self.metadata()?.keys().cloned().collect();
        for class in classes {
            let metadata = self.load_class_metadata(&String::from_utf8_lossy(&class.bytes()))?;
            self.metadata()?.insert(class, Value::Array(metadata));
        }

        let mut item = cache
            .get_item(CACHE_KEY)
            .map_err(|e| Error::exception("Exception", e.to_string()))?;
        item.set(Value::Array(self.metadata()?.clone()));
        cache.save(&item);

        Ok(())
    }

    /// `loadClassMetadata($class)`.
    fn load_class_metadata(&self, class: &str) -> Result<PhpArray, Error> {
        let component_class = self.classes.get(class).ok_or_else(|| {
            Error::exception(
                "ReflectionException",
                format!("Class \"{class}\" does not exist"),
            )
        })?;

        let mut properties = PhpArray::new();
        for (property, attribute) in &component_class.exposed_properties {
            if properties.contains_key(&Key::from(property.as_str())) {
                // Already processed from a more-derived class; skip.
                continue;
            }
            let mut entry = PhpArray::new();
            if attribute.destruct {
                entry.insert(
                    "getter",
                    attribute.getter.as_ref().map_or(Value::Null, |getter| {
                        Value::from(getter.trim_end_matches(['(', ')']))
                    }),
                );
                entry.insert("destruct", Value::Bool(true));
            } else {
                entry.insert(
                    "name",
                    Value::from(attribute.name.as_deref().unwrap_or(property)),
                );
                entry.insert(
                    "getter",
                    attribute.getter.as_ref().map_or(Value::Null, |getter| {
                        Value::from(getter.trim_end_matches(['(', ')']))
                    }),
                );
            }
            properties.insert(Key::from(property.as_str()), Value::Array(entry));
        }

        let mut methods = PhpArray::new();
        for (method, attribute) in &component_class.exposed_methods {
            let info = component_class
                .info
                .methods
                .iter()
                .find(|m| m.name.eq_ignore_ascii_case(method));
            if info.is_some_and(|m| {
                m.parameters
                    .iter()
                    .any(|p| p.kind == ParameterKind::Required)
            }) {
                return Err(Error::exception(
                    "LogicException",
                    format!(
                        "Cannot use \"Symfony\\UX\\TwigComponent\\Attribute\\ExposeInTemplate\" on methods with required parameters ({class}::{method})."
                    ),
                ));
            }
            let mut entry = PhpArray::new();
            if attribute.destruct {
                entry.insert("destruct", Value::Bool(true));
            } else {
                let name = attribute.name.clone().unwrap_or_else(|| {
                    method
                        .strip_prefix("get")
                        .map_or_else(|| method.clone(), lcfirst)
                });
                entry.insert("name", Value::String(PhpString::from(name)));
            }
            methods.insert(Key::from(method.as_str()), Value::Array(entry));
        }

        let mut metadata = PhpArray::new();
        metadata.insert("properties", Value::Array(properties));
        metadata.insert("methods", Value::Array(methods));
        Ok(metadata)
    }
}
