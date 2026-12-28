//! tests/Fixtures/PreviewKernel.php (`FrameworkBundle`, `TwigBundle`,
//! `TwigComponentBundle`, the Tailwind bundle when `with_tailwind` and
//! `UXToolkitBundle`), on the classes PHP declared when
//! `data/preview_kernel.json` was recorded
//! (`scripts/record.sh toolkit-preview-kernel`).
//!
//! symfony-rs builds no run-time `AssetMapper` services: the constructors
//! of the services the preview uses (the asset mapper, its repository,
//! factories, compilers and config readers, the importmap config reader
//! and the remote package storage) are here, on the Rust ports of their
//! classes. The importmap config reader and the remote package storage
//! are the objects of the crate's `asset_mapper_objects`, which the
//! preview's constructors read back. The CSS and JavaScript compilers
//! log nothing (PHP's log their warnings to the `logger` service).
//!
//! Upstream: symfony/ux-toolkit tests/Fixtures/PreviewKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles, services and the class registry (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash as _, Hasher as _};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use php_value::{Key, PhpArray, PhpObject, Value, php_array};
use serde_json::Value as Json;
use symfony_asset_mapper::compiler::{
    AssetCompilerInterface, CssAssetUrlCompiler, JavaScriptImportPathCompiler, MissingImportMode,
    SourceMappingUrlsCompiler,
};
use symfony_asset_mapper::factory::{
    CachedMappedAssetFactory, MappedAssetFactory, MappedAssetFactoryInterface,
};
use symfony_asset_mapper::import_map::{ImportMapConfigReader, RemotePackageStorage};
use symfony_asset_mapper::path::{PublicAssetsPathResolver, PublicAssetsPathResolverInterface};
use symfony_asset_mapper::{
    AssetMapper, AssetMapperCompiler, AssetMapperInterface, AssetMapperRepository,
    CompiledAssetMapperConfig, CompiledAssetMapperConfigReader, MappedAsset, RepositoryOptions,
    Result as AssetMapperResult,
};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::recorded_classes;
use symfony_dotenv::Globals;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::test::TestKernel;
use symfony_http_kernel::kernel::Kernel;
use symfony_twig_bundle::TwigBundle;
use symfony_ux_toolkit::dependency_injection::asset_mapper_objects::{
    IMPORT_MAP_CONFIG_READER, ImportMapConfigObject, REMOTE_PACKAGE_STORAGE,
    RemotePackageStoreObject, SharedImportMapConfig, SharedRemotePackageStore,
};
use symfony_ux_toolkit::dependency_injection::service_objects::{
    PREVIEW_IMPORT_ALIAS_COMPILER, import_map_aliases,
};
use symfony_ux_toolkit::preview::PreviewImportAliasCompiler;
use symfony_ux_toolkit::ux_toolkit_bundle::UxToolkitBundle;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;
use tailwind_bundle::SymfonycastsTailwindBundle;
use tailwind_bundle::dependency_injection::service_objects::{
    TailwindCssAssetCompilerObject, register_classes as tailwind_bundle_classes,
};

use crate::test_kernel::{PROJECT_DIR, ROOT, install, register_run_time_classes};

pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/preview_kernel.json"))
        .expect("data/preview_kernel.json")
});

/// `PreviewKernel::class`.
pub const KERNEL_CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Fixtures\\PreviewKernel";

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

