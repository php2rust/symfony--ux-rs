//! `AbstractProviderFactory`: the scheme check and the DSN option
//! resolution every factory shares.
//!
//! Upstream: symfony/ux-image src/Provider/AbstractProviderFactory.php

#![expect(
    clippy::disallowed_types,
    reason = "providers, factories and renderers are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_options_resolver::OptionsResolver;
use symfony_options_resolver::exception::Error as OptionsResolverError;

use crate::exception::Error;
use crate::php::{join_keys, key_string};
use crate::provider::dsn::Dsn;

/// `abstract class AbstractProviderFactory`: implement
/// [`AbstractProviderFactory::get_supported_schemes`], and
/// [`AbstractProviderFactory::configure_options`] for a factory that reads
/// DSN options.
pub trait AbstractProviderFactory {
    /// `supports($dsn)`.
    fn supports_scheme(&self, dsn: &Dsn) -> bool {
        self.get_supported_schemes()
            .iter()
            .any(|scheme| scheme == dsn.scheme())
    }

    /// `getSupportedSchemes()`.
    fn get_supported_schemes(&self) -> Vec<String>;

    /// `configureOptions($resolver)`: declares the DSN query options this
    /// factory reads.
    fn configure_options(&self, _resolver: &OptionsResolver) -> Result<(), OptionsResolverError> {
        Ok(())
    }

    /// `resolveOptions($dsn)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the DSN options do not match what
    /// [`AbstractProviderFactory::configure_options`] declares.
    fn resolve_options(&self, dsn: &Dsn) -> Result<PhpArray, Error> {
        let resolver = OptionsResolver::new();
        let wrap = |e: OptionsResolverError| {
            Error::invalid_argument(e.message().to_string_lossy().into_owned())
                .with_previous(Arc::new(e))
        };
        self.configure_options(&resolver).map_err(wrap)?;
        let options = dsn.get_options();

        // OptionsResolver would report "Defined options are: """ for a provider that takes none.
        if resolver.get_defined_options().is_empty() && !options.is_empty() {
            return Err(Error::invalid_argument(format!(
                "Invalid \"{}\" image provider DSN: the provider takes no option, \"{}\" given.",
                dsn.scheme(),
                join_keys(options.keys())
            )));
        }

        for (name, value) in options.iter() {
            if resolver.is_defined(name.clone()) && !matches!(value, Value::String(_)) {
                return Err(Error::invalid_argument(format!(
                    "Invalid \"{}\" image provider DSN: the \"{}\" option must be a string, \"{}\" given.",
                    dsn.scheme(),
                    key_string(name),
                    value.debug_type()
                )));
            }
        }

        resolver.resolve(options).map_err(wrap)
    }
}
