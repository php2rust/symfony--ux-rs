//! Port of `Symfony\UX\LiveComponent\Util\RequestPropsExtractor`
//! (internal): the props of a component that the URL of the request
//! gives (`#[LiveProp(url: ...)]`), hydrated.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/RequestPropsExtractor.php
#![expect(
    clippy::disallowed_types,
    reason = "the hydrator is shared with the services of its thread (Rc), as PHP shares objects"
)]

use std::rc::Rc;

use php_value::{Key, Object, PhpArray, Thrown, Value};
use symfony_http_foundation::request::Request;
use symfony_type_info::{Identifier, Type, TypeIdentifier};

use crate::exception::is_hydration_exception;
use crate::live_component_hydrator::LiveComponentHydrator;
use crate::metadata::live_component_metadata::LiveComponentMetadata;
use crate::metadata::live_prop_metadata::LivePropMetadata;

/// `final class RequestPropsExtractor`.
pub struct RequestPropsExtractor {
    hydrator: Rc<LiveComponentHydrator>,
}

/// `array_merge($a, $b)`: string keys of `$b` replace those of `$a`,
/// integer keys are renumbered.
fn array_merge(a: &PhpArray, b: &PhpArray) -> Result<PhpArray, Thrown> {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                merged.push(value.clone()).map_err(|_| {
                    Thrown::new(
                        "Error",
                        "Cannot add element to the array as the next element is already occupied",
                        0,
                    )
                })?;
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    Ok(merged)
}

/// `!$type->isSatisfiedBy(fn ($t) => $t instanceof BuiltinType) ||
/// $type->isIdentifiedBy(TypeIdentifier::ARRAY)`: an object or an array.
fn is_object_or_array(ty: &Type) -> bool {
    !ty.is_satisfied_by(&|t| matches!(t, Type::Builtin(_)))
        || ty.is_identified_by(&[Identifier::Type(TypeIdentifier::Array)])
}

impl RequestPropsExtractor {
    /// `new RequestPropsExtractor($hydrator)`.
    #[must_use]
    pub const fn new(hydrator: Rc<LiveComponentHydrator>) -> Self {
        Self { hydrator }
    }

    /// `extract($request, $metadata, $component)`: extracts relevant props
    /// parameters from the current URL and hydrates them.
    ///
    /// # Errors
    ///
    /// What the hydrator throws, but a `HydrationException` (the value is
    /// skipped), and what `LiveProp::calculateFieldName()` or a modifier
    /// throws.
    pub fn extract(
        &self,
        request: &Request,
        metadata: &LiveComponentMetadata,
        component: &Object,
    ) -> Result<PhpArray, Thrown> {
        let parameters = array_merge(request.attributes().all(), request.query().all())?;

        if parameters.is_empty() {
            return Ok(PhpArray::new());
        }

        // props mapped to the path read the route parameter when there is one
        let path_parameters = array_merge(request.query().all(), request.attributes().all())?;

        let mut data = PhpArray::new();

        for live_prop_metadata in metadata.get_all_live_props_metadata(Some(component))? {
            let Some(query_mapping) = live_prop_metadata.url_mapping() else {
                continue;
            };
            let frontend_name = live_prop_metadata
                .calculate_field_name(&**component, live_prop_metadata.get_name())?;
            let name = query_mapping.as_.as_deref().unwrap_or(&frontend_name);
            let parameters = if query_mapping.map_path {
                &path_parameters
            } else {
                &parameters
            };
            let mut value = match parameters.get(&Key::from(name)) {
                None | Some(Value::Null) => continue,
                Some(value) => value.clone(),
            };
            if matches!(&value, Value::String(s) if s.as_bytes().is_empty())
                && live_prop_metadata
                    .get_type()
                    .is_some_and(is_object_or_array)
            {
                // Cast empty string to empty array for objects and arrays
                value = Value::Array(PhpArray::new());
            }

            match self
                .hydrator
                .hydrate_value(&value, &live_prop_metadata, component)
            {
                Ok(hydrated_value) => {
                    if Self::is_value_type_consistent(&hydrated_value, &live_prop_metadata)? {
                        // Only set data if hydrated value type is consistent with prop metadata type
                        data.insert(Key::from(live_prop_metadata.get_name()), hydrated_value);
                    }
                }
                // Skip hydration errors (e.g. with objects)
                Err(e) if is_hydration_exception(&e) => {}
                Err(e) => return Err(e),
            }
        }

        Ok(data)
    }

    fn is_value_type_consistent(
        value: &Value,
        live_prop_metadata: &LivePropMetadata,
    ) -> Result<bool, Thrown> {
        live_prop_metadata
            .get_type()
            .map_or(Ok(true), |ty| ty.accepts(value))
    }
}
