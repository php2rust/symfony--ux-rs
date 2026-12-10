//! Port of `Symfony\UX\LiveComponent\Metadata\LiveComponentMetadataFactory`:
//! the live props of a component class, read from its `#[LiveProp]`
//! attributes, with their types.
//!
//! php-value's class model has no attributes, so a component class's
//! `#[LiveProp]`s are declared with [`register_live_component_class`]:
//! its reflection model and the attribute of each property it declares.
//! The parents' properties come from their own declarations.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Metadata/LiveComponentMetadataFactory.php

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{LazyLock, Mutex};

use php_value::Thrown;
use php_value::reflection::{ClassInfo, PropertyInfo, Type as ReflectionType};
use symfony_property_info::{Context, PropertyTypeExtractor};
use symfony_type_info::reflection::Subject;
use symfony_type_info::type_resolver::{TypeResolver, TypeResolverInterface};
use symfony_type_info::{Exception, Type};
use symfony_ux_twig_component::component_factory::ComponentFactory;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

use super::live_component_metadata::LiveComponentMetadata;
use super::live_prop_metadata::LivePropMetadata;
use crate::attribute::live_prop::LiveProp;

/// A class with `#[LiveProp]` properties: its reflection model and the
/// attribute of each property it declares, in declaration order.
#[derive(Debug, Clone)]
pub struct LiveComponentClass {
    /// What `ReflectionClass` sees.
    pub info: ClassInfo,
    /// `#[LiveProp]` of the properties the class declares.
    pub live_props: Vec<(String, LiveProp)>,
}

impl LiveComponentClass {
    /// A class without live props.
    #[must_use]
    pub const fn new(info: ClassInfo) -> Self {
        Self {
            info,
            live_props: Vec::new(),
        }
    }

    /// `#[LiveProp(...)]` on the property `name`.
    #[must_use]
    pub fn live_prop(mut self, name: &str, live_prop: LiveProp) -> Self {
        self.live_props.push((name.to_owned(), live_prop));
        self
    }
}

/// The declared classes, by lowercased name.
static CLASSES: LazyLock<Mutex<BTreeMap<String, LiveComponentClass>>> =
    LazyLock::new(Mutex::default);

/// Declares a class with its `#[LiveProp]`s, as PHP's reflection finds
/// it.
pub fn register_live_component_class(class: LiveComponentClass) {
    // a poisoned registry stays as a failed registration left it
    if let Ok(mut classes) = CLASSES.lock() {
        classes.insert(class.info.name.to_ascii_lowercase(), class);
    }
}

/// The declared class `name`.
#[must_use]
pub fn live_component_class(name: &str) -> Option<LiveComponentClass> {
    CLASSES
        .lock()
        .ok()
        .and_then(|classes| classes.get(&name.to_ascii_lowercase()).cloned())
}

/// What the factory throws.
#[derive(Debug)]
pub enum Error {
    /// `ComponentFactory::metadataFor()`'s error.
    Twig(twig::Error),
    /// A PHP exception (`LogicException`, `ReflectionException`, a type
    /// resolution error).
    Thrown(Thrown),
}

impl From<twig::Error> for Error {
    fn from(error: twig::Error) -> Self {
        Self::Twig(error)
    }
}

impl From<Thrown> for Error {
    fn from(error: Thrown) -> Self {
        Self::Thrown(error)
    }
}

/// The type-info error as a PHP exception.
fn thrown(error: &Exception) -> Thrown {
    Thrown::new(error.class().to_owned(), error.message(), 0)
}

/// `ComponentFactory::metadataFor()`, which the factory asks. A
/// `ComponentFactory` renders with Twig, so it (and this factory over
/// it) is bound to its thread.
pub trait ComponentMetadataProvider {
    /// `metadataFor($name)`.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` of an unknown component.
    fn metadata_for(&self, name: &[u8]) -> Result<ComponentMetadata, twig::Error>;
}

