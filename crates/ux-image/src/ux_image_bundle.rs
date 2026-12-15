//! Port of `Symfony\UX\Image\UXImageBundle`.
//!
//! The bundle's configuration (`ux_image.provider`, `formats`,
//! `resolutions`, `quality` and `presets`), its services
//! (`config/services.php`, and `config/twig.php` and
//! `config/twig_component.php` when `TwigBundle` and `TwigComponent` are
//! there), the null provider factory and the factories of the installed
//! bridges ([`crate::provider::bridges`], `UXImageBundle::$bridges`).
//!
//! A bridge is installed when its factory class is in the container's
//! class registry (the bridge crate's `register_classes()`), as
//! `willBeAvailable()` checks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-image src/UXImageBundle.php

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer, lock};
use symfony_finder::embedded;
use symfony_http_kernel::bundle::AbstractBundle;

use crate::config;
use crate::dependency_injection::provider_names_pass::ProviderNamesPass;
use crate::fit::Fit;
use crate::php::key_string;
use crate::provider::bridges;
use crate::provider::null_provider_factory::NullProviderFactory;
use crate::renderer::image_renderer::ImageRenderer;
use crate::renderer::layout_resolver::LayoutResolver;

/// `UXImageBundle::class`.
pub const CLASS: &str = "Symfony\\UX\\Image\\UXImageBundle";

/// The package's directory under `vendor://`.
pub const DIR: &str = "symfony/ux-image";

/// `$extensionAlias`.
const EXTENSION_ALIAS: &str = "ux_image";

/// `TwigBundle::class`.
const TWIG_BUNDLE: &str = "Symfony\\Bundle\\TwigBundle\\TwigBundle";

/// `ComponentAttributes::class`.
const COMPONENT_ATTRIBUTES: &str = "Symfony\\UX\\TwigComponent\\ComponentAttributes";

/// `final class UXImageBundle extends AbstractBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxImageBundle;

impl UxImageBundle {
    /// `new UXImageBundle()`.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        // getPath(): \dirname(__DIR__), the package directory (a
        // directory of the embedded files holds a file).
        embedded::embed(&format!("{DIR}/composer.json"), b"");
        embedded::embed(&format!("{DIR}/src/UXImageBundle.php"), b"");
        Self::at(format!("vendor://{DIR}"))
    }

    /// `new UXImageBundle()` of a package installed at `path` (its
    /// `getPath()`, where `TwigBundle` finds `templates/`).
    #[must_use]
    pub fn at(path: impl Into<String>) -> AbstractBundle<Self> {
        AbstractBundle::new(CLASS, Self)
            .with_path(path)
            .with_extension_alias(EXTENSION_ALIAS)
    }
}

/// `rejectKeyAttributes($presets)`: config keys a map by these attributes
/// when it finds them, so a "name" option or a "provider" operation would
/// silently rename its preset or provider.
fn reject_key_attributes(presets: Value) -> Result<Value, ConfigError> {
    let Value::Array(array) = &presets else {
        return Ok(presets);
    };
    for (name, preset) in array.iter() {
        let name = key_string(name);
        let Value::Array(preset) = preset else {
            continue;
        };
        if preset.contains_key(&Key::from("name")) {
            return Err(invalid_configuration(
                &format!("ux_image.presets.{name}"),
                "Unrecognized option \"name\" under \"{}\".",
            ));
        }
        let Some(Value::Array(operations)) = preset.get(&Key::from("operations")) else {
            continue;
        };
        for (provider, operations) in operations.iter() {
            if let Value::Array(operations) = operations
                && operations.contains_key(&Key::from("provider"))
            {
                return Err(invalid_configuration(
                    &format!(
                        "ux_image.presets.{name}.operations.{}",
                        key_string(provider)
                    ),
                    "The operation name \"provider\" under \"{}\" is reserved.",
                ));
            }
        }
    }
    Ok(presets)
}

/// `invalidConfiguration($path, $message)`.
fn invalid_configuration(path: &str, message: &str) -> ConfigError {
    let mut exception = ConfigError::new(
        ConfigClass::InvalidConfiguration,
        message.replacen("{}", path, 1),
    );
    exception.set_path(PhpString::from(path));
    exception
}

/// A list of strings as a PHP value.
fn list<T: Into<Value> + Clone>(items: &[T]) -> Value {
    Value::Array(PhpArray::list(items.iter().cloned().map(Into::into)))
}

impl ConfigurableInterface for UxImageBundle {
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        let fits: Vec<&str> = Fit::CASES.iter().map(|fit| fit.value()).collect();
        let mut allowed: Vec<Value> = fits.iter().map(|fit| Value::from(*fit)).collect();
        allowed.push(Value::from(""));

