//! Port of `Symfony\UX\LiveComponent\LiveComponentHydrator`.
//!
//! It turns a live component's props into the data sent to the frontend
//! (with its checksum), and that data and the frontend's updates back into
//! the component's props.
//!
//! Not ported yet: hydrating backed enums and `symfony/uid` values
//! (dehydrating backed enums is ported), dates of other classes than
//! `\DateTime` and `\DateTimeImmutable`, and
//! `useSerializerForHydration` (no serializer is ported: the
//! [`LiveSerializer`] a caller gives is used).
//!
//! `Util\TypeHelper::traverse()` (a fallback for type-info before 7.3)
//! is type-info's own `Type::traverse()` here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/LiveComponentHydrator.php
//! Upstream: symfony/ux-live-component src/Util/TypeHelper.php

#![expect(
    clippy::disallowed_types,
    reason = "the metadata factory is shared with the services of its thread (Rc), as PHP shares objects"
)]

use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::{PoisonError, RwLock};
use std::{fmt, slice};

use hmac::{Hmac, KeyInit, Mac};
use php_date::object::DateTime;
use php_date::{DateTimeImmutable, FormatError};
use php_value::compare::loose_equals;
use php_value::json::encode;
use php_value::object::{EnumCase, EnumFromError, backed_enum_from};
use php_value::ops::{to_float, to_int, to_string};
use php_value::reflection::PropertyInfo;
use php_value::value::debug_class_name;
use php_value::{Key, Object, PhpArray, Thrown, Value, base64, php_array};
use sha2::Sha256;
use symfony_property_access::exception::{Class as AccessClass, Error as AccessError};
use symfony_property_access::{PathArg, PropertyAccessorInterface};
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_property_info::{Context, PropertyListExtractor};
use symfony_serializer::normalizer::uid_normalizer::ABSTRACT_UID;
use symfony_serializer::php::{call_static, enum_cases};
use symfony_type_info::{Identifier, Type, TypeIdentifier, class_table};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use twig::runtime::escaper::EscaperRuntime;

use crate::attribute::as_live_component::AsLiveComponent;
use crate::attribute::live_prop::{CLASS as LIVE_PROP, LiveProp};
use crate::exception::{bad_request, hydration_exception, is_hydration_exception};
use crate::hydration::HydrationExtensionInterface;
use crate::metadata::live_component_metadata::LiveComponentMetadata;
use crate::metadata::live_component_metadata_factory::{
    LiveComponentMetadataFactory, live_component_class,
};
use crate::metadata::live_prop_metadata::LivePropMetadata;
use crate::util::dehydrated_props::DehydratedProps;

/// `LiveComponentHydrator::ATTRIBUTES_KEY`.
pub const ATTRIBUTES_KEY: &str = "@attributes";
/// `LiveComponentHydrator::CHECKSUM_KEY`.
const CHECKSUM_KEY: &str = "@checksum";
/// `LiveComponentHydrator::CHECKSUM_SLOT_PROPS`.
pub const CHECKSUM_SLOT_PROPS: &str = "props";
/// `LiveComponentHydrator::CHECKSUM_SLOT_PROPS_FROM_PARENT`.
pub const CHECKSUM_SLOT_PROPS_FROM_PARENT: &str = "propsFromParent";

/// The date class a `hydrateObjectValue()` creates.
#[derive(Debug, Clone, Copy)]
enum DateClass {
    /// `\DateTime`.
    Mutable,
    /// `\DateTimeImmutable` (also for `\DateTimeInterface`).
    Immutable,
}

/// `is_a($className, \DateTimeInterface::class, true)`: the class to
/// create. Other date classes than PHP's are not supported.
fn date_class(class_name: &str) -> Option<DateClass> {
    let class_name = class_name.trim_start_matches('\\');
    if class_name.eq_ignore_ascii_case("DateTime") {
        Some(DateClass::Mutable)
    } else if class_name.eq_ignore_ascii_case("DateTimeImmutable")
        || class_name.eq_ignore_ascii_case("DateTimeInterface")
    {
        Some(DateClass::Immutable)
    } else {
        None
    }
}

/// `\DateTimeInterface::RFC3339`.
const RFC3339: &str = "Y-m-d\\TH:i:sP";

/// The serializer (`NormalizerInterface|DenormalizerInterface`) for
/// `useSerializerForHydration` props.
pub trait LiveSerializer {
    /// `normalize($data, 'json', $context)`; `None` when the serializer
    /// is not a `NormalizerInterface`.
    fn normalize(&self, data: &Value, context: &PhpArray) -> Option<Result<Value, Thrown>>;

    /// `denormalize($data, $type, 'json', $context)`; `None` when the
    /// serializer is not a `DenormalizerInterface`.
    fn denormalize(
        &self,
        data: &Value,
        ty: &str,
        context: &PhpArray,
    ) -> Option<Result<Value, Thrown>>;
}

/// `new $className()` of a class whose objects a live prop holds (a DTO).
pub type Instantiator = fn() -> Object;

/// The classes a program declares for `new $className()` in every
/// hydrator (the container's `ux.live_component.component_hydrator`
/// included), as PHP's autoloader finds them.
static INSTANTIATORS: RwLock<Vec<(String, Instantiator)>> = RwLock::new(Vec::new());

/// Declares how `new $className()` creates the objects of `class` for
/// every hydrator.
pub fn register_instantiator(class: &str, instantiator: Instantiator) {
    let mut instantiators = INSTANTIATORS.write().unwrap_or_else(poisoned);
    instantiators.retain(|(c, _)| !c.eq_ignore_ascii_case(class));
    instantiators.push((class.to_owned(), instantiator));
}

/// The guard of a poisoned lock: the list as the panic left it.
#[expect(
    clippy::disallowed_methods,
    reason = "a registration is one retain and one push, so a panic cannot leave an entry half-written"
)]
fn poisoned<G>(poisoned: PoisonError<G>) -> G {
    poisoned.into_inner()
}

