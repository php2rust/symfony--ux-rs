//! The objects of the bundle's run-time services and their constructors.
//!
//! The kit factory, the synchronizers and the local registry are Rust
//! values shared by the container ([`ServiceObject`]). The registry
//! factory keeps its service locator and the GitHub registry its
//! constructor arguments, and build the Rust value when it is used. Twig
//! environments and the component factories that render with them are
//! bound to a thread: the kit context runner and the component
//! documentation parser keep the `twig` (and component factory) services,
//! and build their Rust value on the calling thread
//! ([`KitContextRunnerObject::runner`],
//! [`ComponentDocParserObject::parser`]).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::fmt::Debug;
use std::rc::Rc;
use std::result::Result as StdResult;
use std::sync::Arc;

use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_console::ConsoleError;
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_filesystem::Filesystem;
use symfony_http_client::HttpClientInterface;
use symfony_http_client::dependency_injection::services::HttpClientObject;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_twig_component::dependency_injection::service_objects::component_factory_of;

use crate::command::{
    CreateKitCommand, DebugKitCommand, InstallCommand, create_kit_command, debug_kit_command,
    install_command,
};
use crate::component::component_doc_parser::ComponentDocParser;
use crate::dependency_injection::asset_mapper_objects::{
    IMPORT_MAP_CONFIG_READER, ImportMapConfigObject, REMOTE_PACKAGE_STORAGE,
    RemotePackageStoreObject, SharedImportMapConfig,
};
use crate::exception::{Error, Result};
use crate::installer::InstallationDirectories;
use crate::kit::{KitContextRunner, KitFactory, KitSynchronizer};
use crate::preview::preview_assets_cache_warmer::PreviewAssetsCacheWarmer;
use crate::preview::preview_import_map_config_reader::PreviewImportMapConfigReader;
use crate::preview::{ImportMapAliases, PreviewAssetsGenerator, PreviewKitRegistry};
use crate::recipe::recipe_synchronizer::RecipeSynchronizer;
use crate::registry::{GitHubRegistry, LocalRegistry, RegistryFactory, RegistryInterface, Type};

/// `Symfony\UX\Toolkit\Registry\RegistryFactory`.
pub const REGISTRY_FACTORY: &str = "Symfony\\UX\\Toolkit\\Registry\\RegistryFactory";
/// `Symfony\UX\Toolkit\Registry\LocalRegistry`.
pub const LOCAL_REGISTRY: &str = "Symfony\\UX\\Toolkit\\Registry\\LocalRegistry";
/// `Symfony\UX\Toolkit\Registry\GitHubRegistry`.
pub const GIT_HUB_REGISTRY: &str = "Symfony\\UX\\Toolkit\\Registry\\GitHubRegistry";
/// `Symfony\UX\Toolkit\Kit\KitFactory`.
pub const KIT_FACTORY: &str = "Symfony\\UX\\Toolkit\\Kit\\KitFactory";
/// `Symfony\UX\Toolkit\Kit\KitSynchronizer`.
pub const KIT_SYNCHRONIZER: &str = "Symfony\\UX\\Toolkit\\Kit\\KitSynchronizer";
/// `Symfony\UX\Toolkit\Kit\KitContextRunner`.
pub const KIT_CONTEXT_RUNNER: &str = "Symfony\\UX\\Toolkit\\Kit\\KitContextRunner";
/// `Symfony\UX\Toolkit\Recipe\RecipeSynchronizer`.
pub const RECIPE_SYNCHRONIZER: &str = "Symfony\\UX\\Toolkit\\Recipe\\RecipeSynchronizer";
/// `Symfony\UX\Toolkit\Component\ComponentDocParser`.
pub const COMPONENT_DOC_PARSER: &str = "Symfony\\UX\\Toolkit\\Component\\ComponentDocParser";
/// `Symfony\UX\Toolkit\Installer\InstallationDirectories`.
pub const INSTALLATION_DIRECTORIES: &str =
    "Symfony\\UX\\Toolkit\\Installer\\InstallationDirectories";
