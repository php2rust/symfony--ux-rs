//! Constructors of the `asset_mapper` service and the services it is
//! made from, which symfony-rs does not register yet (the subset of
//! ux-toolkit's `tests/preview/preview_kernel.rs` that
//! `testDoesNotRegisterAnAssetMapperPath` needs): the asset mapper, its
//! repository, the mapped asset factories, the public path resolver, the
//! compiled config reader and the compiler, on the Rust ports of their
//! classes.
//!
//! The compiler's tagged compilers are made on first use; the test
//! compiles no asset, so none of their constructors is declared here.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "container services are shared (Arc), as PHP shares objects"
)]

use std::any::Any;
use std::fmt;
use std::sync::{Arc, OnceLock};

use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::factory::{
    CachedMappedAssetFactory, MappedAssetFactory, MappedAssetFactoryInterface,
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
pub fn asset_mapper(value: &Value) -> Arc<AssetMapper> {
    Service::of::<Arc<AssetMapper>>(value).expect("an asset mapper service")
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

/// A constructor of a run-time service.
type Constructor = fn(&PhpArray) -> Result<Value>;

/// Declares the constructors of the `asset_mapper` service and of the
/// services it is made from.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 7] = [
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
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
