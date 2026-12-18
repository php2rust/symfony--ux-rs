//! Constructors of the `AssetMapper` services `StimulusTestKernel`'s
//! page uses, which symfony-rs does not register yet (as ux-toolkit's
//! `tests/preview/preview_kernel.rs` does for its preview kernel), on the
//! Rust ports of their classes: the asset mapper, its repository,
//! factories, compilers and config readers, the importmap config reader,
//! the remote package storage, the importmap generator and renderer,
//! twig-bridge's `ImportMapRuntime`, the dev server subscriber, and this
//! bundle's `AssetMapper` services (the UX package reader, the
//! controllers map generator, the auto-import locator and the loader
//! compiler).
//!
//! The compilers log nothing (PHP's log their warnings to the `logger`
//! service, a `NullLogger` here). The renderer has no `Packages`: the
//! kernel's `asset_mapper.importmap.renderer` is given `null` for them.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "container services are shared (Arc) and twig shares its runtimes (Rc), as PHP shares objects"
)]

use std::any::Any;
use std::fmt;
use std::rc::Rc;
use std::result::Result as StdResult;
use std::sync::{Arc, OnceLock};

use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_asset_mapper::asset_mapper_dev_server_subscriber::{
    self as dev_server_subscriber, AssetMapperDevServerSubscriber,
};
use symfony_asset_mapper::compiler::{
    AssetCompilerInterface, CssAssetUrlCompiler, JavaScriptImportPathCompiler, MissingImportMode,
    SourceMappingUrlsCompiler,
};
use symfony_asset_mapper::factory::{
    CachedMappedAssetFactory, MappedAssetFactory, MappedAssetFactoryInterface,
};
use symfony_asset_mapper::import_map::{
    ImportMapConfig, ImportMapConfigReader, ImportMapGenerator, ImportMapRenderer,
    RemotePackageStorage, RemotePackageStore,
};
use symfony_asset_mapper::path::{PublicAssetsPathResolver, PublicAssetsPathResolverInterface};
use symfony_asset_mapper::{
    AssetMapper, AssetMapperCompiler, AssetMapperInterface, AssetMapperRepository,
    CompiledAssetMapperConfig, CompiledAssetMapperConfigReader, MappedAsset, RepositoryOptions,
    Result as AssetMapperResult,
};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::Result;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_stimulus_bundle::asset_mapper::auto_import_locator::{
    AutoImportLocator, LocateAutoImport,
};
use symfony_stimulus_bundle::asset_mapper::controllers_map_generator::{
    ControllersMapGenerator, ControllersMapInterface,
};
use symfony_stimulus_bundle::asset_mapper::stimulus_loader_java_script_compiler::StimulusLoaderJavaScriptCompiler;
use symfony_stimulus_bundle::ux::ux_package_reader::UxPackageReader;
use symfony_twig_bridge::extension::import_map_extension::{ImportMapRendering, ImportMapRuntime};
use symfony_twig_bridge::service::RuntimeObject;
use twig::runtime_loader::Runtime;

const ASSET_MAPPER: &str = "Symfony\\Component\\AssetMapper\\AssetMapper";
const ASSET_MAPPER_REPOSITORY: &str = "Symfony\\Component\\AssetMapper\\AssetMapperRepository";
const ASSET_MAPPER_COMPILER: &str = "Symfony\\Component\\AssetMapper\\AssetMapperCompiler";
const MAPPED_ASSET_FACTORY: &str = "Symfony\\Component\\AssetMapper\\Factory\\MappedAssetFactory";
const CACHED_MAPPED_ASSET_FACTORY: &str =
    "Symfony\\Component\\AssetMapper\\Factory\\CachedMappedAssetFactory";
const PUBLIC_ASSETS_PATH_RESOLVER: &str =
    "Symfony\\Component\\AssetMapper\\Path\\PublicAssetsPathResolver";
const COMPILED_ASSET_MAPPER_CONFIG_READER: &str =
    "Symfony\\Component\\AssetMapper\\CompiledAssetMapperConfigReader";
const CSS_ASSET_URL_COMPILER: &str =
    "Symfony\\Component\\AssetMapper\\Compiler\\CssAssetUrlCompiler";
const SOURCE_MAPPING_URLS_COMPILER: &str =
    "Symfony\\Component\\AssetMapper\\Compiler\\SourceMappingUrlsCompiler";