/// `Symfony\UX\Toolkit\Preview\PreviewKitRegistry`.
pub const PREVIEW_KIT_REGISTRY: &str = "Symfony\\UX\\Toolkit\\Preview\\PreviewKitRegistry";
/// `Symfony\UX\Toolkit\Preview\PreviewAssetsGenerator`.
pub const PREVIEW_ASSETS_GENERATOR: &str = "Symfony\\UX\\Toolkit\\Preview\\PreviewAssetsGenerator";
/// `Symfony\UX\Toolkit\Preview\PreviewAssetsCacheWarmer`.
pub const PREVIEW_ASSETS_CACHE_WARMER: &str =
    "Symfony\\UX\\Toolkit\\Preview\\PreviewAssetsCacheWarmer";
/// `Symfony\UX\Toolkit\Preview\PreviewImportAliasCompiler`.
pub const PREVIEW_IMPORT_ALIAS_COMPILER: &str =
    "Symfony\\UX\\Toolkit\\Preview\\PreviewImportAliasCompiler";
/// `Symfony\UX\Toolkit\Preview\PreviewImportMapConfigReader`.
pub const PREVIEW_IMPORT_MAP_CONFIG_READER: &str =
    "Symfony\\UX\\Toolkit\\Preview\\PreviewImportMapConfigReader";
/// `Symfony\Component\HttpKernel\CacheWarmer\CacheWarmerInterface`.
const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";

/// `Symfony\UX\Toolkit\Registry\RegistryInterface`.
const REGISTRY_INTERFACE: &str = "Symfony\\UX\\Toolkit\\Registry\\RegistryInterface";

/// A service whose object is a Rust value shared by the container.
#[derive(Debug, Clone)]
pub struct ServiceObject<T> {
    class: &'static str,
    /// The Rust value.
    pub inner: Arc<T>,
}

impl<T: Debug + Send + Sync + 'static> ServiceObject<T> {
    /// `inner` as a PHP object of the class `class`.
    #[must_use]
    pub fn value(class: &'static str, inner: T) -> Value {
        Value::Object(new_object(Self {
            class,
            inner: Arc::new(inner),
        }))
    }

    /// The Rust value of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<T>> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.inner))
    }
}

impl<T: Debug + Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [LOCAL_REGISTRY, GIT_HUB_REGISTRY].contains(&self.class)
            && class
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(REGISTRY_INTERFACE)
    }
}

/// The [`INSTALLATION_DIRECTORIES`] argument of the `ux:install` command.
pub type InstallationDirectoriesObject = ServiceObject<InstallationDirectories>;
/// The `.ux_toolkit.kit.kit_factory` service.
pub type KitFactoryObject = ServiceObject<KitFactory>;
/// The `.ux_toolkit.kit.kit_synchronizer` service.
pub type KitSynchronizerObject = ServiceObject<KitSynchronizer>;
/// The `.ux_toolkit.recipe.recipe_synchronizer` service.
pub type RecipeSynchronizerObject = ServiceObject<RecipeSynchronizer>;
/// The `.ux_toolkit.registry.local` service.
pub type LocalRegistryObject = ServiceObject<LocalRegistry>;
/// The `.ux_toolkit.preview.kit_registry` service.
pub type PreviewKitRegistryObject = ServiceObject<PreviewKitRegistry>;
/// The `.ux_toolkit.preview.assets_generator` service.
pub type PreviewAssetsGeneratorObject = ServiceObject<PreviewAssetsGenerator>;

/// The `.ux_toolkit.preview.cache_warmer` service: a
/// `CacheWarmerInterface` the kernel calls by method name.
#[derive(Debug, Clone)]
pub struct PreviewAssetsCacheWarmerObject {
    /// The Rust value.
    pub inner: Arc<PreviewAssetsCacheWarmer>,
}

