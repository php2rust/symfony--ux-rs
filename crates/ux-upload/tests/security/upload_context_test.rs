//! Port of `UploadContextTest`.
//!
//! Upstream: symfony/ux-upload tests/Security/UploadContextTest.php

use rstest::rstest;
use symfony_ux_upload::security::UploadContext;

#[rstest]
fn testAccessorsMatchingAndFingerprint() {
    let new = |owner, tenant, field| UploadContext::new(Some(owner), Some(tenant), Some(field));
    let context = new("user-1", "tenant-1", "profile.avatar");

    assert_eq!(context.get_owner_id(), Some("user-1"));
    assert_eq!(context.get_tenant_id(), Some("tenant-1"));
    assert_eq!(context.get_field_name(), Some("profile.avatar"));
    let matches = |owner| context.matches(Some(owner), Some("tenant-1"), Some("profile.avatar"));
    assert!(matches("user-1"));
    assert!(!matches("user-2"));
    let fingerprint = context.fingerprint();
    let of = |owner, tenant, field| new(owner, tenant, field).fingerprint();
    assert_eq!(fingerprint, of("user-1", "tenant-1", "profile.avatar"));
    assert_eq!(fingerprint, of("user-1", "tenant-1", "profile.cover"));
    assert_ne!(fingerprint, of("user-1", "tenant-2", "profile.avatar"));
    assert_ne!(fingerprint, of("user-2", "tenant-1", "profile.avatar"));
}

#[rstest]
fn testAnonymousContextOnlyMatchesAnonymousValues() {
    let context = UploadContext::default();

    assert!(context.matches(None, None, None));
    assert!(!context.matches(Some(""), None, None));
}