/// The enum branch of `hydrateObjectValue()`: `$className::tryFrom($value)`
/// (coercive mode), `null` for a nullable prop whose value is not a
/// case's (`in_array()`, loose). The enum's cases are those
/// `symfony_serializer::php::register_enum()` declared.
fn hydrate_enum(value: &Value, class_name: &str, allows_null: bool) -> Result<Value, Thrown> {
    let cases = enum_cases(class_name).ok_or_else(|| {
        Thrown::new(
            "Error",
            format!(
                "Class \"{}\" not found",
                class_name.trim_start_matches('\\')
            ),
            0,
        )
    })?;
    if allows_null
        && !cases.iter().any(|case| {
            case.downcast_ref::<EnumCase>()
                .and_then(EnumCase::value)
                .is_some_and(|backing| loose_equals(value, backing))
        })
    {
        return Ok(Value::Null);
    }

    if !matches!(value, Value::Int(_) | Value::String(_)) {
        return Err(hydration_exception(format!(
            "Invalid value sent for enum \"{class_name}\"."
        )));
    }

    match backed_enum_from(class_name, &cases, value) {
        Some(Ok(case)) => Ok(Value::Object(case)),
        // tryFrom(): null when no case has that value
        Some(Err(EnumFromError::ValueError(_))) => Ok(Value::Null),
        Some(Err(EnumFromError::TypeError(message))) => Err(Thrown::new(
            "TypeError",
            message.replacen("::from()", "::tryFrom()", 1),
            0,
        )),
        None => Err(Thrown::new(
            "Error",
            format!("Call to undefined method {class_name}::tryFrom()"),
            0,
        )),
    }
}

/// `class LiveComponentHydrator`.
pub struct LiveComponentHydrator {
    hydration_extensions: Vec<Box<dyn HydrationExtensionInterface>>,
    property_accessor: Box<dyn PropertyAccessorInterface>,
    live_component_metadata_factory: Rc<LiveComponentMetadataFactory>,
    serializer: Option<Box<dyn LiveSerializer>>,
    secret: Vec<u8>,
    escaper: EscaperRuntime,
    instantiators: Vec<(String, Instantiator)>,
}

impl fmt::Debug for LiveComponentHydrator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // the secret is a sensitive parameter
        f.write_str("LiveComponentHydrator")
    }
}

/// The class of `object`, as `$object::class`.
fn class_of(object: &Object) -> String {
    object.class().to_owned()
}

/// `method_exists($object, $method)`.
fn method_exists(object: &Object, method: &str) -> bool {
    object
        .methods()
        .iter()
        .any(|m| m.eq_ignore_ascii_case(method))
}

/// `$object->{$method}(...$arguments)`.
fn call(object: &Object, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    object.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!(
                "Call to undefined method {}::{method}()",
                debug_class_name(object.class())
            ),
            0,
        ))
    })
}

/// A `LogicException`.
fn logic(message: impl Into<String>) -> Thrown {
    Thrown::new("LogicException", message.into(), 0)
}

/// Takes the dehydrated `@attributes` out of the props.
fn take_attributes(props: &mut DehydratedProps) -> PhpArray {
    let attributes = match props.get_prop_value(ATTRIBUTES_KEY, Value::Array(PhpArray::new())) {
        Value::Array(attributes) => attributes,
        _ => PhpArray::new(),
    };
    props.remove_prop_value(ATTRIBUTES_KEY);
    attributes
}

/// `$needProcessOnUpdatedHooks[$frontendName] = $propMetadata`.
fn remember_on_updated_hook(
    hooks: &mut Vec<(String, LivePropMetadata)>,
    frontend_name: String,
    prop_metadata: LivePropMetadata,
) {
    match hooks.iter_mut().find(|(name, _)| *name == frontend_name) {
        Some((_, metadata)) => *metadata = prop_metadata,
        None => hooks.push((frontend_name, prop_metadata)),
    }
}

/// `$e instanceof PropertyAccessExceptionInterface`.
const fn is_access_exception(error: &AccessError) -> bool {
    !matches!(error.class, AccessClass::Php(_))
}

/// The PHP exception of a property access error.
fn access_thrown(error: &AccessError) -> Thrown {
    error.to_thrown()
}

/// `is_bool() || null === || is_numeric() || is_string()`.
const fn is_scalar_like(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_) | Value::Null | Value::Int(_) | Value::Float(_) | Value::String(_)
    )
}

/// `isValueValidDehydratedValue($value)`.
fn is_value_valid_dehydrated_value(value: &Value) -> bool {
    if is_scalar_like(value) {
        return true;
    }
    match value {
        Value::Array(array) => array.values().all(is_value_valid_dehydrated_value),
        _ => false,
    }
}

/// The class name of an `ObjectType` (enums included, as PHP's
/// `EnumType` is an `ObjectType`).
fn object_class(ty: &Type) -> Option<String> {
    match ty {
        Type::Object(_) | Type::Enum(_) | Type::BackedEnum(_) => {
            ty.get_class_name().map(str::to_owned)
        }
        _ => None,
    }
}

/// The value type of the first `CollectionType` in `$type->traverse()`.
fn collection_value_type(ty: &Type) -> Option<Type> {
    ty.traverse(symfony_type_info::Traversal::All)
        .into_iter()
        .find_map(|t| match t {
            Type::Collection(collection) => Some(collection.get_collection_value_type()),
            _ => None,
        })
}

/// The first `ObjectType` class in `$type->traverse()`.
fn first_object_class(ty: &Type) -> Option<String> {
    ty.traverse(symfony_type_info::Traversal::All)
        .iter()
        .find_map(object_class)
}

/// `get_debug_type($value)`.
fn debug_type(value: &Value) -> String {
    value.debug_type()
}

/// `(string) $value` of a scalar.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `recursiveKeySort($data)`.
fn recursive_key_sort(data: &mut PhpArray) {
    let keys: Vec<Key> = data.keys().cloned().collect();
    for key in keys {
        if let Some(Value::Array(mut inner)) = data.get(&key).cloned() {
            recursive_key_sort(&mut inner);
            data.insert(key, Value::Array(inner));
        }
    }
    data.ksort();
}

/// `coerceStringToBoolean($value)`.
fn coerce_string_to_boolean(value: &str) -> bool {
    match value {
        "0" | "false" => false,
        "1" | "true" => true,
        other => Value::from(other).is_truthy(),
    }
}

