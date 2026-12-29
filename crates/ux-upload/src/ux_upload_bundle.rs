//! Port of `UXUploadBundle`: the configuration `ux_upload` and the services
//! of the package.
//!
//! Upstream: symfony/ux-upload src/UXUploadBundle.php

mod configuration;

use php_value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::exception::Class as ConfigClass;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer, lock};
use symfony_dependency_injection::reference::Reference;
use symfony_finder::embedded;
use symfony_http_kernel::bundle::AbstractBundle;

use crate::command::cleanup_command::CLASS as CLEANUP_COMMAND;
use crate::config::{ROUTES_PHP, SERVICES_PHP, services_php};
use crate::dependency_injection::service_objects::{
    FLYSYSTEM_STORAGE, LOCAL_STORAGE, PRUNABLE_STORAGE_INTERFACE, STORAGE_INTERFACE,
    SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER, SYMFONY_UPLOAD_URL_GENERATOR,
    UPLOAD_CONTEXT_RESOLVER_INTERFACE,
};
use crate::exception::Error;
use crate::routing::upload_route_loader::CLASS as UPLOAD_ROUTE_LOADER;
use crate::uploader::{CLASS as UPLOADER, Uploader};
use crate::util::size_parser;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\UXUploadBundle";

/// The directory of the package under `vendor/`.
pub const DIR: &str = "symfony/ux-upload";

/// `assets/dist` of the package: the JavaScript controllers and the style.
pub const ASSETS_DIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist");

/// `translations` of the package.
pub const TRANSLATIONS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/translations");

const EXTENSION_ALIAS: &str = "ux_upload";
const SECURITY: &str = "Symfony\\Bundle\\SecurityBundle\\Security";
const ASSET_MAPPER_INTERFACE: &str = "Symfony\\Component\\AssetMapper\\AssetMapperInterface";
const CONSOLE_COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
const TRANSLATOR: &str = "Symfony\\Component\\Translation\\Translator";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";

const MIN_CHUNK_SIZE: i64 = 64 * 1024;

/// `UXUploadBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UxUploadBundle;

impl UxUploadBundle {
    /// `new UXUploadBundle()`.
    #[must_use]
    pub fn bundle() -> AbstractBundle<Self> {
        // getPath(): \dirname(__DIR__), the package directory.
        embedded::embed(&format!("{DIR}/src/UXUploadBundle.php"), b"");
        embedded::embed(SERVICES_PHP, b"");
        embedded::embed(ROUTES_PHP, b"");
        embedded::embed(
            &format!("{DIR}/templates/form_theme.html.twig"),
            include_bytes!("../templates/form_theme.html.twig"),
        );
        AbstractBundle::new(CLASS, Self)
            .with_path(format!("vendor://{DIR}"))
            .with_extension_alias(EXTENSION_ALIAS)
    }
}

impl ConfigurableInterface for UxUploadBundle {
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        configuration::configure(definition)
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{DIR}/src/UXUploadBundle.php").into_bytes()
    }
}

impl ConfigurableExtensionInterface for UxUploadBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        prepend_configuration(&mut lock(container))
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        configurator.import(
            "../config/services.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )?;
        load_services(Config(config), &mut lock(container))
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        vec![(format!("vendor://{SERVICES_PHP}"), services_php())]
    }
}

impl AbstractBundleSubclass for UxUploadBundle {}

/// `prependExtension()`.
fn prepend_configuration(builder: &mut ContainerBuilder) -> DiResult<()> {
    if has_bundle(builder, "TwigBundle")? {
        builder.prepend_extension_config(
            "twig",
            php_array! { "form_themes" => php_array!["@UXUpload/form_theme.html.twig"] },
        );
    }
    let classes = builder.class_registry();
    let mut framework = PhpArray::new();
    if classes.class(ASSET_MAPPER_INTERFACE).is_some() {
        let paths = php_array! { ASSETS_DIST => "@symfony/ux-upload" };
        framework.insert("asset_mapper", php_array! { "paths" => paths }.into());
    }
    if classes.class(TRANSLATOR).is_some() {
        framework.insert(
            "translator",
            php_array! { "paths" => php_array![TRANSLATIONS] }.into(),
        );
    }
    if !framework.is_empty() {
        builder.prepend_extension_config("framework", framework);
    }
    Ok(())
}

