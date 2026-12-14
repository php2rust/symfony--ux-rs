//! The constructor of the bundle's run-time service: `form.dropzone`, the
//! [`DropzoneType`] form type, for the form extension's type registry.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "symfony-form shares its form types (Arc)"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_form::dependency_injection::services::form_type_value;

use crate::form::dropzone_type::{self, DropzoneType};

/// `new DropzoneType()`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a class constructor of the container, which can fail"
)]
fn new_dropzone_type(_arguments: &PhpArray) -> DiResult<Value> {
    Ok(form_type_value(Arc::new(DropzoneType)))
}

/// Declares to `registry` the constructor of the bundle's run-time
/// service.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = dropzone_type::CLASS;
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(new_dropzone_type);
    registry.add_class(metadata);
}
