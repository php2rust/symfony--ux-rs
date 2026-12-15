//! `FakeProviderFactory`: the `fake://` scheme, with an `auto_format`
//! option.
//!
//! Upstream: symfony/ux-image tests/Fixtures/FakeProviderFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "a provider is a shared service (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Key, Value};
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::Error as OptionsResolverError;
use symfony_ux_image::Error;
use symfony_ux_image::provider::{
    AbstractProviderFactory, Dsn, ProviderFactoryInterface, SharedProvider,
};

use crate::fixtures::fake_provider::FakeProvider;

/// `final class FakeProviderFactory`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FakeProviderFactory;

impl FakeProviderFactory {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Tests\\Fixtures\\FakeProviderFactory";
}

impl AbstractProviderFactory for FakeProviderFactory {
    fn get_supported_schemes(&self) -> Vec<String> {
        vec!["fake".to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), OptionsResolverError> {
        resolver.set_default("auto_format", "1")?;
        Ok(())
    }
}

impl ProviderFactoryInterface for FakeProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedProvider, Error> {
        let options = self.resolve_options(dsn)?;
        let auto_format = options
            .get(&Key::from("auto_format"))
            .is_some_and(Value::is_truthy);
        Ok(Arc::new(FakeProvider::new(auto_format)))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        self.supports_scheme(dsn)
    }
}