impl PhpObject for PreviewAssetsCacheWarmerObject {
    fn class(&self) -> &str {
        PREVIEW_ASSETS_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            CACHE_WARMER_INTERFACE,
            "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["isOptional".to_owned(), "warmUp".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<StdResult<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "isoptional" => Some(Ok(Value::Bool(self.inner.is_optional()))),
            "warmup" => {
                let string = |position: usize| {
                    arguments
                        .get(position)
                        .and_then(Value::to_php_string)
                        .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
                };
                let cache_dir = string(0).unwrap_or_default();
                let build_dir = string(1);
                Some(
                    self.inner
                        .warm_up(&cache_dir, build_dir.as_deref())
                        .map(|files| {
                            Value::Array(PhpArray::list(files.into_iter().map(Value::from)))
                        })
                        .map_err(|e| {
                            Thrown::new(e.class().name(), PhpString::from(e.message()), 0)
                        }),
                )
            }
            _ => None,
        }
    }
}

/// A service that keeps its constructor arguments: the registry factory
/// (its service locator), the GitHub registry, the kit context runner and
/// the component documentation parser.
#[derive(Debug, Clone)]
pub struct ArgumentsObject {
    class: &'static str,
    arguments: PhpArray,
}

impl ArgumentsObject {
    fn value(class: &'static str, arguments: &PhpArray) -> Value {
        Value::Object(new_object(Self {
            class,
            arguments: arguments.clone(),
        }))
    }

    fn of<'a>(value: &'a Value, class: &str) -> Option<&'a Self> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .filter(|object| object.class == class)
    }

    fn argument(&self, position: i64) -> Value {
        self.arguments
            .get(&Key::Int(position))
            .cloned()
            .unwrap_or_default()
    }
}

impl PhpObject for ArgumentsObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class == GIT_HUB_REGISTRY
            && class
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(REGISTRY_INTERFACE)
    }
}

/// The `ux_toolkit.kit.kit_context_runner` service.
#[derive(Debug, Clone, Copy)]
pub struct KitContextRunnerObject;

impl KitContextRunnerObject {
    /// The runner of the service `value` holds, built on this thread: on
    /// this thread's environment of its `twig` service, with a factory
    /// that shares its settings with the factories of its component
    /// factory service.
    ///
    /// # Errors
    ///
    /// When `value` is not that service, or what building the environment
    /// or the factory throws.
    pub fn runner(value: &Value) -> StdResult<KitContextRunner, twig::Error> {
        let service = ArgumentsObject::of(value, KIT_CONTEXT_RUNNER)
            .ok_or_else(|| type_error(KIT_CONTEXT_RUNNER, value))?;
        let twig = environment(&service.argument(0))?;
        let component_factory = component_factory_of(&service.argument(1))?;
        Ok(KitContextRunner::new(twig, component_factory))
    }
}

/// The `ux_toolkit.component.component_doc_parser` service.
#[derive(Debug, Clone, Copy)]
pub struct ComponentDocParserObject;

impl ComponentDocParserObject {
    /// The parser of the service `value` holds, built on this thread's
    /// environment of its `twig` service.
    ///
    /// # Errors
    ///
    /// When `value` is not that service, or what building the environment
    /// throws.
    pub fn parser(value: &Value) -> StdResult<ComponentDocParser, twig::Error> {
        let service = ArgumentsObject::of(value, COMPONENT_DOC_PARSER)
            .ok_or_else(|| type_error(COMPONENT_DOC_PARSER, value))?;
        Ok(ComponentDocParser::new(Some(environment(
            &service.argument(0),
        )?)))
    }
}

/// The `.ux_toolkit.registry.registry_factory` service.
#[derive(Debug, Clone, Copy)]
pub struct RegistryFactoryObject;