impl ComponentMetadataProvider for ComponentFactory {
    fn metadata_for(&self, name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        Self::metadata_for(self, name)
    }
}

/// `class LiveComponentMetadataFactory implements ResetInterface`.
pub struct LiveComponentMetadataFactory {
    component_factory: Box<dyn ComponentMetadataProvider>,
    property_type_extractor: Box<dyn PropertyTypeExtractor>,
    type_resolver: TypeResolver,
    /// `$liveComponentMetadata`, by component name.
    live_component_metadata: Mutex<HashMap<Vec<u8>, LiveComponentMetadata>>,
}

impl fmt::Debug for LiveComponentMetadataFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LiveComponentMetadataFactory")
    }
}

impl LiveComponentMetadataFactory {
    /// `new LiveComponentMetadataFactory($componentFactory,
    /// $propertyTypeExtractor, $typeResolver)`.
    #[must_use]
    pub fn new(
        component_factory: Box<dyn ComponentMetadataProvider>,
        property_type_extractor: Box<dyn PropertyTypeExtractor>,
        type_resolver: TypeResolver,
    ) -> Self {
        Self {
            component_factory,
            property_type_extractor,
            type_resolver,
            live_component_metadata: Mutex::default(),
        }
    }

    /// `getMetadata($name)`, kept for the next call.
    ///
    /// # Errors
    ///
    /// `metadataFor()`'s error, the `ReflectionException` of an
    /// undeclared class, and what `createPropMetadatas()` throws.
    pub fn get_metadata(&self, name: &[u8]) -> Result<LiveComponentMetadata, Error> {
        if let Some(metadata) = self
            .live_component_metadata
            .lock()
            .ok()
            .and_then(|cache| cache.get(name).cloned())
        {
            return Ok(metadata);
        }

        let component_metadata = self.component_factory.metadata_for(name)?;
        let class = component_metadata.class()?;
        let class = class.to_string_lossy();
        let Some(reflection_class) = live_component_class(&class) else {
            return Err(Error::Thrown(Thrown::new(
                "ReflectionException",
                format!("Class \"{class}\" does not exist"),
                -1,
            )));
        };
        let live_props_metadata = self.create_prop_metadatas(&reflection_class.info)?;

        let metadata = LiveComponentMetadata::new(component_metadata, live_props_metadata);
        if let Ok(mut cache) = self.live_component_metadata.lock() {
            cache.insert(name.to_vec(), metadata.clone());
        }
        Ok(metadata)
    }

    /// `createPropMetadatas($class)`: the properties of the class and its
    /// parents with a `#[LiveProp]`, each name once (the class's first).
    ///
    /// # Errors
    ///
    /// What `createLivePropMetadata()` throws.
    pub fn create_prop_metadatas(
        &self,
        class: &ClassInfo,
    ) -> Result<Vec<LivePropMetadata>, Thrown> {
        let mut metadatas: Vec<LivePropMetadata> = Vec::new();
        for property in properties_for(class) {
            let Some(live_prop) = attribute(&property) else {
                continue;
            };
            if metadatas.iter().any(|m| m.get_name() == property.name) {
                // property name was already used
                continue;
            }

            let declaring_class_name = property.class.clone();
            metadatas.push(self.create_live_prop_metadata(
                &declaring_class_name,
                &property,
                live_prop,
            )?);
        }

        Ok(metadatas)
    }

