//! Port of `TestUploadContextResolverTest`.
//!
//! Upstream: symfony/ux-upload tests/Test/TestUploadContextResolverTest.php

use std::sync::Arc;

use php_value::Value;
use php_value::compare::loose_equals;
use rstest::rstest;
use symfony_ux_upload::security::{UploadContext, UploadContextResolverInterface};
use symfony_ux_upload::storage::{InMemoryStorage, StorageInterface};
use symfony_ux_upload::test::{TestUploadContextResolver, UploadedFileFactory};
use symfony_ux_upload::token::UploadTokenHandler;

use crate::helpers::uri_signer;

#[rstest]
fn testItImplementsTheProductionContractWithDeterministicDefaults() {
    let resolver: &dyn UploadContextResolverInterface = &TestUploadContextResolver::default();

    let context = resolver.resolve().unwrap();
    assert_eq!(
        context.owner_id.as_deref(),
        Some(TestUploadContextResolver::DEFAULT_OWNER_ID)
    );
    assert_eq!(context.tenant_id, None);
    assert_eq!(context.field_name, None);
}

#[rstest]
fn testEveryContextValueCanBeOverriddenIncludingAnonymousOwnership() {
    let context = UploadContext::new(None, Some("tenant-7"), Some("profile.avatar"));
    let context = TestUploadContextResolver::new(context).resolve().unwrap();

    assert_eq!(context.owner_id, None);
    assert_eq!(context.tenant_id.as_deref(), Some("tenant-7"));
    assert_eq!(context.field_name.as_deref(), Some("profile.avatar"));
}

#[rstest]
fn testItDrivesRealOwnerBoundFormTokens() {
    let storage: Arc<dyn StorageInterface> = Arc::new(InMemoryStorage::new(None).unwrap());
    let factory = UploadedFileFactory {
        owner_id: Some("user-42".to_owned()),
        ..UploadedFileFactory::default()
    };
    let upload = factory.create(Some(Arc::clone(&storage)), b"data").unwrap();
    let signer = uri_signer("secret");
    let handler = |owner| {
        let context = UploadContext::new(Some(owner), None, None);
        let resolver = Arc::new(TestUploadContextResolver::new(context));
        let (signer, storage) = (Arc::clone(&signer), Arc::clone(&storage));
        UploadTokenHandler::new(signer, storage, None, Some(resolver), None).unwrap()
    };

    let token = handler("user-42").generate(&upload, None).unwrap();

    let resolve = |owner| {
        handler(owner)
            .resolve(Some(token.as_bytes()), None)
            .unwrap()
    };
    let resolved: Value = resolve("user-42").unwrap().value();
    assert!(loose_equals(&upload.value(), &resolved));
    assert!(resolve("user-99").is_none());
}