/// `coerceStringValue($value, $type, $isNullable)`.
fn coerce_string_value(value: &str, ty: &Type, is_nullable: bool) -> Result<Value, Thrown> {
    // trim(): " \n\r\t\v\0"
    let value = value.trim_matches([' ', '\n', '\r', '\t', '\u{b}', '\0']);

    if value.is_empty() && is_nullable {
        return Ok(Value::Null);
    }

    let as_value = Value::from(value);
    if ty.is_identified_by(&[Identifier::Type(TypeIdentifier::Int)]) {
        return Ok(Value::Int(to_int(&as_value)));
    }
    if ty.is_identified_by(&[Identifier::Type(TypeIdentifier::Float)]) {
        return Ok(Value::Float(to_float(&as_value)));
    }
    if ty.is_identified_by(&[Identifier::Type(TypeIdentifier::Bool)]) {
        return Ok(Value::Bool(coerce_string_to_boolean(value)));
    }
    Err(logic(format!(
        "Cannot coerce value \"{value}\" to type \"{ty}\""
    )))
}

impl LiveComponentHydrator {
    /// `new LiveComponentHydrator($hydrationExtensions,
    /// $propertyAccessor, $liveComponentMetadataFactory, $serializer,
    /// $secret, $twig)`: the escaper is the Twig environment's
    /// `EscaperRuntime`, for the attributes.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for an empty secret.
    pub fn new(
        hydration_extensions: Vec<Box<dyn HydrationExtensionInterface>>,
        property_accessor: Box<dyn PropertyAccessorInterface>,
        live_component_metadata_factory: Rc<LiveComponentMetadataFactory>,
        serializer: Option<Box<dyn LiveSerializer>>,
        secret: &[u8],
        escaper: EscaperRuntime,
    ) -> Result<Self, Thrown> {
        if secret.is_empty() || secret == b"0" {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "A non-empty secret is required.",
                0,
            ));
        }
        Ok(Self {
            hydration_extensions,
            property_accessor,
            live_component_metadata_factory,
            serializer,
            secret: secret.to_vec(),
            escaper,
            instantiators: Vec::new(),
        })
    }

    /// How `new $className()` creates the objects of `class` (a DTO that
    /// a live prop holds as an array of its properties).
    #[must_use]
    pub fn with_instantiator(mut self, class: &str, instantiator: Instantiator) -> Self {
        self.instantiators.push((class.to_owned(), instantiator));
        self
    }

    /// The instantiator of `class`: this hydrator's, else the one
    /// [`register_instantiator`] declared.
    fn instantiator(&self, class: &str) -> Option<Instantiator> {
        self.instantiators
            .iter()
            .find(|(c, _)| c.eq_ignore_ascii_case(class))
            .map(|(_, instantiate)| *instantiate)
            .or_else(|| {
                INSTANTIATORS
                    .read()
                    .unwrap_or_else(poisoned)
                    .iter()
                    .find(|(c, _)| c.eq_ignore_ascii_case(class))
                    .map(|(_, instantiate)| *instantiate)
            })
    }

    /// `$this->propertyAccessor->getValue($objectOrArray, $path)`.
    fn get_value(&self, value: &Value, path: &str) -> Result<Value, AccessError> {
        self.property_accessor
            .get_value(value, PathArg::String(path))
    }

    /// `$this->propertyAccessor->setValue($objectOrArray, $path, $value)`.
    fn set_value(&self, target: &mut Value, path: &str, value: Value) -> Result<(), AccessError> {
        self.property_accessor
            .set_value(target, PathArg::String(path), value)
    }

    /// `dehydrate($component, $attributes, $componentMetadata)`: each live
    /// prop's value by field name, its writable paths, the attributes and
    /// the checksum.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException`s and what the component's methods
    /// throw.
    pub fn dehydrate(
        &self,
        component: &Object,
        attributes: &ComponentAttributes,
        component_metadata: &LiveComponentMetadata,
    ) -> Result<DehydratedProps, Thrown> {
        if let Some(class) = live_component_class(component.class()) {
            for method in AsLiveComponent::pre_dehydrate_methods(&class) {
                call(component, &method.name, &[])?;
            }
        }

        let component_class = class_of(component);
        let mut taken_frontend_property_names: Vec<(String, String)> = Vec::new();

        let mut dehydrated_props = DehydratedProps::new();
        for prop_metadata in component_metadata.live_props_metadata(Some(component)) {
            let prop_metadata = prop_metadata?;
            let property_name = prop_metadata.get_name().to_owned();
            let frontend_name = prop_metadata.calculate_field_name(&**component, &property_name)?;

            if let Some((_, taken)) = taken_frontend_property_names
                .iter()
                .find(|(name, _)| *name == frontend_name)
            {
                let mut message = format!(
                    "The field name \"{frontend_name}\" cannot be used by multiple LiveProp properties in a component. Currently, both \"{taken}\" and \"{property_name}\" are trying to use it in \"{component_class}\"."
                );
                if frontend_name == *taken || frontend_name == property_name {
                    let _ = write!(
                        message,
                        " Try adding LiveProp(fieldName=\"somethingElse\") for the \"{frontend_name}\" property to avoid this."
                    );
                }
                return Err(logic(message));
            }
            taken_frontend_property_names.push((frontend_name.clone(), property_name.clone()));

            // 1) Dehydrate main value
            let raw_property_value = match self
                .get_value(&Value::Object(component.clone()), &property_name)
            {
                Ok(value) => value,
                Err(e) if matches!(e.class, AccessClass::UninitializedProperty) => {
                    let mut thrown = logic(format!(
                        "The \"{property_name}\" property on the \"{component_class}\" component is uninitialized. Did you forget to pass this into the component?"
                    ));
                    thrown.previous = Some(Box::new(access_thrown(&e)));
                    return Err(thrown);
                }
                Err(e) => return Err(access_thrown(&e)),
            };

            let dehydrated_value =
                self.dehydrate_value(&raw_property_value, &prop_metadata, component)?;
            dehydrated_props.add_prop_value(&frontend_name, dehydrated_value);

            // 2) Fetch writable paths
            if matches!(raw_property_value, Value::Object(_) | Value::Array(_)) {
                for path in prop_metadata.writable_paths() {
                    let path_value = self
                        .adjust_property_path_for_data(&raw_property_value, &path)
                        .and_then(|adjusted| self.get_value(&raw_property_value, &adjusted));
                    let path_value = match path_value {
                        Ok(value) => value,
                        Err(e) if matches!(e.class, AccessClass::NoSuchProperty) => {
                            let mut thrown = logic(format!(
                                "The writable path \"{path}\" does not exist on the \"{property_name}\" property of the \"{component_class}\" component."
                            ));
                            thrown.previous = Some(Box::new(access_thrown(&e)));
                            return Err(thrown);
                        }
                        Err(e) if is_access_exception(&e) => {
                            let mut thrown = logic(format!(
                                "The writable path \"{path}\" on the \"{property_name}\" property of the \"{component_class}\" component could not be read: {}",
                                e.message
                            ));
                            thrown.previous = Some(Box::new(access_thrown(&e)));
                            return Err(thrown);
                        }
                        Err(e) => return Err(access_thrown(&e)),
                    };

                    if !is_value_valid_dehydrated_value(&path_value) {
                        return Err(logic(format!(
                            "The writable path \"{path}\" on the \"{property_name}\" property of the \"{component_class}\" component must be a scalar or array of scalars."
                        )));
                    }

                    dehydrated_props.add_nested_prop(&frontend_name, &path, path_value);
                }
            }
        }

        let all = attributes.all();
        if !all.is_empty() {
            dehydrated_props.add_prop_value(ATTRIBUTES_KEY, Value::Array(all));
        }

        let component_name = component_metadata
            .get_component_metadata()
            .name()
            .map_err(|e| Thrown::new(e.class(), e.message(), 0))?;
        let checksum = self.calculate_checksum(
            dehydrated_props.get_props().clone(),
            &component_name.to_string_lossy(),
            CHECKSUM_SLOT_PROPS,
        );
        dehydrated_props.add_prop_value(CHECKSUM_KEY, checksum);

        Ok(dehydrated_props)
    }

    /// `hydrate($component, $props, $updatedProps, $componentMetadata,
    /// $updatedPropsFromParent)`: sets the component's live props from
    /// the original props (checked against their checksum) and the
    /// updates, runs the `onUpdated` and `#[PostHydrate]` hooks, and
    /// returns the attributes.
    ///
    /// # Errors
    ///
    /// The `HydrationException`s of a bad checksum or a write to a prop
    /// or path that is not writable, upstream's `LogicException`s, and
    /// what the component's methods throw.
    pub fn hydrate(
        &self,
        component: &Object,
        props: PhpArray,
        updated_props: &PhpArray,
        component_metadata: &LiveComponentMetadata,
        updated_props_from_parent: PhpArray,
    ) -> Result<ComponentAttributes, Thrown> {
        let component_name = component_metadata
            .get_component_metadata()
            .name()
            .map_err(|e| Thrown::new(e.class(), e.message(), 0))?
            .to_string_lossy()
            .into_owned();
        let mut dehydrated_original_props =
            self.combine_and_validate_props(props, updated_props_from_parent, &component_name)?;
        let dehydrated_updated_props = DehydratedProps::create_from_updated_array(updated_props);

        let attributes = take_attributes(&mut dehydrated_original_props);
        let attributes = ComponentAttributes::new(attributes, self.escaper.clone());

        let component_class = class_of(component);
        let mut need_process_on_updated_hooks: Vec<(String, LivePropMetadata)> = Vec::new();
        let mut component_value = Value::Object(component.clone());

        for prop_metadata in component_metadata.live_props_metadata(Some(component)) {
            let prop_metadata = prop_metadata?;
            let frontend_name =
                prop_metadata.calculate_field_name(&**component, prop_metadata.get_name())?;

            if !dehydrated_original_props.has_prop_value(&frontend_name) {
                // this property was not sent, so skip
                continue;
            }

            // 1) Hydrate and set ORIGINAL data for this LiveProp.
            let mut property_value = self.hydrate_value(
                &dehydrated_original_props.get_prop_value(&frontend_name, Value::Null),
                &prop_metadata,
                component,
            )?;

            // 2) Set ORIGINAL "writable paths" data for this LiveProp.
            let original_writable_paths = self.calculate_writable_paths(
                &prop_metadata,
                &property_value,
                &dehydrated_original_props,
                &frontend_name,
                &component_class,
            )?;
            property_value = self.set_writable_paths(
                &original_writable_paths,
                &frontend_name,
                property_value,
                &dehydrated_original_props,
            )?;

            // set this value now, in case the user sends bad data later
            self.set_value(
                &mut component_value,
                prop_metadata.get_name(),
                property_value.clone(),
            )
            .map_err(|e| access_thrown(&e))?;

            // 3) Hydrate and set UPDATED data for this LiveProp if one was
            // sent.
            if let Some(value) = self.hydrate_updated_value(
                &dehydrated_updated_props,
                &frontend_name,
                &prop_metadata,
                component,
                &component_class,
            )? {
                property_value = value;
            }

            // 4) Set UPDATED "writable paths" data for this LiveProp.
            let updated_writable_paths = self.calculate_writable_paths(
                &prop_metadata,
                &property_value,
                &dehydrated_updated_props,
                &frontend_name,
                &component_class,
            )?;
            property_value = self.set_writable_paths(
                &updated_writable_paths,
                &frontend_name,
                property_value,
                &dehydrated_updated_props,
            )?;

            match self.set_value(
                &mut component_value,
                prop_metadata.get_name(),
                property_value,
            ) {
                Ok(()) => {}
                // the user likely sent a value that can't be set: the
                // original value stays
                Err(e) if is_access_exception(&e) => {}
                Err(e) => return Err(access_thrown(&e)),
            }

            if prop_metadata.on_updated().is_truthy() {
                remember_on_updated_hook(
                    &mut need_process_on_updated_hooks,
                    frontend_name,
                    prop_metadata,
                );
            }
        }

        // Run 'onUpdated' hooks after all props have been initialized.
        for (frontend_name, prop_metadata) in &need_process_on_updated_hooks {
            self.process_on_updated_hook(
                component,
                frontend_name,
                prop_metadata,
                &dehydrated_updated_props,
                &dehydrated_original_props,
            )?;
        }

        if let Some(class) = live_component_class(component.class()) {
            for method in AsLiveComponent::post_hydrate_methods(&class) {
                call(component, &method.name, &[])?;
            }
        }

        Ok(attributes)
    }

    /// Step 3 of `hydrate()`: the hydrated UPDATED value of a `LiveProp`, if
    /// one was sent and is good data.
    fn hydrate_updated_value(
        &self,
        dehydrated_updated_props: &DehydratedProps,
        frontend_name: &str,
        prop_metadata: &LivePropMetadata,
        component: &Object,
        component_class: &str,
    ) -> Result<Option<Value>, Thrown> {
        if !dehydrated_updated_props.has_prop_value(frontend_name) {
            return Ok(None);
        }
        if !prop_metadata.is_identity_writable() {
            return Err(hydration_exception(format!(
                "The model \"{frontend_name}\" was sent for update, but it is not writable. Try adding \"writable: true\" to the ${} property in \"{component_class}\".",
                prop_metadata.get_name()
            )));
        }
        match self.hydrate_value(
            &dehydrated_updated_props.get_prop_value(frontend_name, Value::Null),
            prop_metadata,
            component,
        ) {
            Ok(value) => Ok(Some(value)),
            // swallow this: it's bad data from the user
            Err(e) if is_hydration_exception(&e) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// `hydrateValue($value, $propMetadata, $parentObject)`.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException`s and `HydrationException`s, and what
    /// a hydrate method, an extension or the serializer throws.
    pub fn hydrate_value(
        &self,
        value: &Value,
        prop_metadata: &LivePropMetadata,
        parent_object: &Object,
    ) -> Result<Value, Thrown> {
        let parent_class = class_of(parent_object);
        if let Some(method) = prop_metadata.hydrate_method() {
            if !method_exists(parent_object, method) {
                return Err(logic(format!(
                    "The \"{parent_class}\" object has a hydrateMethod of \"{method}\" but the method does not exist."
                )));
            }
            return call(parent_object, method, slice::from_ref(value));
        }

        if prop_metadata.use_serializer_for_hydration() {
            return self.denormalize(value, prop_metadata, &parent_class);
        }

        // no type? no hydration
        let Some(ty) = prop_metadata.get_type() else {
            return Ok(value.clone());
        };

        if value.is_null() {
            return Ok(Value::Null);
        }

        let mut value = value.clone();
        if let Some(collection_value_type) = collection_value_type(ty)
            && let Some(class) = first_object_class(&collection_value_type)
            && let Value::Array(array) = &value
        {
            let mut hydrated = PhpArray::new();
            for (key, object_item) in array.iter() {
                let path = format!("{}.{}", prop_metadata.get_name(), text(&key.to_value()));
                let object = self.hydrate_object_value(
                    object_item,
                    &class,
                    true,
                    prop_metadata.get_format(),
                    &parent_class,
                    &path,
                    parent_object,
                )?;
                hydrated.insert(key.clone(), object);
            }
            value = Value::Array(hydrated);
        }

        if let Value::String(string) = &value
            && ty.is_identified_by(&[
                Identifier::Type(TypeIdentifier::Int),
                Identifier::Type(TypeIdentifier::Float),
                Identifier::Type(TypeIdentifier::Bool),
            ])
        {
            return coerce_string_value(&string.to_string_lossy(), ty, ty.is_nullable());
        }

        if let Some(class) = first_object_class(ty) {
            return self.hydrate_object_value(
                &value,
                &class,
                ty.is_nullable(),
                prop_metadata.get_format(),
                &parent_class,
                prop_metadata.get_name(),
                parent_object,
            );
        }

        Ok(value)
    }

    /// The `useSerializerForHydration` branch of `hydrateValue()`.
    fn denormalize(
        &self,
        value: &Value,
        prop_metadata: &LivePropMetadata,
        parent_class: &str,
    ) -> Result<Value, Thrown> {
        let name = prop_metadata.get_name();
        let Some(serializer) = &self.serializer else {
            return Err(logic(format!(
                "The LiveProp \"{name}\" on component \"{parent_class}\" has \"useSerializerForHydration: true\", but no serializer has been set."
            )));
        };
        let Some(ty) = prop_metadata.get_type() else {
            return Err(logic(format!(
                "The \"{parent_class}::{name}\" object should be hydrated with the Serializer, but no type could be guessed."
            )));
        };
        if value.is_null() && ty.is_nullable() {
            return Ok(Value::Null);
        }

        let (mut ty, is_collection) = collection_value_type(ty)
            .map_or_else(|| (ty.clone(), false), |value_type| (value_type, true));
        // while ($type instanceof WrappingTypeInterface)
        while let Some(wrapped) = ty.get_wrapped_type() {
            ty = wrapped.clone();
        }
        let type_string = format!("{ty}{}", if is_collection { "[]" } else { "" });

        serializer
            .denormalize(value, &type_string, prop_metadata.serialization_context())
            .unwrap_or_else(|| {
                Err(logic(format!(
                    "The LiveProp \"{name}\" on component \"{parent_class}\" has \"useSerializerForHydration: true\", but the given serializer does not implement DenormalizerInterface."
                )))
            })
    }

    /// `addChecksumToData($data, $componentName, $slot)`.
    #[must_use]
    pub fn add_checksum_to_data(
        &self,
        mut data: PhpArray,
        component_name: &str,
        slot: &str,
    ) -> PhpArray {
        let checksum = self.calculate_checksum(data.clone(), component_name, slot);
        data.insert(CHECKSUM_KEY, Value::from(checksum));
        data
    }

    /// `calculateChecksum($dehydratedPropsData, $componentName, $slot)`:
    /// the HMAC of the component name, the slot and the JSON of the
    /// key-sorted data.
    fn calculate_checksum(
        &self,
        mut dehydrated_props_data: PhpArray,
        component_name: &str,
        slot: &str,
    ) -> String {
        // sort so it is always consistent (frontend could have re-ordered
        // data)
        recursive_key_sort(&mut dehydrated_props_data);

        // json_encode() gives false (an empty string here) on failure
        let json = encode(&Value::Array(dehydrated_props_data), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default()
            .into_bytes();
        let mut pre_image = Vec::new();
        pre_image.extend_from_slice(component_name.as_bytes());
        pre_image.push(0);
        pre_image.extend_from_slice(slot.as_bytes());
        pre_image.push(0);
        pre_image.extend_from_slice(&json);

        // HMAC takes a key of any length
        let Ok(mut mac) = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.secret) else {
            return String::new();
        };
        mac.update(&pre_image);
        base64::encode(&mac.finalize().into_bytes())
    }

    /// `verifyChecksum($identifierPops, $componentName, $slot, $error)`.
    fn verify_checksum(
        &self,
        mut identifier_props: PhpArray,
        component_name: &str,
        slot: &str,
        error: &str,
    ) -> Result<(), Thrown> {
        let Some(sent_checksum) = identifier_props.get(&Key::from(CHECKSUM_KEY)).cloned() else {
            return Err(hydration_exception(format!(
                "Missing \"{CHECKSUM_KEY}\" key."
            )));
        };
        identifier_props.remove(&Key::from(CHECKSUM_KEY));

        let expected_checksum = self.calculate_checksum(identifier_props, component_name, slot);

        // hash_equals() takes strings only
        match &sent_checksum {
            Value::String(sent) if sent.as_bytes() == expected_checksum.as_bytes() => Ok(()),
            Value::String(_) => Err(hydration_exception(error)),
            other => Err(Thrown::new(
                "TypeError",
                format!(
                    "hash_equals(): Argument #2 ($user_string) must be of type string, {} given",
                    debug_type(other)
                ),
                0,
            )),
        }
    }

    /// `adjustPropertyPathForData($rawPropertyValue, $propertyPath)`: a
    /// dotted path with `[key]` for the parts that index arrays.
    fn adjust_property_path_for_data(
        &self,
        raw_property_value: &Value,
        property_path: &str,
    ) -> Result<String, AccessError> {
        let mut current_value = raw_property_value.clone();
        let mut final_property_path = String::new();
        for part in property_path.split('.') {
            if matches!(current_value, Value::Array(_)) {
                let _ = write!(final_property_path, "[{part}]");
                current_value = self.get_value(raw_property_value, &final_property_path)?;
                continue;
            }

            if !final_property_path.is_empty() {
                final_property_path.push('.');
            }
            final_property_path.push_str(part);

            if !current_value.is_null() {
                current_value = self.get_value(raw_property_value, &final_property_path)?;
            }
        }

        Ok(final_property_path)
    }

    /// `setWritablePaths($writablePaths, $frontendPropName,
    /// $propertyValue, $props)`.
    fn set_writable_paths(
        &self,
        writable_paths: &[String],
        frontend_prop_name: &str,
        mut property_value: Value,
        props: &DehydratedProps,
    ) -> Result<Value, Thrown> {
        if writable_paths.is_empty() {
            return Ok(property_value);
        }

        // e.g. the value is null right now, so skip writable props
        if !matches!(property_value, Value::Object(_) | Value::Array(_)) {
            return Ok(property_value);
        }

        for writable_path in writable_paths {
            if !props.has_nested_path_value(frontend_prop_name, writable_path) {
                continue;
            }

            let writable_path_data =
                props.get_nested_path_value(frontend_prop_name, writable_path)?;

            let result = self
                .adjust_property_path_for_data(&property_value, writable_path)
                .and_then(|path| {
                    let mut target = property_value.clone();
                    self.set_value(&mut target, &path, writable_path_data)?;
                    property_value = target;
                    Ok(())
                });
            match result {
                Ok(()) => {}
                // The user likely sent bad data: the previous value stays.
                Err(e) if is_access_exception(&e) => {}
                Err(e) => return Err(access_thrown(&e)),
            }
        }

        Ok(property_value)
    }

    /// `dehydrateValue($value, $propMetadata, $parentObject)`.
    fn dehydrate_value(
        &self,
        value: &Value,
        prop_metadata: &LivePropMetadata,
        parent_object: &Object,
    ) -> Result<Value, Thrown> {
        let parent_class = class_of(parent_object);
        let name = prop_metadata.get_name();
        if let Some(method) = prop_metadata.dehydrate_method() {
            if !method_exists(parent_object, method) {
                return Err(logic(format!(
                    "The dehydration failed for class \"{parent_class}\" because the \"{method}\" method does not exist."
                )));
            }
            return call(parent_object, method, slice::from_ref(value));
        }

        if prop_metadata.use_serializer_for_hydration() {
            let Some(serializer) = &self.serializer else {
                return Err(logic(format!(
                    "The LiveProp \"{name}\" on component \"{parent_class}\" has \"useSerializerForHydration: true\", but no serializer has been set."
                )));
            };
            return serializer
                .normalize(value, prop_metadata.serialization_context())
                .unwrap_or_else(|| {
                    Err(logic(format!(
                        "The LiveProp \"{name}\" on component \"{parent_class}\" has \"useSerializerForHydration: true\", but the given serializer does not implement NormalizerInterface."
                    )))
                });
        }

        if is_scalar_like(value) {
            return Ok(value.clone());
        }

        let unable = |value: &Value| {
            logic(format!(
                "Unable to dehydrate value of type \"{}\" for property \"{name}\" on component \"{parent_class}\". Change this to a simpler type of an object that can be dehydrated. Or set the hydrateWith/dehydrateWith options in LiveProp or set \"useSerializerForHydration: true\" on the LiveProp to use the serializer.",
                debug_type(value)
            ))
        };

        if let Value::Array(array) = value {
            let mut array = array.clone();
            if let Some(class) = prop_metadata
                .get_type()
                .and_then(collection_value_type)
                .and_then(|value_type| {
                    value_type
                        .traverse(symfony_type_info::Traversal::All)
                        .into_iter()
                        .find(|t| object_class(t).is_some())
                })
            {
                let class_name = object_class(&class).unwrap_or_default();
                for (key, object_item) in array.clone().iter() {
                    if !class.accepts(object_item)? {
                        return Err(logic(format!(
                            "The LiveProp \"{name}\" on component \"{parent_class}\" is an array. We determined the array is full of \"{class_name}\" objects, but at least one key had a different value of \"{}\".",
                            debug_type(object_item)
                        )));
                    }
                    let Value::Object(object) = object_item else {
                        return Err(unable(object_item));
                    };
                    let dehydrated = self.dehydrate_object_value(
                        object,
                        &class_name,
                        prop_metadata.get_format(),
                        parent_object,
                    )?;
                    array.insert(key.clone(), dehydrated);
                }
            }

            let array = Value::Array(array);
            if !is_value_valid_dehydrated_value(&array) {
                return Err(unable(&array));
            }
            return Ok(array);
        }

        let Value::Object(object) = value else {
            return Err(unable(value));
        };

        if let Some(class) = prop_metadata.get_type().and_then(first_object_class) {
            return self.dehydrate_object_value(
                object,
                &class,
                prop_metadata.get_format(),
                parent_object,
            );
        }

        Err(logic(format!(
            "The \"{name}\" property on component \"{parent_class}\" is missing its property-type. Add the \"{}\" type so the object can be hydrated later.",
            object.class()
        )))
    }

    /// `dehydrateObjectValue($value, $classType, $dateFormat,
    /// $parentObject)`.
    fn dehydrate_object_value(
        &self,
        value: &Object,
        class_type: &str,
        date_format: Option<&str>,
        parent_object: &Object,
    ) -> Result<Value, Thrown> {
        if value.instance_of("DateTimeInterface") {
            let format = date_format.filter(|f| !f.is_empty()).unwrap_or(RFC3339);
            return call(value, "format", &[Value::from(format)]);
        }

        if value.instance_of("BackedEnum") {
            return value.try_property(b"value").map(Option::unwrap_or_default);
        }

        if value.instance_of(ABSTRACT_UID) {
            return to_string(&Value::Object(value.clone())).map(Value::String);
        }

        for extension in &self.hydration_extensions {
            if extension.supports(class_type) {
                return extension.dehydrate(value);
            }
        }

        if class_table::interface_exists(class_type) {
            return Err(logic(format!(
                "Cannot dehydrate value typed as interface \"{}\" on component \"{}\". Change this to a concrete type that can be dehydrated. Or set the hydrateWith/dehydrateWith options in LiveProp or set \"useSerializerForHydration: true\" on the LiveProp to use the serializer.",
                value.class(),
                parent_object.class()
            )));
        }

        let mut dehydrated_object_values = PhpArray::new();
        let properties = ReflectionExtractor::default()
            .get_properties(class_type, &Context::default())?
            .unwrap_or_default();
        for property in properties {
            let property_value = self
                .get_value(&Value::Object(value.clone()), &property)
                .map_err(|e| access_thrown(&e))?;
            let prop_metadata = self.dto_prop_metadata(class_type, &property)?;
            dehydrated_object_values.insert(
                property.as_str(),
                self.dehydrate_value(&property_value, &prop_metadata, parent_object)?,
            );
        }

        Ok(Value::Array(dehydrated_object_values))
    }

    /// `createLivePropMetadata($className, $property, new
    /// \ReflectionProperty($className, $property), new LiveProp())`.
    fn dto_prop_metadata(&self, class: &str, property: &str) -> Result<LivePropMetadata, Thrown> {
        let info: Option<PropertyInfo> = class_table::get(class).and_then(|entry| {
            entry.info.get_property(property).cloned().map(|mut p| {
                if p.class.is_empty() {
                    entry.info.name.clone_into(&mut p.class);
                }
                p
            })
        });
        let Some(info) = info else {
            return Err(Thrown::new(
                "ReflectionException",
                format!("Property {class}::${property} does not exist"),
                0,
            ));
        };
        self.live_component_metadata_factory
            .create_live_prop_metadata(class, &info, LiveProp::default())
    }

    /// `hydrateObjectValue($value, $className, $allowsNull, $dateFormat,
    /// $componentClassForError, $propertyPathForError, $component)`.
    #[expect(clippy::too_many_arguments, reason = "the PHP method's parameters")]
    fn hydrate_object_value(
        &self,
        value: &Value,
        class_name: &str,
        allows_null: bool,
        date_format: Option<&str>,
        component_class_for_error: &str,
        property_path_for_error: &str,
        component: &Object,
    ) -> Result<Value, Thrown> {
        // enum
        if class_table::is_a(class_name, "BackedEnum") {
            return hydrate_enum(value, class_name, allows_null);
        }

        // uid
        if class_table::is_a(class_name, ABSTRACT_UID) {
            if !matches!(value, Value::String(_)) {
                return Err(bad_request(format!(
                    "The model path \"{property_path_for_error}\" was sent an invalid data type \"{}\" for a uuid.",
                    debug_type(value)
                )));
            }

            return call_static(class_name, "fromString", &php_array![value.clone()]);
        }

        // date time
        if let Some(date_class) = date_class(class_name) {
            let Value::String(text) = value else {
                return Err(bad_request(format!(
                    "The model path \"{property_path_for_error}\" was sent an invalid data type \"{}\" for a date.",
                    debug_type(value)
                )));
            };

            let effective_date_format = date_format.filter(|f| !f.is_empty()).unwrap_or(RFC3339);

            let text = text.to_string_lossy();
            return DateTimeImmutable::create_from_format(effective_date_format, &text, None)
                .map(|date| match date_class {
                    DateClass::Immutable => Value::new_object(date),
                    DateClass::Mutable => DateTime::object(date),
                })
                .map_err(|e| match e {
                    // a format php-date does not read: not PHP's `false`
                    FormatError::Date(e) => logic(e.to_string()),
                    FormatError::Failed(_) => bad_request(format!(
                        "The model path \"{property_path_for_error}\" was sent invalid date data \"{text}\" or in an invalid format. Make sure it's a valid date and it matches the expected format \"{effective_date_format}\"."
                    )),
                });
        }

        for extension in &self.hydration_extensions {
            if extension.supports(class_name) {
                return Ok(extension
                    .hydrate(value, class_name)?
                    .map_or(Value::Null, Value::Object));
            }
        }

        if class_table::interface_exists(class_name) {
            return Err(logic(format!(
                "Cannot hydrate value typed as interface \"{class_name}\" on component \"{}\". Change this to a concrete type that can be hydrated. Or set the hydrateWith/dehydrateWith options in LiveProp or set \"useSerializerForHydration: true\" on the LiveProp to use the serializer.",
                component.class()
            )));
        }

        if let Value::Array(array) = value {
            let Some(instantiate) = self.instantiator(class_name) else {
                return Err(Thrown::new(
                    "Error",
                    format!("Class \"{class_name}\" not found"),
                    0,
                ));
            };
            let object = instantiate();
            let mut object_value = Value::Object(object.clone());
            let class_info = class_table::get(class_name).map(|entry| entry.info.clone());
            for (property_name, property_value) in array.iter() {
                let Key::Str(name) = property_name else {
                    return Err(hydration_exception(format!(
                        "The property \"{}\" does not exist on the object \"{class_name}\".",
                        text(&property_name.to_value())
                    )));
                };
                let name = name.to_string_lossy().into_owned();
                if class_info
                    .as_ref()
                    .is_none_or(|info| info.get_property(&name).is_none())
                {
                    return Err(hydration_exception(format!(
                        "The property \"{name}\" does not exist on the object \"{class_name}\"."
                    )));
                }
                let prop_metadata = self.dto_prop_metadata(class_name, &name)?;
                let hydrated = self.hydrate_value(property_value, &prop_metadata, component)?;
                self.set_value(&mut object_value, &name, hydrated)
                    .map_err(|e| access_thrown(&e))?;
            }

            return Ok(Value::Object(object));
        }

        Err(hydration_exception(format!(
            "Unable to hydrate value of type \"{class_name}\" for property \"{property_path_for_error}\" on component \"{component_class_for_error}\". it looks like something went wrong by trying to guess your property types."
        )))
    }

    /// `calculateWritablePaths($propMetadata, $propertyValue, $props,
    /// $frontendPropName, $componentClass)`.
    fn calculate_writable_paths(
        &self,
        prop_metadata: &LivePropMetadata,
        property_value: &Value,
        props: &DehydratedProps,
        frontend_prop_name: &str,
        component_class: &str,
    ) -> Result<Vec<String>, Thrown> {
        let _ = self;
        let mut writable_paths = prop_metadata.writable_paths();
        if matches!(property_value, Value::Array(_)) && prop_metadata.is_identity_writable() {
            writable_paths.extend(props.get_nested_paths_for_property(frontend_prop_name));
        }

        let expected: Vec<&str> = writable_paths.iter().map(String::as_str).collect();
        let extra_sent_writable_paths =
            props.calculate_unexpected_nested_paths_for_property(frontend_prop_name, &expected);

        if let Some(extra) = extra_sent_writable_paths.first() {
            // we could show multiple fields here in the message
            return Err(hydration_exception(format!(
                "The model \"{frontend_prop_name}.{extra}\" was sent for update, but it is not writable. Try adding \"writable: ['{extra}']\" to the ${} property in \"{component_class}\".",
                prop_metadata.get_name()
            )));
        }

        Ok(writable_paths)
    }

    /// `combineAndValidateProps($props, $updatedPropsFromParent,
    /// $componentName)`.
    fn combine_and_validate_props(
        &self,
        props: PhpArray,
        mut updated_props_from_parent: PhpArray,
        component_name: &str,
    ) -> Result<DehydratedProps, Thrown> {
        let mut dehydrated_original_props = DehydratedProps::create_from_props_array(props);
        self.verify_checksum(
            dehydrated_original_props.get_props().clone(),
            component_name,
            CHECKSUM_SLOT_PROPS,
            "Invalid checksum sent when updating the live component.",
        )?;
        dehydrated_original_props.remove_prop_value(CHECKSUM_KEY);

        // if a parent component is requesting some updates to the props,
        // verify their checksum and apply them as "original props"
        if !updated_props_from_parent.is_empty() {
            self.verify_checksum(
                updated_props_from_parent.clone(),
                component_name,
                CHECKSUM_SLOT_PROPS_FROM_PARENT,
                "Invalid checksum for the data sent from the parent component.",
            )?;
            updated_props_from_parent.remove(&Key::from(CHECKSUM_KEY));
            for (key, value) in updated_props_from_parent.iter() {
                dehydrated_original_props.add_prop_value(&text(&key.to_value()), value.clone());
            }
        }

        Ok(dehydrated_original_props)
    }

    /// `processOnUpdatedHook($component, $frontendName, $propMetadata,
    /// $dehydratedUpdatedProps, $dehydratedOriginalProps)`.
    fn process_on_updated_hook(
        &self,
        component: &Object,
        frontend_name: &str,
        prop_metadata: &LivePropMetadata,
        dehydrated_updated_props: &DehydratedProps,
        dehydrated_original_props: &DehydratedProps,
    ) -> Result<(), Thrown> {
        let on_updated = match prop_metadata.on_updated() {
            Value::String(method) => {
                let mut hooks = PhpArray::new();
                hooks.insert(LiveProp::IDENTITY, Value::String(method.clone()));
                hooks
            }
            Value::Array(hooks) => hooks.clone(),
            _ => PhpArray::new(),
        };

        for (prop_name, func_name) in on_updated.iter() {
            let prop_name = text(&prop_name.to_value());
            let func_name = text(func_name);
            if prop_name == LiveProp::IDENTITY {
                if !dehydrated_updated_props.has_prop_value(frontend_name) {
                    continue;
                }

                ensure_on_updated_method_exists(component, &func_name)?;
                let property_old_value = self.hydrate_value(
                    &dehydrated_original_props.get_prop_value(frontend_name, Value::Null),
                    prop_metadata,
                    component,
                )?;
                call(component, &func_name, &[property_old_value])?;

                continue;
            }

            let key = format!("{frontend_name}.{prop_name}");
            if !dehydrated_updated_props.has_prop_value(&key) {
                continue;
            }

            ensure_on_updated_method_exists(component, &func_name)?;
            let property_old_value = dehydrated_original_props.get_prop_value(&key, Value::Null);
            call(component, &func_name, &[property_old_value])?;
        }

        Ok(())
    }
}

/// `ensureOnUpdatedMethodExists($component, $methodName)`.
fn ensure_on_updated_method_exists(component: &Object, method_name: &str) -> Result<(), Thrown> {
    if method_exists(component, method_name) {
        return Ok(());
    }

    Err(Thrown::new(
        "Exception",
        format!(
            "Method \"{}:{method_name}()\" specified as LiveProp \"onUpdated\" hook does not exist.",
            component.class()
        ),
        0,
    ))
}

/// `LiveProp::class`, for messages.
pub const LIVE_PROP_CLASS: &str = LIVE_PROP;