const JAVA_SCRIPT_IMPORT_PATH_COMPILER: &str =
    "Symfony\\Component\\AssetMapper\\Compiler\\JavaScriptImportPathCompiler";
const IMPORT_MAP_CONFIG_READER: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapConfigReader";
const REMOTE_PACKAGE_STORAGE: &str =
    "Symfony\\Component\\AssetMapper\\ImportMap\\RemotePackageStorage";
const IMPORT_MAP_GENERATOR: &str = "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapGenerator";
const IMPORT_MAP_RENDERER: &str = "Symfony\\Component\\AssetMapper\\ImportMap\\ImportMapRenderer";
const UX_PACKAGE_READER: &str = "Symfony\\UX\\StimulusBundle\\Ux\\UxPackageReader";
const CONTROLLERS_MAP_GENERATOR: &str =
    "Symfony\\UX\\StimulusBundle\\AssetMapper\\ControllersMapGenerator";
const AUTO_IMPORT_LOCATOR: &str = "Symfony\\UX\\StimulusBundle\\AssetMapper\\AutoImportLocator";
const STIMULUS_LOADER_JAVA_SCRIPT_COMPILER: &str =
    "Symfony\\UX\\StimulusBundle\\AssetMapper\\StimulusLoaderJavaScriptCompiler";

/// A service whose object is a shared Rust value of any type.
#[derive(Clone)]
pub struct Service {
    class: &'static str,
    inner: Arc<dyn Any + Send + Sync>,
}

impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Service")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl Service {
    fn value<T: Any + Send + Sync>(class: &'static str, inner: T) -> Value {
        Value::new_object(Self {
            class,
            inner: Arc::new(inner),
        })
    }

    /// The Rust value of a service, if it is a `T`.
    pub fn of<T: Any + Clone>(value: &Value) -> Option<T> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .and_then(|service| service.inner.downcast_ref::<T>())
            .cloned()
    }
}

impl PhpObject for Service {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The asset mapper the `asset_mapper` service holds.
fn asset_mapper(value: &Value) -> Arc<dyn AssetMapperInterface> {
    let mapper: Arc<AssetMapper> = Service::of(value).expect("an asset mapper service");
    mapper
}

/// The `position`th constructor argument.
fn argument(arguments: &PhpArray, position: i64) -> Value {
    arguments
        .get(&Key::Int(position))
        .cloned()
        .unwrap_or(Value::Null)
}

/// The bytes of a string value.
fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// A string argument.
fn string(arguments: &PhpArray, position: i64) -> Vec<u8> {
    bytes(&argument(arguments, position))
}

/// A list argument of strings.
fn strings(arguments: &PhpArray, position: i64) -> Vec<Vec<u8>> {
    argument(arguments, position)
        .as_array()
        .map_or_else(Vec::new, |array| array.values().map(bytes).collect())
}

/// The values of a `tagged_iterator` argument.
fn values(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(array) => array.values().cloned().collect(),
        Value::Object(object) => {
            object
                .downcast_ref::<RewindableGenerator>()
                .map_or_else(Vec::new, |generator| {
                    generator
                        .get_iterator()
                        .map(|pair| pair.expect("a tagged service").1)
                        .collect()
                })
        }
        _ => Vec::new(),
    }
}

/// The importmap config reader the `asset_mapper.importmap.config_reader`
/// service holds.
fn import_map_config(value: &Value) -> Arc<dyn ImportMapConfig> {
    let reader: Arc<ImportMapConfigReader> =
        Service::of(value).expect("asset_mapper.importmap.config_reader");
    reader
}

/// The compilers of a `tagged_iterator('asset_mapper.compiler')`
/// argument, made on first use: the container cannot make the tagged
/// services while it makes `asset_mapper_compiler`. One compiler for
/// `AssetMapperCompiler` that runs each tagged compiler in order, as
/// `AssetMapperCompiler::compile()` does.
struct DeferredCompilers {
    iterator: Value,
    compilers: OnceLock<Vec<Arc<dyn AssetCompilerInterface>>>,
}

impl DeferredCompilers {
    fn compilers(&self) -> &[Arc<dyn AssetCompilerInterface>] {
        self.compilers.get_or_init(|| {
            values(&self.iterator)
                .iter()
                .map(|value| {
                    Service::of::<Arc<dyn AssetCompilerInterface>>(value)
                        .expect("an asset compiler service")
                })
                .collect()
        })
    }
}

