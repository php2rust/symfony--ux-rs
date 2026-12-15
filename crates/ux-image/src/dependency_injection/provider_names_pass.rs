//! `ProviderNamesPass`: hands the names of the installed providers to the
//! URL generator, so it can reject an "operations" key that names none of
//! them.
//!
//! Upstream: symfony/ux-image src/DependencyInjection/ProviderNamesPass.php

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::exception::Error;
use crate::image_url_generator::ImageUrlGenerator;
use crate::php::{key_string, scalar_string};

/// `final class ProviderNamesPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProviderNamesPass;

impl ProviderNamesPass {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\DependencyInjection\\ProviderNamesPass";
}

/// The bundle's exception as the container's.
pub fn di_error(error: &Error) -> DiError {
    DiError::new(
        ErrorKind::Other(error.class().name().to_owned()),
        error.message().to_owned(),
    )
}

impl CompilerPassInterface for ProviderNamesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("ux_image.url_generator") {
            return Ok(());
        }

        let mut names = Vec::new();
        let tagged = container.find_tagged_service_ids("ux_image.provider_factory", false)?;
        for tags in tagged.values() {
            for (_, attributes) in tags.iter() {
                // A factory tagged without a provider name would make the list incomplete and reject its valid keys.
                let provider = match attributes {
                    Value::Array(attributes) => attributes
                        .get(&Key::from("provider"))
                        .filter(|provider| !provider.is_null())
                        .cloned(),
                    _ => None,
                };
                let Some(provider) = provider else {
                    return Ok(());
                };
                names.push(scalar_string(&provider));
            }
        }
        names.sort();

        container
            .get_definition("ux_image.url_generator")?
            .set_argument(
                1,
                Value::Array(PhpArray::list(
                    names.iter().map(|name| Value::from(name.as_str())),
                )),
            );

        let presets = container.get_definition(".ux_image.presets")?.argument(0)?;
        if let Value::Array(presets) = presets {
            for (preset, options) in presets.iter() {
                let operations = match options {
                    Value::Array(options) => match options.get(&Key::from("operations")) {
                        Some(Value::Array(operations)) => operations.clone(),
                        _ => PhpArray::new(),
                    },
                    _ => PhpArray::new(),
                };
                ImageUrlGenerator::assert_known_providers(
                    &operations,
                    &names,
                    &format!("ux_image.presets.{}.operations", key_string(preset)),
                )
                .map_err(|e| di_error(&e))?;
            }
        }
        Ok(())
    }
}