    /// `createLivePropMetadata($className, $propertyName, $property,
    /// $liveProp)`: the property-info type when it is a collection, else
    /// the declared type, else the type resolver's (`mixed` when it has
    /// none).
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` for a union or intersection type, and
    /// what the type extraction or resolution throws.
    pub fn create_live_prop_metadata(
        &self,
        class_name: &str,
        property: &PropertyInfo,
        live_prop: LiveProp,
    ) -> Result<LivePropMetadata, Thrown> {
        let reflection_type = property.ty.as_ref();
        if reflection_type.is_some_and(is_union_or_intersection) {
            return Err(Thrown::new(
                "LogicException",
                format!(
                    "Union or intersection types are not supported for LiveProps. You may want to change the type of property \"{}\" in \"{}\".",
                    property.name, property.class
                ),
                0,
            ));
        }

        let info_type = self
            .property_type_extractor
            .get_type(class_name, &property.name, &Context::default())
            .map_err(|e| thrown(&e))?;
        let ty = match (info_type, reflection_type) {
            // If it's an "advanced" type (like CollectionType), let's use
            // the PropertyTypeExtractor to get the Type
            (Some(info_type), _)
                if info_type.is_satisfied_by(&|t| matches!(t, Type::Collection(_))) =>
            {
                info_type
            }
            // Otherwise, we can use the TypeResolver to convert the
            // ReflectionType to a Type
            (_, Some(reflection_type)) => self
                .type_resolver
                .resolve(&Subject::Type(reflection_type), None)
                .map_err(|e| thrown(&e))?,
            (_, None) => match self
                .type_resolver
                .resolve(&Subject::Property(property), None)
            {
                Ok(ty) => ty,
                // If no type is available, we default to mixed
                Err(Exception::Unsupported(_)) => mixed(),
                Err(e) => return Err(thrown(&e)),
            },
        };

        Ok(LivePropMetadata::new(&property.name, live_prop, Some(ty)))
    }

    /// `reset()`.
    pub fn reset(&self) {
        if let Ok(mut cache) = self.live_component_metadata.lock() {
            cache.clear();
        }
    }
}

/// `Type::mixed()`.
fn mixed() -> Type {
    // "mixed" is a builtin type
    Type::builtin_named("mixed").unwrap_or_else(|_| unreachable!("mixed is a builtin type"))
}

/// A `ReflectionUnionType` (two types or more besides `null`: `?T` and
/// `T|null` are a `ReflectionNamedType`) or a
/// `ReflectionIntersectionType`.
fn is_union_or_intersection(ty: &ReflectionType) -> bool {
    match ty {
        ReflectionType::Named(_) => false,
        ReflectionType::Intersection(_) => true,
        ReflectionType::Union(types) => {
            types
                .iter()
                .filter(|t| !matches!(t, ReflectionType::Named(n) if n == "null"))
                .count()
                > 1
        }
    }
}

/// `$property->getAttributes(LiveProp::class)[0]`: the attribute its
/// declaring class gives it.
fn attribute(property: &PropertyInfo) -> Option<LiveProp> {
    live_component_class(&property.class).and_then(|class| {
        class
            .live_props
            .into_iter()
            .find(|(name, _)| *name == property.name)
            .map(|(_, live_prop)| live_prop)
    })
}

/// `propertiesFor($class)`: `getProperties()` of the class, then of each
/// parent (a parent's private properties included).
fn properties_for(class: &ClassInfo) -> Vec<PropertyInfo> {
    let mut properties: Vec<PropertyInfo> = class
        .properties
        .iter()
        .map(|property| declared(property, &class.name))
        .collect();
    for parent in &class.parents {
        match live_component_class(parent) {
            Some(parent) => properties.extend(
                parent
                    .info
                    .properties
                    .iter()
                    .map(|property| declared(property, &parent.info.name)),
            ),
            None => properties.extend(
                class
                    .parent_private_properties
                    .iter()
                    .filter(|property| property.class.eq_ignore_ascii_case(parent))
                    .cloned(),
            ),
        }
    }
    properties
}

/// A property with its declaring class (the class that lists it, when
/// the model leaves it empty).
fn declared(property: &PropertyInfo, class: &str) -> PropertyInfo {
    let mut property = property.clone();
    if property.class.is_empty() {
        class.clone_into(&mut property.class);
    }
    property
}