impl AssetCompilerInterface for DeferredCompilers {
    fn supports(&self, asset: &MappedAsset) -> bool {
        self.compilers().iter().any(|c| c.supports(asset))
    }

    fn compile(
        &self,
        content: &[u8],
        asset: &MappedAsset,
        asset_mapper: &dyn AssetMapperInterface,
    ) -> AssetMapperResult<Vec<u8>> {
        let mut content = content.to_vec();
        for compiler in self.compilers() {
            if compiler.supports(asset) {
                content = compiler.compile(&content, asset, asset_mapper)?;
            }
        }
        Ok(content)
    }
}

/// The `asset_mapper.importmap.renderer` service, as `ImportMapRuntime`
/// renders with it.
struct SharedRenderer(Arc<ImportMapRenderer>);

impl ImportMapRendering for SharedRenderer {
    fn render(
        &self,
        entry_point: &[&[u8]],
        attributes: &PhpArray,
    ) -> StdResult<Vec<u8>, twig::Error> {
        ImportMapRendering::render(&*self.0, entry_point, attributes)
    }
}

/// The `missing_import_mode` option's value.
const fn missing_import_mode(mode: &[u8]) -> MissingImportMode {
    match mode {
        b"strict" => MissingImportMode::Strict,
        b"ignore" => MissingImportMode::Ignore,
        _ => MissingImportMode::Warn,
    }
}

/// A constructor of a run-time service.
type Constructor = fn(&PhpArray) -> Result<Value>;