        definition
            .root_node()
            .children()
            .scalar_node("provider")?
            .default_null()?
            .end()
            .array_node("formats", None)?
            .scalar_prototype()?
            .end()
            .default_value(list(&ImageRenderer::default_formats()))?
            .end()
            .array_node("resolutions", None)?
            .integer_prototype()?
            .end()
            .default_value(list(&LayoutResolver::DEFAULT_RESOLUTIONS))?
            .end()
            .integer_node("quality")?
            .info("The quality of every generated image that sets none itself; null leaves it to the provider.")
            .min(1)?
            .max(100)?
            .default_null()?
            .end()
            .array_node("presets", None)?
            .info("Named sets of transformations, applied through the \"preset\" prop or option.")
            .use_attribute_as_key("name", false)
            .normalize_keys(false)
            .before_normalization()
            .if_array()
            .then(reject_key_attributes)
            .end()?
            .array_prototype()?
            .children()
            .integer_node("width")?
            .min(1)?
            .end()
            .integer_node("height")?
            .min(1)?
            .end()
            .scalar_node("fit")?
            .validate()
            // An env placeholder is validated as "", so "" passes here and ImagePresets rejects a literal one.
            .if_not_in_array(allowed)
            .then_invalid(format!(
                "The value %s is not allowed, expected one of \"{}\".",
                fits.join("\", \"")
            ))
            .end()?
            .end()
            .string_node("format")?
            .cannot_be_empty()?
            .end()
            .integer_node("quality")?
            .min(1)?
            .max(100)?
            .end()
            .array_node("operations", None)?
            .use_attribute_as_key("provider", true)
            .normalize_keys(false)
            .array_prototype()?
            .use_attribute_as_key("name", true)
            .normalize_keys(false)
            .scalar_prototype()?
            .cannot_be_empty()?
            .end()
            .end()
            .end()
            .end()
            .end()
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXImageBundle.php").into_bytes()
    }
}

/// `$array[$key]`, or null.
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or_default()
}

impl ConfigurableExtensionInterface for UxImageBundle {
    /// No `prependExtension()`.
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> DiResult<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        let import =
            |file: &str| configurator.import(file, None, IgnoreErrors::Bool(false), &Value::Null);
        import("../config/services.php")?;

        let (twig, installed) = {
            let builder = lock(container);
            let twig = builder.will_be_available(
                "symfony/twig-bundle",
                TWIG_BUNDLE,
                &["symfony/ux-image"],
            ) && builder.will_be_available(
                "symfony/ux-twig-component",
                COMPONENT_ATTRIBUTES,
                &["symfony/ux-image"],
            );
            let installed: Vec<(String, String)> = bridges::all()
                .into_iter()
                .filter(|(name, bridge)| {
                    builder.will_be_available(
                        &format!("symfony/ux-{name}-image"),
                        &bridge.factory,
                        &["symfony/ux-image"],
                    )
                })
                .map(|(name, bridge)| (name, bridge.factory))
                .collect();
            drop(builder);
            (twig, installed)
        };
        if twig {
            import("../config/twig.php")?;
            import("../config/twig_component.php")?;
        }

        let mut provider = get(config, "provider");
        if provider.is_null() {
            provider = Value::from("null://null");
        }

        let services = configurator.services()?;
        let mut tag = PhpArray::new();
        tag.insert("provider", Value::from("null"));
        services
            .set(
                Some("ux_image.provider_factory.null"),
                Some(NullProviderFactory::CLASS),
            )?
            .tag("ux_image.provider_factory", tag)?;

        services.get("ux_image.provider")?.arg(0, provider)?;
        services
            .get("ux_image.renderer")?
            .arg(2, get(config, "formats"))?;
        services
            .get("ux_image.layout_resolver")?
            .arg(0, get(config, "resolutions"))?;
        services
            .get("ux_image.url_generator")?
            .arg("$defaultQuality", get(config, "quality"))?;
        services
            .get(".ux_image.presets")?
            .arg(0, get(config, "presets"))?;

        for (name, factory) in installed {
            let mut tag = PhpArray::new();
            tag.insert("provider", Value::from(name.as_str()));
            services
                .set(
                    Some(&format!("ux_image.provider_factory.{name}")),
                    Some(&factory),
                )?
                .tag("ux_image.provider_factory", tag)?;
        }

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        config::php_files()
    }
}

impl AbstractBundleSubclass for UxImageBundle {
    fn build(&self, container: &mut ContainerBuilder) -> DiResult<()> {
        container.add_compiler_pass(
            Pass::new(ProviderNamesPass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}