/// The compiler a compiler service holds.
fn compiler(value: &Value) -> Arc<dyn AssetCompilerInterface> {
    if let Some(compiler) = TailwindCssAssetCompilerObject::of(value) {
        return compiler;
    }
    Service::of::<Arc<dyn AssetCompilerInterface>>(value).expect("an asset compiler service")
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
        self.compilers
            .get_or_init(|| values(&self.iterator).iter().map(compiler).collect())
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

/// The asset mapper the `asset_mapper` service holds.
pub fn asset_mapper(value: &Value) -> Arc<AssetMapper> {
    Service::of::<Arc<AssetMapper>>(value).expect("an asset mapper service")
}

/// A constructor of a run-time service.
type Constructor = fn(&PhpArray) -> Result<Value>;

/// Declares the constructors of the `AssetMapper` services.
#[expect(
    clippy::too_many_lines,
    reason = "one table of the constructors of the AssetMapper services"
)]
fn asset_mapper_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 13] = [
        (ASSET_MAPPER, |arguments| {
            let repository = Service::of::<Arc<AssetMapperRepository>>(&argument(arguments, 0))
                .expect("asset_mapper.repository");
            let factory =
                Service::of::<Arc<dyn MappedAssetFactoryInterface>>(&argument(arguments, 1))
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
            let compilers: Vec<Arc<dyn AssetCompilerInterface>> =
                vec![Arc::new(DeferredCompilers {
                    iterator: argument(arguments, 0),
                    compilers: OnceLock::new(),
                })];
            let closure = Closure::from_value(&argument(arguments, 1))
                .expect("a service closure")
                .clone();
            let compiler = AssetMapperCompiler::new(
                compilers,
                Box::new(move || Ok(asset_mapper(&closure.invoke(&[]).expect("asset_mapper")))),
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
            let inner =
                Service::of::<Arc<dyn MappedAssetFactoryInterface>>(&argument(arguments, 0))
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
            let compiler: Arc<dyn AssetCompilerInterface> =
                Arc::new(SourceMappingUrlsCompiler::new());
            Ok(Service::value(SOURCE_MAPPING_URLS_COMPILER, compiler))
        }),
        (JAVA_SCRIPT_IMPORT_PATH_COMPILER, |arguments| {
            let reader = ImportMapConfigObject::of(&argument(arguments, 0))
                .expect("asset_mapper.importmap.config_reader");
            let compiler: Arc<dyn AssetCompilerInterface> =
                Arc::new(JavaScriptImportPathCompiler::new(
                    Arc::new(reader),
                    missing_import_mode(&string(arguments, 1)),
                    None,
                ));
            Ok(Service::value(JAVA_SCRIPT_IMPORT_PATH_COMPILER, compiler))
        }),
        (PREVIEW_IMPORT_ALIAS_COMPILER, |arguments| {
            let compiler: Arc<dyn AssetCompilerInterface> = Arc::new(
                PreviewImportAliasCompiler::new(import_map_aliases(arguments.get(&Key::Int(0)))),
            );
            Ok(Service::value(PREVIEW_IMPORT_ALIAS_COMPILER, compiler))
        }),
        (IMPORT_MAP_CONFIG_READER, |arguments| {
            let storage = RemotePackageStoreObject::of(&argument(arguments, 1))
                .expect("asset_mapper.importmap.remote_package_storage");
            Ok(ImportMapConfigObject::value(
                IMPORT_MAP_CONFIG_READER,
                SharedImportMapConfig(Arc::new(ImportMapConfigReader::new(
                    string(arguments, 0),
                    Arc::new(storage),
                ))),
            ))
        }),
        (REMOTE_PACKAGE_STORAGE, |arguments| {
            Ok(RemotePackageStoreObject::value(
                REMOTE_PACKAGE_STORAGE,
                SharedRemotePackageStore(Arc::new(RemotePackageStorage::new(string(arguments, 0)))),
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

/// The `missing_import_mode` option's value.
const fn missing_import_mode(mode: &[u8]) -> MissingImportMode {
    match mode {
        b"strict" => MissingImportMode::Strict,
        b"ignore" => MissingImportMode::Ignore,
        _ => MissingImportMode::Warn,
    }
}

/// The classes PHP declared, with the Rust constructors of the classes
/// the kernel's boot creates and of the services the tests use.
fn classes() -> ClassRegistry {
    let classes: Json = serde_json::from_str(
        &DATA["classes"]
            .to_string()
            .replace("ROOT/project", &PROJECT_DIR),
    )
    .expect("classes");
    let mut registry = recorded_classes::registry(&classes, &ROOT);
    register_run_time_classes(&mut registry);
    tailwind_bundle_classes(&mut registry);
    asset_mapper_classes(&mut registry);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    registry
}

/// `final class PreviewKernel extends BaseKernel { use MicroKernelTrait; }`.
pub struct PreviewKernel {
    classes: Arc<ClassRegistry>,
    project_dir: String,
    /// `$preview`: `true`, `false`, a string or the options.
    preview: Value,
    with_tailwind: bool,
}

impl MicroKernelSubclass for PreviewKernel {
    fn class(&self) -> &'static str {
        KERNEL_CLASS
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    /// `md5(serialize([$preview, $withTailwind]))`: one cache directory
    /// for each configuration.
    fn get_cache_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        let mut hasher = DefaultHasher::new();
        format!("{:?}{}", self.preview, self.with_tailwind).hash(&mut hasher);
        Ok(format!(
            "{}/var/cache/{:016x}",
            self.project_dir,
            hasher.finish()
        ))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/var/log", self.project_dir)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles: Vec<Arc<dyn BundleInterface>> = vec![
            Arc::new(FrameworkBundle::new(Platform::default())),
            Arc::new(TwigBundle::new()),
            Arc::new(TwigComponentBundle::new()),
        ];
        if self.with_tailwind {
            bundles.push(Arc::new(SymfonycastsTailwindBundle::new()));
        }
        bundles.push(Arc::new(UxToolkitBundle::bundle()));
        Ok(bundles)
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container.extension(
            "framework",
            php_array![
                            "secret" => "S3CRET",
                            "test" => true,
                            "http_method_override" => false,
                            "asset_mapper" => php_array![
            "paths" => PhpArray::list([Value::from("assets/")]),
            // As symfony/ux corrected the fixture for AssetMapper 8.2.
            "missing_import_mode" => "warn",
            ],
                        ],
            false,
        )?;

        container.extension(
            "twig_component",
            php_array![
                "anonymous_template_directory" => "components/",
                "defaults" => PhpArray::new(),
            ],
            false,
        )?;

        if self.with_tailwind {
            container.extension(
                "symfonycasts_tailwind",
                php_array!["input_css" => PhpArray::list([Value::from("assets/styles/app.css")])],
                false,
            )?;
        }

        let services = container.services()?;
        drop(
            services
                .alias(
                    "test.importmap.config_reader",
                    "asset_mapper.importmap.config_reader",
                )?
                .public(),
        );
        drop(
            services
                .alias("test.asset_mapper", "asset_mapper")?
                .public(),
        );

        if self.with_tailwind {
            drop(
                services
                    .alias("test.tailwind.builder", "tailwind.builder")?
                    .public(),
            );
        }

        if self.preview != Value::Bool(false) {
            container.extension(
                "ux_toolkit",
                php_array!["preview" => self.preview.clone()],
                false,
            )?;
            drop(
                services
                    .alias(
                        "test.preview.kit_registry",
                        ".ux_toolkit.preview.kit_registry",
                    )?
                    .public(),
            );
        }
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new PreviewKernel($projectDir, $preview, $withTailwind)`, after
/// [`install()`].
pub fn preview_kernel(
    project_dir: &str,
    preview: Value,
    with_tailwind: bool,
) -> Result<TestKernel> {
    install();
    let kernel: TestKernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(MicroKernel::new(PreviewKernel {
            classes: Arc::new(classes()),
            project_dir: project_dir.to_owned(),
            preview,
            with_tailwind,
        })),
        Arc::new(Mutex::new(Globals::new())),
    )?;
    Ok(kernel)
}

/// `$kernel->boot()` of a new kernel.
pub fn boot_kernel(project_dir: &str, preview: Value, with_tailwind: bool) -> Result<TestKernel> {
    let kernel = preview_kernel(project_dir, preview, with_tailwind)?;
    kernel.boot()?;
    Ok(kernel)
}