/// The constructors of the asset mapper and of what it is made from.
const ASSET_MAPPER_CONSTRUCTORS: [(&str, Constructor); 10] = [
    (ASSET_MAPPER, |arguments| {
        let repository = Service::of::<Arc<AssetMapperRepository>>(&argument(arguments, 0))
            .expect("asset_mapper.repository");
        let factory = Service::of::<Arc<dyn MappedAssetFactoryInterface>>(&argument(arguments, 1))
            .expect("asset_mapper.mapped_asset_factory");
        let config = Service::of::<Arc<dyn CompiledAssetMapperConfig>>(&argument(arguments, 2))
            .expect("asset_mapper.compiled_asset_mapper_config_reader");
        Ok(Service::value(
            ASSET_MAPPER,
            Arc::new(AssetMapper::new(repository, factory, config)),
        ))
    }),
    (ASSET_MAPPER_REPOSITORY, |arguments| {
        let paths = argument(arguments, 0)
            .as_array()
            .map_or_else(Vec::new, |array| {
                array
                    .iter()
                    .map(|(path, namespace)| (path.bytes().as_ref().to_vec(), bytes(namespace)))
                    .collect()
            });
        let repository = AssetMapperRepository::with_options(
            paths,
            string(arguments, 1),
            RepositoryOptions {
                excluded_path_patterns: strings(arguments, 2),
                exclude_dot_files: argument(arguments, 3).is_truthy(),
                debug: argument(arguments, 4).is_truthy(),
            },
        );
        Ok(Service::value(
            ASSET_MAPPER_REPOSITORY,
            Arc::new(repository),
        ))
    }),
    (ASSET_MAPPER_COMPILER, |arguments| {
        let compilers: Vec<Arc<dyn AssetCompilerInterface>> = vec![Arc::new(DeferredCompilers {
            iterator: argument(arguments, 0),
            compilers: OnceLock::new(),
        })];
        let closure = Closure::from_value(&argument(arguments, 1))
            .expect("a service closure")
            .clone();
        let compiler = AssetMapperCompiler::new(
            compilers,
            Box::new(move || -> Arc<dyn AssetMapperInterface> {
                asset_mapper(&closure.invoke(&[]).expect("asset_mapper"))
            }),
        );
        Ok(Service::value(ASSET_MAPPER_COMPILER, Arc::new(compiler)))
    }),
    (MAPPED_ASSET_FACTORY, |arguments| {
        let resolver =
            Service::of::<Arc<dyn PublicAssetsPathResolverInterface>>(&argument(arguments, 0))
                .expect("asset_mapper.public_assets_path_resolver");
        let compiler = Service::of::<Arc<AssetMapperCompiler>>(&argument(arguments, 1))
            .expect("asset_mapper_compiler");
        let factory: Arc<dyn MappedAssetFactoryInterface> = Arc::new(MappedAssetFactory::new(
            resolver,
            compiler,
            string(arguments, 2),
        ));
        Ok(Service::value(MAPPED_ASSET_FACTORY, factory))
    }),
    (CACHED_MAPPED_ASSET_FACTORY, |arguments| {
        let inner = Service::of::<Arc<dyn MappedAssetFactoryInterface>>(&argument(arguments, 0))
            .expect(".inner");
        let factory: Arc<dyn MappedAssetFactoryInterface> =
            Arc::new(CachedMappedAssetFactory::new(
                inner,
                string(arguments, 1),
                argument(arguments, 2).is_truthy(),
            ));
        Ok(Service::value(CACHED_MAPPED_ASSET_FACTORY, factory))
    }),
    (PUBLIC_ASSETS_PATH_RESOLVER, |arguments| {
        let resolver: Arc<dyn PublicAssetsPathResolverInterface> =
            Arc::new(PublicAssetsPathResolver::new(&string(arguments, 0)));
        Ok(Service::value(PUBLIC_ASSETS_PATH_RESOLVER, resolver))
    }),
    (COMPILED_ASSET_MAPPER_CONFIG_READER, |arguments| {
        let reader: Arc<dyn CompiledAssetMapperConfig> =
            Arc::new(CompiledAssetMapperConfigReader::new(string(arguments, 0)));
        Ok(Service::value(COMPILED_ASSET_MAPPER_CONFIG_READER, reader))
    }),
    (CSS_ASSET_URL_COMPILER, |arguments| {
        let compiler: Arc<dyn AssetCompilerInterface> = Arc::new(CssAssetUrlCompiler::new(
            missing_import_mode(&string(arguments, 0)),
            None,
        ));
        Ok(Service::value(CSS_ASSET_URL_COMPILER, compiler))
    }),
    (SOURCE_MAPPING_URLS_COMPILER, |_| {
        let compiler: Arc<dyn AssetCompilerInterface> = Arc::new(SourceMappingUrlsCompiler::new());
        Ok(Service::value(SOURCE_MAPPING_URLS_COMPILER, compiler))
    }),
    (JAVA_SCRIPT_IMPORT_PATH_COMPILER, |arguments| {
        let compiler: Arc<dyn AssetCompilerInterface> =
            Arc::new(JavaScriptImportPathCompiler::new(
                import_map_config(&argument(arguments, 0)),
                missing_import_mode(&string(arguments, 1)),
                None,
            ));
        Ok(Service::value(JAVA_SCRIPT_IMPORT_PATH_COMPILER, compiler))
    }),
];

/// The constructors of the importmap's services and of the dev server
/// subscriber.
const IMPORT_MAP_CONSTRUCTORS: [(&str, Constructor); 5] = [
    (REMOTE_PACKAGE_STORAGE, |arguments| {
        let storage: Arc<dyn RemotePackageStore> =
            Arc::new(RemotePackageStorage::new(string(arguments, 0)));
        Ok(Service::value(REMOTE_PACKAGE_STORAGE, storage))
    }),
    (IMPORT_MAP_CONFIG_READER, |arguments| {
        let storage = Service::of::<Arc<dyn RemotePackageStore>>(&argument(arguments, 1))
            .expect("asset_mapper.importmap.remote_package_storage");
        Ok(Service::value(
            IMPORT_MAP_CONFIG_READER,
            Arc::new(ImportMapConfigReader::new(string(arguments, 0), storage)),
        ))
    }),
    (IMPORT_MAP_GENERATOR, |arguments| {
        let config = Service::of::<Arc<dyn CompiledAssetMapperConfig>>(&argument(arguments, 1))
            .expect("asset_mapper.compiled_asset_mapper_config_reader");
        Ok(Service::value(
            IMPORT_MAP_GENERATOR,
            Arc::new(ImportMapGenerator::new(
                asset_mapper(&argument(arguments, 0)),
                config,
                import_map_config(&argument(arguments, 2)),
            )),
        ))
    }),
    // `new ImportMapRenderer($importMapGenerator, $assetPackages,
    // $charset, $polyfillImportName, $scriptAttributes, $requestStack)`:
    // the kernel gives no packages; the request stack is only read for
    // the `Link` headers of a preload with symfony/web-link.
    (IMPORT_MAP_RENDERER, |arguments| {
        let generator = Service::of::<Arc<ImportMapGenerator>>(&argument(arguments, 0))
            .expect("asset_mapper.importmap.generator");
        let charset = String::from_utf8_lossy(&string(arguments, 2)).into_owned();
        let polyfill = match argument(arguments, 3) {
            Value::Bool(false) | Value::Null => None,
            name => Some(bytes(&name)),
        };
        let attributes = argument(arguments, 4)
            .as_array()
            .cloned()
            .unwrap_or_default();
        let renderer = ImportMapRenderer::new(generator, None, &charset, polyfill, attributes)
            .expect("the importmap renderer");
        Ok(Service::value(IMPORT_MAP_RENDERER, Arc::new(renderer)))
    }),
    (dev_server_subscriber::CLASS, |arguments| {
        let prefix = string(arguments, 1);
        let subscriber = AssetMapperDevServerSubscriber::new(
            asset_mapper(&argument(arguments, 0)),
            Some(&prefix),
            &[],
            None,
        );
        Ok(CallableObject::subscriber(Arc::new(subscriber)).into_value())
    }),
];

