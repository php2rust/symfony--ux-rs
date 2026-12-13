//! Ports of the test kernel's serializer normalizers
//! (`tests/Fixtures/Serializer`): `MoneyNormalizer` and
//! `Entity2Normalizer`, with the constructors the kernel's container
//! calls.
//!
//! Upstream: symfony/ux-live-component tests/Fixtures/Serializer/MoneyNormalizer.php
//! Upstream: symfony/ux-live-component tests/Fixtures/Serializer/Entity2Normalizer.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]
#![expect(
    clippy::disallowed_types,
    reason = "a service is shared by the container and the serializer (Arc)"
)]

use std::fmt;
use std::sync::Arc;

use doctrine_bundle::services::registry::registry_of;
use php_value::reflection::PropertyStore;
use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Value};
use php2rust_doctrine_persistence::ManagerRegistry;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_serializer::dependency_injection::service_objects::ComponentObject;
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Context, Error, Result, SerializerComponent};
use symfony_type_info::class_table;

/// `MoneyNormalizer::class`.
pub const MONEY_NORMALIZER: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Serializer\\MoneyNormalizer";
/// `Entity2Normalizer::class`.
pub const ENTITY2_NORMALIZER: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Serializer\\Entity2Normalizer";
/// `Money::class`.
pub const MONEY: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Money";
/// `Entity2::class`.
pub const ENTITY2: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\Entity2";

/// `$object->$name`.
fn property(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|o| o.properties().get(&Key::from(name)).cloned())
        .unwrap_or_default()
}

/// `(string) $value`.
fn string(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_default()
}

/// `$data instanceof $class`.
fn is_a(data: &Value, class: &str) -> bool {
    data.as_object()
        .is_some_and(|o| o.class().eq_ignore_ascii_case(class) || o.instance_of(class))
}

/// An object of a fixture class: its declared properties.
struct Plain {
    info: php_value::reflection::ClassInfo,
    store: PropertyStore,
}

impl fmt::Debug for Plain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Plain")
            .field("class", &self.info.name)
            .finish_non_exhaustive()
    }
}

impl PhpObject for Plain {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&php_value::reflection::ClassInfo> {
        Some(&self.info)
    }
}

/// `new Money($amount, $currency)`.
fn new_money(amount: &[u8], currency: &[u8]) -> Result<Object> {
    let info = class_table::get(MONEY)
        .map(|entry| entry.info.clone())
        .ok_or_else(|| Error::logic(format!("Class \"{MONEY}\" not found")))?;
    // `int $amount` from a string (coercive typing mode).
    let amount = std::str::from_utf8(amount)
        .ok()
        .and_then(|a| a.trim().parse::<i64>().ok())
        .ok_or_else(|| {
            Error::php(php_value::Thrown::new(
                "TypeError",
                format!(
                    "{MONEY}::__construct(): Argument #1 ($amount) must be of type int, string given"
                ),
                0,
            ))
        })?;
    let store = PropertyStore::new(&info);
    store.set("amount", Value::Int(amount));
    store.set(
        "currency",
        Value::String(PhpString::from(currency.to_vec())),
    );
    Ok(new_object(Plain { info, store }))
}

/// `final class MoneyNormalizer implements NormalizerInterface,
/// DenormalizerInterface`.
#[derive(Debug, Default)]
pub struct MoneyNormalizer;

impl SupportedTypesInterface for MoneyNormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![(MONEY.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for MoneyNormalizer {
    fn normalize(&self, data: &Value, _: Option<&str>, _: &Context) -> Result<Value> {
        let mut out = string(&property(data, "amount"));
        out.push(b'|');
        out.extend(string(&property(data, "currency")));
        Ok(Value::String(PhpString::from(out)))
    }

    fn supports_normalization(&self, data: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        Ok(is_a(data, MONEY))
    }
}

impl DenormalizerInterface for MoneyNormalizer {
    fn denormalize(&self, data: Value, _: &str, _: Option<&str>, _: &Context) -> Result<Value> {
        let data = string(&data);
        let mut parts = data.split(|b| *b == b'|');
        let amount = parts.next().unwrap_or_default();
        let currency = parts.next().unwrap_or_default();
        Ok(Value::Object(new_money(amount, currency)?))
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(ty == MONEY)
    }
}

impl SerializerComponent for MoneyNormalizer {
    fn debug_type(&self) -> String {
        MONEY_NORMALIZER.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

/// `final class Entity2Normalizer implements NormalizerInterface,
/// DenormalizerInterface`.
pub struct Entity2Normalizer {
    doctrine: Arc<dyn ManagerRegistry>,
}

impl fmt::Debug for Entity2Normalizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entity2Normalizer").finish_non_exhaustive()
    }
}

impl SupportedTypesInterface for Entity2Normalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![(ENTITY2.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for Entity2Normalizer {
    fn normalize(&self, data: &Value, _: Option<&str>, _: &Context) -> Result<Value> {
        let mut out = b"entity2:".to_vec();
        out.extend(string(&property(data, "id")));
        Ok(Value::String(PhpString::from(out)))
    }

    fn supports_normalization(&self, data: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        Ok(is_a(data, ENTITY2))
    }
}

impl DenormalizerInterface for Entity2Normalizer {
    fn denormalize(&self, data: Value, _: &str, _: Option<&str>, _: &Context) -> Result<Value> {
        // [, $id] = explode(':', $data);
        let data = string(&data);
        let id = data.split(|b| *b == b':').nth(1).unwrap_or_default();
        let repository = self
            .doctrine
            .get_repository(ENTITY2, None)
            .map_err(Error::php)?;
        let found = repository
            .find(&Value::String(PhpString::from(id.to_vec())))
            .map_err(Error::php)?;
        Ok(found.map_or(Value::Null, Value::Object))
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(ty == ENTITY2)
    }
}

impl SerializerComponent for Entity2Normalizer {
    fn debug_type(&self) -> String {
        ENTITY2_NORMALIZER.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> symfony_dependency_injection::Result<Value>
    + Send
    + Sync
    + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// The constructors of the normalizers.
pub fn register(registry: &mut ClassRegistry) {
    add(registry, MONEY_NORMALIZER, |_| {
        Ok(ComponentObject::value(Arc::new(MoneyNormalizer)))
    });
    add(registry, ENTITY2_NORMALIZER, |arguments| {
        let doctrine = arguments
            .get(&Key::Int(0))
            .or_else(|| arguments.get(&Key::from("doctrine")))
            .and_then(registry_of)
            .ok_or_else(|| {
                DiError::new(
                    ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{ENTITY2_NORMALIZER}::__construct(): Argument #1 ($doctrine) must be of type Doctrine\\Persistence\\ManagerRegistry"
                    ),
                )
            })?;
        Ok(ComponentObject::value(Arc::new(Entity2Normalizer {
            doctrine,
        })))
    });
}
