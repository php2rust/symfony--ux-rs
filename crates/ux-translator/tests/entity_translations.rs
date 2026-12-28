//! The classes of tests/Fixtures: `EntityMetadataRegistry`, the cache
//! warmer and the translation loader that use it, and
//! `UnreachableDatabaseLoader`.
//!
//! Upstream: symfony/ux-translator tests/Fixtures/EntityMetadataRegistry.php tests/Fixtures/EntityMetadataCacheWarmer.php
//! Upstream: symfony/ux-translator tests/Fixtures/EntityTranslationsLoader.php tests/Fixtures/UnreachableDatabaseLoader.php

#![expect(
    clippy::disallowed_types,
    reason = "a translation loader is shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, Thrown, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};
use symfony_translation::exception::Error;
use symfony_translation::loader::{LoaderInterface, LoaderObject};
use symfony_translation::message_catalogue::MessageCatalogue;

/// `EntityMetadataRegistry::class`.
pub const ENTITY_METADATA_REGISTRY: &str =
    "Symfony\\UX\\Translator\\Tests\\Fixtures\\EntityMetadataRegistry";
/// `EntityMetadataCacheWarmer::class`.
pub const ENTITY_METADATA_CACHE_WARMER: &str =
    "Symfony\\UX\\Translator\\Tests\\Fixtures\\EntityMetadataCacheWarmer";
/// `EntityTranslationsLoader::class`.
pub const ENTITY_TRANSLATIONS_LOADER: &str =
    "Symfony\\UX\\Translator\\Tests\\Fixtures\\EntityTranslationsLoader";
/// `UnreachableDatabaseLoader::class`.
pub const UNREACHABLE_DATABASE_LOADER: &str =
    "Symfony\\UX\\Translator\\Tests\\Fixtures\\UnreachableDatabaseLoader";
/// `LoaderInterface::class`.
const LOADER_INTERFACE: &str = "Symfony\\Component\\Translation\\Loader\\LoaderInterface";

/// `final class EntityMetadataRegistry`: whether the metadata is loaded.
#[derive(Debug, Default)]
struct EntityMetadataRegistry(AtomicBool);

impl PhpObject for EntityMetadataRegistry {
    fn class(&self) -> &str {
        ENTITY_METADATA_REGISTRY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The `EntityMetadataRegistry` that `object` is.
fn loaded(object: &Object) -> &AtomicBool {
    &object
        .downcast_ref::<EntityMetadataRegistry>()
        .expect("an EntityMetadataRegistry")
        .0
}

/// `final class EntityMetadataCacheWarmer`.
#[derive(Debug)]
struct EntityMetadataCacheWarmer(Object);

impl PhpObject for EntityMetadataCacheWarmer {
    fn class(&self) -> &str {
        ENTITY_METADATA_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            ENTITY_METADATA_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
        ]
        .contains(&class)
    }

    fn methods(&self) -> Vec<String> {
        ["isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "isoptional" => Some(Ok(Value::Bool(true))),
            "warmup" => Some(if loaded(&self.0).swap(true, Ordering::SeqCst) {
                Err(Thrown::new(
                    "LogicException",
                    "The entity metadata must be loaded by this cache warmer first.",
                    0,
                ))
            } else {
                Ok(Value::Array(PhpArray::new()))
            }),
            _ => None,
        }
    }
}

/// `final class EntityTranslationsLoader`.
struct EntityTranslationsLoader(Object);

impl LoaderInterface for EntityTranslationsLoader {
    fn load(
        &self,
        _resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        loaded(&self.0).store(true, Ordering::SeqCst);

        let mut messages = PhpArray::new();
        messages.insert(
            Key::from_bytes(domain),
            Value::Array(php_array!["entity.greeting" => "Hello"]),
        );
        Ok(MessageCatalogue::new(locale, messages))
    }
}

/// `final class UnreachableDatabaseLoader`.
struct UnreachableDatabaseLoader;

impl LoaderInterface for UnreachableDatabaseLoader {
    fn load(
        &self,
        _resource: &[u8],
        _locale: &[u8],
        _domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        Err(Error::from_thrown(&Thrown::new(
            "RuntimeException",
            "The database is not reachable.",
            0,
        )))
    }
}

/// `$registry`, the only argument of a constructor.
fn registry_argument(arguments: &PhpArray) -> Object {
    arguments
        .get(&Key::Int(0))
        .and_then(Value::as_object)
        .cloned()
        .expect("$registry")
}

/// Declares the classes.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::interface(LOADER_INTERFACE));
    registry.add_class(
        ClassMetadata::class(ENTITY_METADATA_REGISTRY)
            .with_constructor(|_| Ok(Value::Object(new_object(EntityMetadataRegistry::default())))),
    );
    registry.add_class(
        ClassMetadata::class(ENTITY_METADATA_CACHE_WARMER)
            .with_interfaces(&[CACHE_WARMER_INTERFACE])
            .with_constructor(|arguments| {
                Ok(Value::Object(new_object(EntityMetadataCacheWarmer(
                    registry_argument(arguments),
                ))))
            }),
    );
    registry.add_class(
        ClassMetadata::class(ENTITY_TRANSLATIONS_LOADER)
            .with_interfaces(&[LOADER_INTERFACE])
            .with_constructor(|arguments| {
                Ok(LoaderObject::value(
                    ENTITY_TRANSLATIONS_LOADER,
                    Arc::new(EntityTranslationsLoader(registry_argument(arguments))),
                ))
            }),
    );
    registry.add_class(
        ClassMetadata::class(UNREACHABLE_DATABASE_LOADER)
            .with_interfaces(&[LOADER_INTERFACE])
            .with_constructor(|_| {
                Ok(LoaderObject::value(
                    UNREACHABLE_DATABASE_LOADER,
                    Arc::new(UnreachableDatabaseLoader),
                ))
            }),
    );
}