/// The constructors of twig-bridge's `ImportMapRuntime` and of this
/// bundle's `AssetMapper` services.
const RUNTIME_AND_STIMULUS_CONSTRUCTORS: [(&str, Constructor); 5] = [
    (ImportMapRuntime::CLASS, |arguments| {
        let renderer = Service::of::<Arc<ImportMapRenderer>>(&argument(arguments, 0))
            .expect("asset_mapper.importmap.renderer");
        Ok(RuntimeObject::value(ImportMapRuntime::CLASS, move || {
            let runtime: Runtime = Rc::new(ImportMapRuntime::new(Box::new(SharedRenderer(
                Arc::clone(&renderer),
            ))));
            Ok(runtime)
        }))
    }),
    (UX_PACKAGE_READER, |arguments| {
        let project_dir = String::from_utf8_lossy(&string(arguments, 0)).into_owned();
        Ok(Service::value(
            UX_PACKAGE_READER,
            UxPackageReader::new(project_dir),
        ))
    }),
    (AUTO_IMPORT_LOCATOR, |arguments| {
        let locator: Arc<dyn LocateAutoImport> = Arc::new(AutoImportLocator::new(
            import_map_config(&argument(arguments, 0)),
            asset_mapper(&argument(arguments, 1)),
        ));
        Ok(Service::value(AUTO_IMPORT_LOCATOR, locator))
    }),
    (CONTROLLERS_MAP_GENERATOR, |arguments| {
        let reader = Service::of::<UxPackageReader>(&argument(arguments, 1))
            .expect("stimulus.asset_mapper.ux_package_reader");
        let locator = Service::of::<Arc<dyn LocateAutoImport>>(&argument(arguments, 4));
        let generator: Arc<dyn ControllersMapInterface> = Arc::new(ControllersMapGenerator::new(
            asset_mapper(&argument(arguments, 0)),
            reader,
            strings(arguments, 2),
            string(arguments, 3),
            locator,
        ));
        Ok(Service::value(CONTROLLERS_MAP_GENERATOR, generator))
    }),
    (STIMULUS_LOADER_JAVA_SCRIPT_COMPILER, |arguments| {
        let generator = Service::of::<Arc<dyn ControllersMapInterface>>(&argument(arguments, 0))
            .expect("stimulus.asset_mapper.controllers_map_generator");
        let compiler: Arc<dyn AssetCompilerInterface> = Arc::new(
            StimulusLoaderJavaScriptCompiler::new(generator, argument(arguments, 1).is_truthy()),
        );
        Ok(Service::value(
            STIMULUS_LOADER_JAVA_SCRIPT_COMPILER,
            compiler,
        ))
    }),
];

/// Declares the constructors of the services.
pub fn register_classes(registry: &mut ClassRegistry) {
    for (class, constructor) in ASSET_MAPPER_CONSTRUCTORS
        .into_iter()
        .chain(IMPORT_MAP_CONSTRUCTORS)
        .chain(RUNTIME_AND_STIMULUS_CONSTRUCTORS)
    {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
