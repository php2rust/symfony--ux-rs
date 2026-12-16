//! Port of `Symfony\UX\Native\ConfigurationCompilerPass`: the
//! configuration services, added to the configuration builder.
//!
//! It adds each configuration service (tagged `ux_native.configuration`,
//! with the URL path in its `path` attribute) to the configuration
//! builder, after registering one such service per
//! `#[AsNativeConfiguration]` method of the classes tagged
//! `ux_native.configuration_provider`.
//!
//! PHP's reflection of a provider class is the container's class registry
//! ([`ClassRegistry::reflect`]): its public methods (those of its parents
//! after its own, as `getMethods()` lists them) with their attributes,
//! staticness and return type.
//!
//! [`ClassRegistry::reflect`]: symfony_dependency_injection::class_metadata::ClassRegistry::reflect
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/ConfigurationCompilerPass.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use crate::attribute::as_native_configuration::{
    AsNativeConfiguration, CLASS as AS_NATIVE_CONFIGURATION,
};
use crate::configuration::CONFIGURATION_CLASS;

/// `ConfigurationCompilerPass::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\ConfigurationCompilerPass";

/// `TAG`.
pub const TAG: &str = "ux_native.configuration";
/// `PROVIDER_TAG`.
pub const PROVIDER_TAG: &str = "ux_native.configuration_provider";

/// The configuration builder's service.
const BUILDER: &str = ".ux_native.configuration_builder";

/// `final class ConfigurationCompilerPass implements
/// CompilerPassInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ConfigurationCompilerPass;

impl CompilerPassInterface for ConfigurationCompilerPass {
    fn class(&self) -> &str {
        CLASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition(BUILDER) {
            return Ok(());
        }

        Self::register_attribute_configurations(container)?;

        let definition = container.get_definition(BUILDER)?;

        let tagged: Vec<(String, PhpArray)> = container
            .find_tagged_service_ids(TAG, false)?
            .iter()
            .map(|(id, tags)| (id.to_owned(), tags.clone()))
            .collect();
        for (id, tags) in tagged {
            for attributes in tags.values() {
                let path = attributes
                    .as_array()
                    .and_then(|attributes| attributes.get(&Key::from("path")).cloned());
                let Some(path) = path else {
                    return Err(invalid_argument(format!(
                        "The path is missing for \"{id}\""
                    )));
                };
                definition.add_method_call(
                    "add",
                    PhpArray::list([path, Value::from(Reference::new(id.as_str()))]),
                    false,
                )?;
            }
        }
        Ok(())
    }
}

/// `$reflectionClass->getMethods(\ReflectionMethod::IS_PUBLIC)`: the
/// public methods of `class` and of its parents, each once.
fn public_methods(registry: &ClassRegistry, class: &str) -> Option<Vec<MethodMetadata>> {
    let class = registry.reflect(class).ok()??;
    let mut methods: Vec<MethodMetadata> = Vec::new();
    let mut current = Some(class);
    while let Some(c) = current {
        for method in &c.methods {
            if !methods
                .iter()
                .any(|m| m.name.eq_ignore_ascii_case(&method.name))
            {
                methods.push(method.clone());
            }
        }
        current = c.parent.as_deref().and_then(|p| registry.class(p));
    }
    methods.retain(MethodMetadata::is_public);
    Some(methods)
}

/// `$returnType instanceof \ReflectionNamedType && Configuration::class
/// === $returnType->getName()`: a single named type (nullable or not).
fn returns_configuration(method: &MethodMetadata) -> bool {
    method.return_type.as_deref().is_some_and(|return_type| {
        let name = return_type.strip_prefix('?').unwrap_or(return_type);
        name.trim_start_matches('\\') == CONFIGURATION_CLASS
    })
}

/// `new \InvalidArgumentException($message)` (PHP's own class, not the
/// container's).
fn invalid_argument(message: String) -> Error {
    Error::new(
        ErrorKind::Other("InvalidArgumentException".to_owned()),
        message,
    )
}

/// `$reflectionClass->getShortName()`.
fn short_name(class: &str) -> &str {
    class.rsplit('\\').next().unwrap_or(class)
}

impl ConfigurationCompilerPass {
    /// `registerAttributeConfigurations($container)`: scans classes
    /// tagged with `#[AsNativeConfigurationProvider]` for methods
    /// annotated with `#[AsNativeConfiguration]` and registers them as
    /// tagged `Configuration` services.
    fn register_attribute_configurations(container: &mut ContainerBuilder) -> Result<()> {
        let provider_ids: Vec<String> = container
            .find_tagged_service_ids(PROVIDER_TAG, false)?
            .iter()
            .map(|(id, _)| id.to_owned())
            .collect();
        let registry = container.class_registry();

        for service_id in provider_ids {
            let definition = container.get_definition(&service_id)?;
            let class = definition.class().unwrap_or_else(|| service_id.clone());

            let Some(methods) = public_methods(&registry, &class) else {
                continue;
            };
            let reflected = registry
                .class(&class)
                .map_or_else(|| class.clone(), |c| c.name.clone());

            for method in methods {
                let attributes: Vec<_> = method
                    .attributes
                    .iter()
                    .filter(|attribute| {
                        attribute
                            .class
                            .trim_start_matches('\\')
                            .eq_ignore_ascii_case(AS_NATIVE_CONFIGURATION)
                    })
                    .collect();

                if attributes.is_empty() {
                    continue;
                }

                if method.is_static {
                    return Err(invalid_argument(format!(
                        "The method \"{class}::{}()\" annotated with #[AsNativeConfiguration] must not be static.",
                        method.name
                    )));
                }

                if !returns_configuration(&method) {
                    return Err(invalid_argument(format!(
                        "The method \"{class}::{}()\" annotated with #[AsNativeConfiguration] must have a return type of \"{CONFIGURATION_CLASS}\".",
                        method.name
                    )));
                }

                for attribute in attributes {
                    let Some(as_native_configuration) =
                        AsNativeConfiguration::from_metadata(attribute)
                    else {
                        return Err(Error::new(
                            ErrorKind::Other("ArgumentCountError".to_owned()),
                            format!(
                                "Too few arguments to function {AS_NATIVE_CONFIGURATION}::__construct(), 0 passed and exactly 1 expected"
                            ),
                        ));
                    };

                    let child_definition = Definition::child(&service_id);
                    child_definition
                        .set_class(Some(CONFIGURATION_CLASS))
                        .set_factory(Value::Array(PhpArray::list([
                            Value::from(Reference::new(service_id.as_str())),
                            Value::from(method.name.as_str()),
                        ])))
                        .set_shared(false)
                        .add_tag(TAG, php_array!["path" => as_native_configuration.path]);

                    let child_service_id = format!(
                        ".ux_native.configuration.{}.{}",
                        short_name(&reflected),
                        method.name
                    );
                    container.set_definition(&child_service_id, child_definition)?;
                }
            }
        }
        Ok(())
    }
}
