//! Port of `SymfonySecurityUploadContextResolverTest`. `Security` is the
//! real one, with a token storage that has the user's token.
//!
//! Upstream: symfony/ux-upload tests/Security/SymfonySecurityUploadContextResolverTest.php

use std::sync::Arc;

use rstest::rstest;
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_security_bundle::Security;
use symfony_security_bundle::services::ServiceObject;
use symfony_security_core::authentication::token::UsernamePasswordToken;
use symfony_security_core::authentication::token::storage::{
    TokenStorage, TokenStorageInterface as _,
};
use symfony_security_core::user::InMemoryUser;
use symfony_ux_upload::security::{
    SymfonySecurityUploadContextResolver, UploadContextResolverInterface as _,
};

/// `Security` with a signed-in user.
fn security(user_identifier: &str) -> Security {
    let user = InMemoryUser::new(Some(user_identifier), None, Vec::new(), true).unwrap();
    let token = UsernamePasswordToken::new(Arc::new(user), "main", Vec::new()).unwrap();
    let storage = Arc::new(TokenStorage::new());
    storage.set_token(Some(Arc::new(token))).unwrap();
    let service = ServiceObject::value(
        "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage",
        &[
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
        ],
        storage,
    );
    let entry = LocatorEntry::new(move |_| Ok(service.clone()));
    let services = [("security.token_storage".to_owned(), entry)];
    let container = ServiceLocator::new(services.into_iter().collect());
    Security::new(Arc::new(container), Vec::new())
}

#[rstest]
fn testUsesAuthenticatedUserIdentifierAsOwner() {
    let security = Arc::new(security("user@example.com"));

    let resolver = SymfonySecurityUploadContextResolver::new(Some(security));

    let context = resolver.resolve().unwrap();
    assert_eq!(context.owner_id.as_deref(), Some("user@example.com"));
}

#[rstest]
fn testFallsBackToAnonymousContextWithoutSecurityService() {
    let resolver = SymfonySecurityUploadContextResolver::new(None);

    assert_eq!(resolver.resolve().unwrap().owner_id, None);
}