/// `loadExtension()`, after the import.
fn load_services(config: Config<'_>, builder: &mut ContainerBuilder) -> DiResult<()> {
    let has_security = has_bundle(builder, "SecurityBundle")?
        && builder.class_registry().class(SECURITY).is_some();
    if has_security {
        set_security_context_resolver(builder)?;
    }
    let limits = config.limits()?;
    set_arguments(
        &builder.get_definition("ux_upload.listener.file_validation")?,
        [
            ("$allowedTypes", config.get("allowed_types")),
            ("$maxSize", Value::Int(limits.max_size)),
        ],
    );
    builder
        .get_definition(SYMFONY_UPLOAD_URL_GENERATOR)?
        .set_argument("$signatureExpiry", config.get("signature_expiry"));
    config.set_storages(builder)?;
    config.set_uploaders(builder, limits)?;
    config.set_endpoints(builder)?;

    let route_loader = Definition::with_class(UPLOAD_ROUTE_LOADER);
    route_loader.add_tag("routing.route_loader", PhpArray::new());
    builder.set_definition(UPLOAD_ROUTE_LOADER, route_loader)?;

    if builder.class_registry().class(CONSOLE_COMMAND).is_some() {
        let cleanup = Definition::with_class(CLEANUP_COMMAND);
        cleanup.set_argument("$storage", Reference::new(PRUNABLE_STORAGE_INTERFACE));
        cleanup.add_tag("console.command", PhpArray::new());
        builder.set_definition("ux_upload.command.cleanup", cleanup)?;
    }
    Ok(())
}

/// The limits of the default uploader, in bytes.
#[derive(Clone, Copy)]
struct Limits {
    chunk_size: i64,
    max_size: i64,
}

/// The processed configuration, or a part of it.
#[derive(Clone, Copy)]
struct Config<'a>(&'a PhpArray);

