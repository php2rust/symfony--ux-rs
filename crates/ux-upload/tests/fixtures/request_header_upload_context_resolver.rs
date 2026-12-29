//! `RequestHeaderUploadContextResolver`: the owner of an upload is the
//! header `X-Test-Owner`.
//!
//! Upstream: symfony/ux-upload tests/Fixtures/Security/RequestHeaderUploadContextResolver.php

use std::sync::Arc;

use php_value::Key;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_ux_upload::dependency_injection::service_objects::context_resolver_value;
use symfony_ux_upload::exception::Result;
use symfony_ux_upload::security::{UploadContext, UploadContextResolverInterface};

pub const CLASS: &str =
    "Symfony\\UX\\Upload\\Tests\\Fixtures\\Security\\RequestHeaderUploadContextResolver";

struct RequestHeaderUploadContextResolver(RequestStack);

impl UploadContextResolverInterface for RequestHeaderUploadContextResolver {
    fn resolve(&self) -> Result<UploadContext> {
        let owner = self
            .0
            .get_main_request()
            .and_then(|request| request.with(|request| request.headers().get("X-Test-Owner", None)))
            .map(|owner| owner.to_string_lossy().into_owned())
            .filter(|owner| !owner.is_empty());
        Ok(UploadContext::new(owner.as_deref(), None, None))
    }
}

/// Gives the class its constructor.
pub fn register(registry: &mut ClassRegistry) {
    let class = ClassMetadata::class(CLASS).with_constructor(|arguments| {
        let stack = arguments
            .get(&Key::Int(0))
            .and_then(RequestStackObject::stack)
            .expect("the request stack");
        let resolver = Arc::new(RequestHeaderUploadContextResolver(stack));
        Ok(context_resolver_value(CLASS, resolver))
    });
    registry.add_implementation(class);
}
