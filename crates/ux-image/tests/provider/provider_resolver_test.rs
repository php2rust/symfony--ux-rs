//! Upstream: symfony/ux-image tests/Provider/ProviderResolverTest.php

#![expect(
    clippy::disallowed_types,
    reason = "a factory is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use symfony_ux_image::provider::ProviderResolver;

use crate::fixtures::fake_provider::FakeProvider;
use crate::fixtures::fake_provider_factory::FakeProviderFactory;
use crate::support::assert_error;

#[test]
fn testItResolvesADsnToTheMatchingProvider() {
    let resolver = ProviderResolver::new(vec![Arc::new(FakeProviderFactory)]);

    assert!(
        resolver
            .from_string(Some("fake://default"))
            .unwrap()
            .is::<FakeProvider>()
    );
}

#[test]
fn testItThrowsWhenNoFactorySupportsTheScheme() {
    let resolver = ProviderResolver::new(vec![Arc::new(FakeProviderFactory)]);

    assert_error(
        resolver.from_string(Some("unknown://default")),
        "Symfony\\UX\\Image\\Exception\\UnsupportedSchemeException",
        "",
    );
}
