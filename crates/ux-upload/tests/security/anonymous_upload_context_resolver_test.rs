//! Port of `AnonymousUploadContextResolverTest`.
//!
//! Upstream: symfony/ux-upload tests/Security/AnonymousUploadContextResolverTest.php

use rstest::rstest;
use symfony_ux_upload::security::{AnonymousUploadContextResolver, UploadContextResolverInterface};

#[rstest]
fn testResolvesAContextWithoutOwnerTenantOrField() {
    let context = AnonymousUploadContextResolver.resolve().unwrap();

    assert_eq!(context.owner_id, None);
    assert_eq!(context.tenant_id, None);
    assert_eq!(context.field_name, None);
}