impl RegistryFactoryObject {
    /// The factory of the service `value` holds, with the registries of its
    /// service locator.
    ///
    /// # Errors
    ///
    /// When `value` is not that service, or a registry cannot be made.
    pub fn factory(value: &Value) -> Result<RegistryFactory> {
        let service = ArgumentsObject::of(value, REGISTRY_FACTORY)
            .ok_or_else(|| Error::runtime(format!("A {REGISTRY_FACTORY} service was expected.")))?;
        let locator = service.argument(0);
        let mut registries: Vec<(Type, Box<dyn RegistryInterface>)> = Vec::new();
        for r#type in [Type::Local, Type::GitHub] {
            let registry = locator
                .as_object()
                .and_then(|object| object.call_method("get", &[Value::from(r#type.value())]))
                .unwrap_or_else(|| {
                    Err(Thrown::new(
                        "Error",
                        PhpString::from("Call to a member function get() on a non-object"),
                        0,
                    ))
                })
                .map_err(|thrown| {
                    Error::runtime(String::from_utf8_lossy(thrown.message.as_bytes()).into_owned())
                })?;
            registries.push((r#type, registry_of(&registry)?));
        }
        Ok(RegistryFactory::new(registries))
    }
}

/// The registry a registry service holds.
fn registry_of(value: &Value) -> Result<Box<dyn RegistryInterface>> {
    if let Some(local) = LocalRegistryObject::of(value) {
        return Ok(Box::new(LocalRegistry::clone(&local)));
    }
    if let Some(service) = ArgumentsObject::of(value, GIT_HUB_REGISTRY) {
        let kit_factory = KitFactoryObject::of(&service.argument(0)).unwrap_or_default();
        let http_client = match service.argument(2) {
            Value::Null => None,
            client => Some(Arc::new(HttpClientObject::of(&client).ok_or_else(|| {
                Error::runtime(format!(
                    "An HTTP client service was expected, {} given.",
                    client.debug_type()
                ))
            })?) as Arc<dyn HttpClientInterface>),
        };
        return Ok(Box::new(GitHubRegistry::new(
            KitFactory::clone(&kit_factory),
            Filesystem::new(),
            http_client,
        )?));
    }
    Err(Error::runtime(format!(
        "A registry service was expected, {} given.",
        value.debug_type()
    )))
}

/// This thread's environment of a `twig` service.
fn environment(value: &Value) -> StdResult<Rc<twig::Environment>, twig::Error> {
    EnvironmentObject::of(value)
        .ok_or_else(|| type_error("Twig\\Environment", value))?
        .environment()
}

/// PHP's `TypeError` for a service of the wrong class.
fn type_error(class: &str, value: &Value) -> twig::Error {
    twig::Error::exception(
        "TypeError",
        format!(
            "A {class} service was expected, {} given.",
            value.debug_type()
        ),
    )
}

/// The key => string pairs of an array argument.
fn string_pairs(value: Option<&Value>) -> Vec<(Vec<u8>, Vec<u8>)> {
    value
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |array| {
            array
                .iter()
                .map(|(key, value)| {
                    (
                        key.bytes().as_ref().to_vec(),
                        value
                            .to_php_string()
                            .map_or_else(Vec::new, |s| s.as_bytes().to_vec()),
                    )
                })
                .collect()
        })
}

/// The aliases of an `$importMapAliases` argument.
pub fn import_map_aliases(value: Option<&Value>) -> ImportMapAliases {
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
    value
        .and_then(Value::as_array)
        .map_or_else(ImportMapAliases::new, |kits| {
            kits.iter()
                .map(|(kit, aliases)| {
                    let aliases = string_pairs(Some(aliases))
                        .into_iter()
                        .map(|(package, alias)| (text(package), text(alias)))
                        .collect();
                    (text(kit.bytes().as_ref().to_vec()), aliases)
                })
                .collect()
        })
}

/// PHP's `TypeError` for a constructor argument that is not a service of
/// the class `class`.
fn service_error(class: &str, value: Option<&Value>) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "A {class} service was expected, {} given.",
            value.map_or_else(|| "null".to_owned(), Value::debug_type)
        ),
    )
}

/// `new InstallationDirectories($componentsDir, $componentsSubdirectory,
/// $controllersDir, $controllersSubdirectory)`.
fn new_installation_directories(arguments: &PhpArray) -> DiResult<Value> {
    let text = |i: i64| {
        arguments
            .get(&Key::Int(i))
            .filter(|value| !value.is_null())
            .map(|value| {
                String::from_utf8_lossy(&value.to_php_string().unwrap_or_default()).into_owned()
            })
    };
    InstallationDirectories::new(
        &text(0).unwrap_or_default(),
        text(1).as_deref(),
        &text(2).unwrap_or_default(),
        text(3).as_deref(),
    )
    .map(|directories| InstallationDirectoriesObject::value(INSTALLATION_DIRECTORIES, directories))
    .map_err(|e| DiError::new(ErrorKind::Other(e.class().name().to_owned()), e.message()))
}

/// A console command service.
fn command(command: StdResult<Command, ConsoleError>) -> DiResult<Value> {
    command
        .map(|command| SharedCommand::new(command).to_value())
        .map_err(|e| DiError::new(ErrorKind::Other(e.class().to_owned()), e.message()))
}

/// `new InstallCommand($registryFactory, $filesystem, $directories)`.
fn new_install_command(arguments: &PhpArray) -> DiResult<Value> {
    let registry_factory =
        RegistryFactoryObject::factory(arguments.get(&Key::Int(0)).unwrap_or(&Value::Null))
            .map_err(|e| {
                DiError::new(ErrorKind::Other(e.class().name().to_owned()), e.message())
            })?;
    let directories = arguments
        .get(&Key::Int(2))
        .and_then(InstallationDirectoriesObject::of)
        .ok_or_else(|| service_error(INSTALLATION_DIRECTORIES, arguments.get(&Key::Int(2))))?;
    command(InstallCommand::command(
        registry_factory,
        Filesystem::new(),
        InstallationDirectories::clone(&directories),
    ))
}

/// A constructor of a run-time service.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
#[expect(
    clippy::too_many_lines,
    reason = "one table of the constructors of the bundle's services"
)]
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 16] = [
        (INSTALLATION_DIRECTORIES, new_installation_directories),
        (install_command::CLASS, new_install_command),
        (create_kit_command::CLASS, |_| {
            command(CreateKitCommand::command(Filesystem::new()))
        }),
        (debug_kit_command::CLASS, |arguments| {
            let kit_factory = arguments
                .get(&Key::Int(0))
                .and_then(KitFactoryObject::of)
                .map_or_else(KitFactory::default, |f| KitFactory::clone(&f));
            command(DebugKitCommand::command(kit_factory))
        }),
        (KIT_FACTORY, |arguments| {
            let synchronizer = arguments
                .get(&Key::Int(1))
                .and_then(KitSynchronizerObject::of)
                .map_or_else(KitSynchronizer::default, |s| KitSynchronizer::clone(&s));
            Ok(KitFactoryObject::value(
                KIT_FACTORY,
                KitFactory::new(Filesystem::new(), synchronizer),
            ))
        }),
        (KIT_SYNCHRONIZER, |arguments| {
            let recipe_synchronizer = arguments
                .get(&Key::Int(1))
                .and_then(RecipeSynchronizerObject::of)
                .map_or_else(RecipeSynchronizer::default, |s| *s);
            Ok(KitSynchronizerObject::value(
                KIT_SYNCHRONIZER,
                KitSynchronizer::new(Filesystem::new(), recipe_synchronizer),
            ))
        }),
        (RECIPE_SYNCHRONIZER, |_| {
            Ok(RecipeSynchronizerObject::value(
                RECIPE_SYNCHRONIZER,
                RecipeSynchronizer,
            ))
        }),
        (LOCAL_REGISTRY, |arguments| {
            let kit_factory = arguments
                .get(&Key::Int(0))
                .and_then(KitFactoryObject::of)
                .map_or_else(KitFactory::default, |f| KitFactory::clone(&f));
            Ok(LocalRegistryObject::value(
                LOCAL_REGISTRY,
                LocalRegistry::new(kit_factory, Filesystem::new()),
            ))
        }),
        (GIT_HUB_REGISTRY, |arguments| {
            Ok(ArgumentsObject::value(GIT_HUB_REGISTRY, arguments))
        }),
        (REGISTRY_FACTORY, |arguments| {
            Ok(ArgumentsObject::value(REGISTRY_FACTORY, arguments))
        }),
        (KIT_CONTEXT_RUNNER, |arguments| {
            Ok(ArgumentsObject::value(KIT_CONTEXT_RUNNER, arguments))
        }),
        (COMPONENT_DOC_PARSER, |arguments| {
            Ok(ArgumentsObject::value(COMPONENT_DOC_PARSER, arguments))
        }),
        (PREVIEW_KIT_REGISTRY, |arguments| {
            let kit_factory = arguments
                .get(&Key::Int(0))
                .and_then(KitFactoryObject::of)
                .map_or_else(KitFactory::default, |f| KitFactory::clone(&f));
            let kit_dirs = string_pairs(arguments.get(&Key::Int(1)))
                .into_iter()
                .map(|(name, dir)| {
                    (
                        String::from_utf8_lossy(&name).into_owned(),
                        String::from_utf8_lossy(&dir).into_owned(),
                    )
                })
                .collect();
            Ok(PreviewKitRegistryObject::value(
                PREVIEW_KIT_REGISTRY,
                PreviewKitRegistry::new(kit_factory, kit_dirs),
            ))
        }),
        (PREVIEW_ASSETS_GENERATOR, |arguments| {
            let storage = arguments
                .get(&Key::Int(0))
                .and_then(RemotePackageStoreObject::of)
                .ok_or_else(|| {
                    service_error(REMOTE_PACKAGE_STORAGE, arguments.get(&Key::Int(0)))
                })?;
            let config_reader = arguments
                .get(&Key::Int(2))
                .and_then(ImportMapConfigObject::of)
                .ok_or_else(|| {
                    service_error(IMPORT_MAP_CONFIG_READER, arguments.get(&Key::Int(2)))
                })?;
            Ok(PreviewAssetsGeneratorObject::value(
                PREVIEW_ASSETS_GENERATOR,
                PreviewAssetsGenerator::new(
                    Box::new(storage),
                    Filesystem::new(),
                    Box::new(config_reader),
                    import_map_aliases(arguments.get(&Key::Int(3))),
                ),
            ))
        }),
        (PREVIEW_ASSETS_CACHE_WARMER, |arguments| {
            let kit_registry = arguments
                .get(&Key::Int(0))
                .and_then(PreviewKitRegistryObject::of)
                .ok_or_else(|| service_error(PREVIEW_KIT_REGISTRY, arguments.get(&Key::Int(0))))?;
            let generator = arguments
                .get(&Key::Int(1))
                .and_then(PreviewAssetsGeneratorObject::of)
                .ok_or_else(|| {
                    service_error(PREVIEW_ASSETS_GENERATOR, arguments.get(&Key::Int(1)))
                })?;
            let output_dir = arguments
                .get(&Key::Int(3))
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |s| {
                    String::from_utf8_lossy(s.as_bytes()).into_owned()
                });
            Ok(Value::Object(new_object(PreviewAssetsCacheWarmerObject {
                inner: Arc::new(PreviewAssetsCacheWarmer::new(
                    kit_registry,
                    generator,
                    Filesystem::new(),
                    output_dir,
                )),
            })))
        }),
        (PREVIEW_IMPORT_MAP_CONFIG_READER, |arguments| {
            let inner = arguments
                .get(&Key::Int(0))
                .and_then(ImportMapConfigObject::of)
                .ok_or_else(|| {
                    service_error(IMPORT_MAP_CONFIG_READER, arguments.get(&Key::Int(0)))
                })?;
            let entrypoints = string_pairs(arguments.get(&Key::Int(1)));
            Ok(ImportMapConfigObject::value(
                PREVIEW_IMPORT_MAP_CONFIG_READER,
                SharedImportMapConfig(Arc::new(PreviewImportMapConfigReader::new(
                    Box::new(inner),
                    entrypoints,
                ))),
            ))
        }),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
