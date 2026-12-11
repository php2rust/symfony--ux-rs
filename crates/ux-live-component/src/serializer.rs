//! The serializer that `useSerializerForHydration` props use: a
//! symfony-serializer component (the `serializer` service) as a
//! [`LiveSerializer`].
//!
//! Upstream: none

use php_value::{PhpArray, Thrown, Value};
use symfony_serializer::Component;
use symfony_serializer::component_object::ComponentObject;

use crate::live_component_hydrator::LiveSerializer;

/// A serializer component (`NormalizerInterface|DenormalizerInterface`).
#[derive(Debug, Clone)]
pub struct ComponentSerializer(pub Component);

impl ComponentSerializer {
    /// The serializer component of a service value, or `None` when the
    /// value is not one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        ComponentObject::of(value).map(Self)
    }
}

impl LiveSerializer for ComponentSerializer {
    fn normalize(&self, data: &Value, context: &PhpArray) -> Option<Result<Value, Thrown>> {
        let normalizer = self.0.as_normalizer()?;
        Some(
            normalizer
                .normalize(data, Some("json"), context)
                .map_err(|e| e.to_thrown()),
        )
    }

    fn denormalize(
        &self,
        data: &Value,
        ty: &str,
        context: &PhpArray,
    ) -> Option<Result<Value, Thrown>> {
        let denormalizer = self.0.as_denormalizer()?;
        Some(
            denormalizer
                .denormalize(data.clone(), ty, Some("json"), context)
                .map_err(|e| e.to_thrown()),
        )
    }
}
