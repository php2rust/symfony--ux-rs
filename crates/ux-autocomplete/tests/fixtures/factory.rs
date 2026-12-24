//! The fixture factories (zenstruck/foundry `PersistentObjectFactory`
//! subclasses).
//!
//! foundry-rs's Faker has `name()` and `numberBetween()`, not the Lorem
//! provider: `word()`, `text()` and `paragraph()` give here a random word
//! or sentence of their own. No test reads those values (the tests that
//! search give the names they search for).
//!
//! Upstream: symfony/ux-autocomplete tests/Fixtures/Factory/CategoryFactory.php tests/Fixtures/Factory/CategoryTagFactory.php tests/Fixtures/Factory/IngredientFactory.php tests/Fixtures/Factory/ProductFactory.php tests/Fixtures/Factory/ProductTagFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "factory definitions are shared by the factories' clones (Arc)"
)]

use std::sync::Arc;

use foundry::factory::{
    Attributes, FACTORY, Factory, FactoryDefinition, FactoryKind, OBJECT_FACTORY,
    PERSISTENT_OBJECT_FACTORY,
};
use foundry::services::ServiceObject;
use php_value::{Object, PhpArray, Thrown, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_uid::Uuid;
use symfony_uid::value::{Uid, UidValue};

use super::entity::{CATEGORY, CATEGORY_TAG, INGREDIENT, PRODUCT, PRODUCT_TAG};

/// A fixture factory: its class, the class of its objects and its
/// `defaults()`.
struct FixtureFactory {
    factory_class: &'static str,
    class: &'static str,
    defaults: fn() -> Result<PhpArray, Thrown>,
}

impl FactoryDefinition for FixtureFactory {
    fn factory_class(&self) -> &str {
        self.factory_class
    }

    fn kind(&self) -> FactoryKind {
        FactoryKind::PersistentObject
    }

    fn class(&self) -> &str {
        self.class
    }

    fn defaults(&self) -> Result<Attributes, Thrown> {
        (self.defaults)().map(Attributes::Array)
    }
}

/// Words for [`word`] and [`text`].
const WORDS: &[&str] = &[
    "alpha", "bravo", "delta", "echo", "golf", "hotel", "india", "kilo", "lima", "mike", "oscar",
    "papa", "quebec", "romeo", "sierra", "tango", "victor", "whiskey", "yankee", "zulu",
];

/// `self::faker()->word()`.
fn word() -> Result<String, Thrown> {
    let faker = Factory::faker()?;
    let last = i64::try_from(WORDS.len() - 1).unwrap_or(0);
    let index = usize::try_from(faker.number_between(0, last)).unwrap_or(0);
    Ok(WORDS[index].to_owned())
}

/// `self::faker()->text()` and `paragraph()`: a sentence of 4 to 8
/// words.
fn text() -> Result<String, Thrown> {
    let faker = Factory::faker()?;
    let count = faker.number_between(4, 8);
    let mut words = Vec::new();
    for _ in 0..count {
        words.push(word()?);
    }
    let mut sentence = words.join(" ");
    if let Some(first) = sentence.get(..1) {
        sentence = format!("{}{}.", first.to_uppercase(), &sentence[1..]);
    }
    Ok(sentence)
}

/// `CategoryFactory`.
pub fn category_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Factory\\CategoryFactory",
        class: CATEGORY,
        defaults: || {
            let name = Factory::faker()?.name(None);
            Ok(php_array! {
                "name" => name.clone(),
                "code" => name.replace(' ', "_").to_lowercase(),
            })
        },
    })
}

/// `CategoryTagFactory`.
pub fn category_tag_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Factory\\CategoryTagFactory",
        class: CATEGORY_TAG,
        defaults: || Ok(php_array! { "name" => word()? }),
    })
}

/// `IngredientFactory`.
pub fn ingredient_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Factory\\IngredientFactory",
        class: INGREDIENT,
        defaults: || {
            Ok(php_array! {
                "id" => UidValue::value(Uid::Uuid(Uuid::v4())),
                "name" => text()?,
            })
        },
    })
}

/// `ProductFactory`.
pub fn product_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Factory\\ProductFactory",
        class: PRODUCT,
        defaults: || {
            let faker = Factory::faker()?;
            Ok(php_array! {
                "name" => text()?,
                "category" => Factory::new(category_factory(), Attributes::default())?
                    .value(),
                "price" => faker.number_between(1000, 9999),
                "description" => text()?,
            })
        },
    })
}

/// `ProductTagFactory`.
pub fn product_tag_factory() -> Arc<dyn FactoryDefinition> {
    Arc::new(FixtureFactory {
        factory_class: "Symfony\\UX\\Autocomplete\\Tests\\Fixtures\\Factory\\ProductTagFactory",
        class: PRODUCT_TAG,
        defaults: || Ok(php_array! { "name" => word()? }),
    })
}

/// The Rust constructors of the factories, which are services of the
/// kernel: Foundry's factory registry gives them to `Factory::new()`.
pub fn register_classes(registry: &mut ClassRegistry) {
    for factory in [
        category_factory(),
        category_tag_factory(),
        ingredient_factory(),
        product_factory(),
        product_tag_factory(),
    ] {
        let class = factory.factory_class().to_owned();
        let metadata = registry
            .class(&class)
            .map_or_else(|| ClassMetadata::class(&class), |c| (*c).clone())
            .with_constructor(move |_| {
                Ok(ServiceObject::value(
                    factory.factory_class(),
                    &[FACTORY, OBJECT_FACTORY, PERSISTENT_OBJECT_FACTORY],
                    Arc::clone(&factory),
                ))
            });
        registry.add_class(metadata);
    }
}

/// The result of a factory, or a panic with the error it threw.
fn created<T>(result: Result<T, Thrown>) -> T {
    result.unwrap_or_else(|e| panic!("{}: {}", e.class, e.message.to_string_lossy()))
}

/// `$factory::createOne($attributes)`.
pub fn create_one(factory: Arc<dyn FactoryDefinition>, attributes: PhpArray) -> Object {
    created(
        Factory::new(factory, Attributes::default())
            .and_then(|factory| factory.create_object(Attributes::Array(attributes))),
    )
}

/// `$factory::createMany($number, $attributes)`.
pub fn create_many(
    factory: Arc<dyn FactoryDefinition>,
    number: usize,
    attributes: PhpArray,
) -> Vec<Object> {
    created(Factory::create_many(
        factory,
        number,
        Attributes::Array(attributes),
    ))
    .iter()
    .map(|entity| entity.as_object().expect("an entity").clone())
    .collect()
}