impl Config<'_> {
    fn get(self, name: &str) -> Value {
        self.0.get(&Key::from(name)).cloned().unwrap_or_default()
    }

    /// `$this[$name] ?? $default`.
    fn get_or(self, name: &str, default: impl Into<Value>) -> Value {
        match self.get(name) {
            Value::Null => default.into(),
            value => value,
        }
    }

    fn text(self, name: &str) -> String {
        text(&self.get(name))
    }

    /// The limits of this level; `path` is the start of the option names in
    /// the messages.
    fn checked_limits(self, path: &str, defaults: Limits) -> DiResult<Limits> {
        let size = |name, default| {
            size_parser::parse(&self.get_or(name, default)).map_err(|error| di_error(&error))
        };
        let chunk_size = size("chunk_size", defaults.chunk_size)?;
        if chunk_size < MIN_CHUNK_SIZE {
            return Err(invalid_configuration(format!(
                "The \"{path}chunk_size\" must be at least 64K (65536 bytes), got {chunk_size}."
            )));
        }
        if chunk_size > Uploader::MAX_CHUNK_SIZE {
            return Err(invalid_configuration(format!(
                "The \"{path}chunk_size\" cannot exceed {} bytes, got {chunk_size}.",
                Uploader::MAX_CHUNK_SIZE
            )));
        }
        let max_size = size("max_size", defaults.max_size)?;
        if max_size < 0 {
            return Err(invalid_configuration(format!(
                "The \"{path}max_size\" cannot be negative, got {max_size}."
            )));
        }
        Ok(Limits {
            chunk_size,
            max_size,
        })
    }

    fn limits(self) -> DiResult<Limits> {
        let defaults = Limits {
            chunk_size: 0,
            max_size: Uploader::DEFAULT_MAX_SIZE,
        };
        self.checked_limits("", defaults)
    }

    /// The storages, and the errors of a deployment that they do not fit.
    fn set_storages(self, builder: &mut ContainerBuilder) -> DiResult<()> {
        let local_storage = self.get("local_storage");
        let directory = local_storage
            .as_array()
            .and_then(|local| local.get(&Key::from("directory")))
            .cloned()
            .unwrap_or_default();
        let local = builder.get_definition(LOCAL_STORAGE)?;
        local.set_argument(0, directory);
        local.set_argument(1, self.get("temp_dir"));
        set_arguments(
            &local,
            [
                ("$completedPrefix", self.get("completed_prefix")),
                ("$lockFactory", Reference::new("lock.factory").into()),
            ],
        );

        let is_distributed = self.text("deployment") == "distributed";
        let backend = self.text("storage");
        if is_distributed && !self.get("shared_lock").is_truthy() {
            return Err(invalid_configuration(
                "A distributed UX Upload deployment requires \"ux_upload.shared_lock: true\" after configuring framework.lock with a shared store such as Redis, Doctrine DBAL or Semaphore.",
            ));
        }
        if is_distributed && backend == "local" {
            return Err(invalid_configuration(
                "A distributed UX Upload deployment cannot use \"storage: local\" because chunks and assembled files are node-local. Configure \"storage: flysystem\" with shared storage.",
            ));
        }
        if backend != "flysystem" {
            return Ok(());
        }
        let filesystem = self.text("flysystem_service");
        if filesystem.is_empty() {
            return Err(invalid_configuration(
                "You have set \"storage: flysystem\" but no \"flysystem_service\" was configured. Set \"ux_upload.flysystem_service\" to the ID of the Flysystem filesystem service to use (for example a service defined by league/flysystem-bundle). The filesystem is never selected by autowiring the \"League\\Flysystem\\FilesystemOperator\" type, because an application may configure several named filesystems.",
            ));
        }
        let storage = Definition::with_class(FLYSYSTEM_STORAGE);
        set_arguments(
            &storage,
            [
                ("$filesystem", Reference::new(filesystem).into()),
                (
                    "$assemblyTempDir",
                    format!("{}/flysystem-assembly", self.text("temp_dir")).into(),
                ),
                ("$completedPrefix", self.get("completed_prefix")),
                ("$lockFactory", Reference::new("lock.factory").into()),
            ],
        );
        builder.set_definition(FLYSYSTEM_STORAGE, storage)?;
        for interface in [STORAGE_INTERFACE, PRUNABLE_STORAGE_INTERFACE] {
            builder
                .set_alias(interface, FLYSYSTEM_STORAGE)?
                .set_public(true);
        }
        Ok(())
    }

    /// The default uploader, the named ones and their locator.
    fn set_uploaders(self, builder: &mut ContainerBuilder, limits: Limits) -> DiResult<()> {
        let is_lock_shared =
            self.text("deployment") == "single_node" || self.get("shared_lock").is_truthy();
        let level = UploaderLevel {
            global: self,
            is_lock_shared,
        };
        set_arguments(
            &builder.get_definition(UPLOADER)?,
            level.arguments("default", self, limits),
        );
        builder.set_alias("ux_upload.uploader.default", UPLOADER)?;
        let mut references = php_array! {
            "default" => Reference::new("ux_upload.uploader.default"),
        };
        let uploaders = self.get("uploaders");
        for (name, config) in uploaders.as_array().into_iter().flat_map(PhpArray::iter) {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            let empty = PhpArray::new();
            let config = Config(config.as_array().unwrap_or(&empty));
            let limits = config.checked_limits(&format!("uploaders.{name}."), limits)?;
            let definition = Definition::with_class(UPLOADER);
            definition.set_autowired(true);
            set_arguments(&definition, level.arguments(&name, config, limits));
            definition.set_argument("$lockFactory", Reference::new("lock.factory"));
            let id = format!("ux_upload.uploader.{name}");
            builder.set_definition(&id, definition)?;
            references.insert(name.as_str(), Reference::new(id).into());
        }
        let locator = Definition::new(Some(SERVICE_LOCATOR), php_array![references]);
        locator.add_tag("container.service_locator", PhpArray::new());
        builder.set_definition("ux_upload.uploaders", locator)?;
        Ok(())
    }

    /// The arguments of the controller, the form type and the tokens.
    fn set_endpoints(self, builder: &ContainerBuilder) -> DiResult<()> {
        let controller = builder.get_definition("ux_upload.controller.upload")?;
        let form_type = builder.get_definition("ux_upload.form.upload_type")?;
        for definition in [&controller, &form_type] {
            definition.set_argument("$allowAnonymous", self.get("allow_anonymous"));
        }
        if !self.get("rate_limiter").is_null() {
            let limiter = Reference::new(self.text("rate_limiter"));
            controller.set_argument("$initRateLimiter", limiter);
        }
        set_arguments(
            &builder.get_definition("ux_upload.token_handler")?,
            [
                ("$ttl", self.get("form_token_ttl")),
                ("$completedPrefix", self.get("completed_prefix")),
            ],
        );
        Ok(())
    }
}

/// What all uploaders have from the global configuration.
#[derive(Clone, Copy)]
struct UploaderLevel<'a> {
    global: Config<'a>,
    is_lock_shared: bool,
}

impl UploaderLevel<'_> {
    /// The arguments of the uploader `name`: its own options, else the
    /// global ones.
    fn arguments(
        self,
        name: &str,
        config: Config<'_>,
        limits: Limits,
    ) -> [(&'static str, Value); 10] {
        let option = |option| config.get_or(option, self.global.get(option));
        [
            ("$name", name.into()),
            ("$chunkSize", limits.chunk_size.into()),
            ("$parallelChunks", option("parallel_chunks")),
            ("$compressionEnabled", option("compression")),
            ("$maxSize", limits.max_size.into()),
            ("$allowedTypes", option("allowed_types")),
            ("$integrityAlgorithm", option("integrity_algorithm")),
            ("$completedTtl", option("completed_ttl")),
            ("$maxPendingPerOwner", option("max_pending_per_owner")),
            ("$distributedLockGuaranteed", self.is_lock_shared.into()),
        ]
    }
}

fn set_arguments<const N: usize>(definition: &Definition, arguments: [(&str, Value); N]) {
    for (name, value) in arguments {
        definition.set_argument(name, value);
    }
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// `isset($builder->getParameter('kernel.bundles')[$name])`.
fn has_bundle(builder: &ContainerBuilder, name: &str) -> DiResult<bool> {
    if !builder.has_parameter("kernel.bundles") {
        return Ok(false);
    }
    let bundles = builder.get_parameter("kernel.bundles")?;
    Ok(bundles
        .as_array()
        .and_then(|bundles| bundles.get(&Key::from(name)))
        .is_some_and(|class| !class.is_null()))
}

/// The signed-in user owns the uploads of an application with
/// `SecurityBundle`.
fn set_security_context_resolver(builder: &mut ContainerBuilder) -> DiResult<()> {
    let resolver = Definition::with_class(SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER);
    let security = Reference::with_behavior(SECURITY, InvalidBehavior::Null);
    resolver.set_argument("$security", security);
    builder.set_definition(SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER, resolver)?;
    builder
        .set_alias(
            UPLOAD_CONTEXT_RESOLVER_INTERFACE,
            SYMFONY_SECURITY_UPLOAD_CONTEXT_RESOLVER,
        )?
        .set_public(true);
    Ok(())
}

fn di_error(error: &Error) -> DiError {
    let thrown = error.to_thrown();
    DiError::new(
        ErrorKind::Other(thrown.class),
        thrown.message.to_string_lossy(),
    )
}

fn invalid_configuration(message: impl Into<String>) -> DiError {
    DiError::new(
        ErrorKind::Other(ConfigClass::InvalidConfiguration.name().to_owned()),
        message,
    )
}
