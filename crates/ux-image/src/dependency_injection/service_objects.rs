//! The objects of the bundle's run-time services and their constructors.
//!
//! The provider resolver, the provider it resolves, the provider
//! factories, the layout resolver, the presets, the URL generator, the
//! renderer, the Twig extension and runtime (an `ExtensionObject` and a
//! `RuntimeObject`) and the two components.
//!
//! `ProviderResolver::fromString()` runs inside the creation of the
//! `ux_image.provider` service, when the container cannot make the
//! factories of its `tagged_iterator` yet: the provider it returns
//! resolves the DSN on first use (see [`DeferredProvider`]).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects; twig shares its extensions and runtimes (Rc)"
)]

use std::any::Any;
use std::fmt::Debug;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use php_value::ops::to_int;
use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_twig_bridge::service::{ExtensionObject, RuntimeObject};
use twig::extension::Extension;
use twig::runtime_loader::Runtime;

use crate::exception::{Error, ErrorClass};
use crate::image_presets::ImagePresets;
use crate::image_transformation::ImageTransformation;
use crate::image_url_generator::ImageUrlGenerator;
use crate::provider::bridges;
use crate::provider::null_provider_factory::NullProviderFactory;
use crate::provider::provider_factory_interface::{
    PROVIDER_FACTORY_INTERFACE, SharedProviderFactory,
};
use crate::provider::provider_interface::{PROVIDER_INTERFACE, ProviderInterface, SharedProvider};
use crate::provider::provider_resolver::ProviderResolver;
use crate::renderer::image_renderer::ImageRenderer;
use crate::renderer::image_renderer_interface::{IMAGE_RENDERER_INTERFACE, SharedImageRenderer};
use crate::renderer::layout_resolver::LayoutResolver;
use crate::twig::components::image::Image;
use crate::twig::components::image_props;
use crate::twig::components::picture::Picture;
use crate::twig::image_extension::ImageExtension;
use crate::twig::image_runtime::ImageRuntime;

/// A provider factory service (`ux_image.provider_factory` tag).
#[derive(Debug, Clone)]
pub struct ProviderFactoryObject {
    class: String,
    factory: SharedProviderFactory,
}

impl ProviderFactoryObject {
    /// The factory `factory` of the class `class`, as a PHP value.
    #[must_use]
    pub fn value(class: &str, factory: SharedProviderFactory) -> Value {
        Value::Object(new_object(Self {
            class: class.to_owned(),
            factory,
        }))
    }

    /// The factory of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<SharedProviderFactory> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.factory))
    }
}

impl PhpObject for ProviderFactoryObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(PROVIDER_FACTORY_INTERFACE)
    }
}

/// A provider service (`ux_image.provider`).
#[derive(Debug, Clone)]
pub struct ProviderObject(pub SharedProvider);

impl ProviderObject {
    /// The provider of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<SharedProvider> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for ProviderObject {
    fn class(&self) -> &str {
        PROVIDER_INTERFACE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(PROVIDER_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        ["getName", "supportsAutoFormat"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "getname" => Ok(Value::from(self.0.get_name().as_str())),
            "supportsautoformat" => Ok(Value::Bool(self.0.supports_auto_format())),
            _ => return None,
        })
    }
}

/// The `ux_image.provider_resolver` service: its factories come from a
/// `tagged_iterator`, made when the resolver is first used.
#[derive(Debug, Clone)]
pub struct ProviderResolverObject {
    factories: Value,
    resolver: Arc<OnceLock<Result<Arc<ProviderResolver>, Error>>>,
}

impl ProviderResolverObject {
    /// The resolver over `factories` (an array or a `tagged_iterator`).
    #[must_use]
    pub fn new(factories: Value) -> Self {
        Self {
            factories,
            resolver: Arc::new(OnceLock::new()),
        }
    }

    /// The resolver.
    ///
    /// # Errors
    ///
    /// A factory that is no `ProviderFactoryInterface`, or the
    /// container's exceptions while it makes the factories.
    pub fn resolver(&self) -> Result<Arc<ProviderResolver>, Error> {
        self.resolver
            .get_or_init(|| {
                let factories = iterated(&self.factories)?
                    .iter()
                    .map(|factory| {
                        ProviderFactoryObject::of(factory).ok_or_else(|| {
                            Error::new(
                                ErrorClass::Type,
                                format!(
                                    "A provider factory must implement {PROVIDER_FACTORY_INTERFACE}, {} given.",
                                    factory.debug_type()
                                ),
                            )
                        })
                    })
                    .collect::<Result<Vec<_>, Error>>()?;
                Ok(Arc::new(ProviderResolver::new(factories)))
            })
            .clone()
    }
}

impl PhpObject for ProviderResolverObject {
    fn class(&self) -> &str {
        ProviderResolver::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![String::from("fromString")]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("fromString") {
            return None;
        }
        let dsn = match arguments.first() {
            None | Some(Value::Null) => None,
            Some(dsn) => Some(
                dsn.to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
            ),
        };
        let provider: SharedProvider = Arc::new(DeferredProvider {
            resolver: self.clone(),
            dsn,
            provider: OnceLock::new(),
        });
        Some(Ok(Value::Object(new_object(ProviderObject(provider)))))
    }
}

/// The provider that `fromString($dsn)` returns, resolved on first use.
///
/// See the module's documentation. A DSN that no factory supports fails
/// then: `generateUrl()` returns the error, the other
/// methods answer as a provider without operations, formats or name.
#[derive(Debug)]
pub struct DeferredProvider {
    resolver: ProviderResolverObject,
    dsn: Option<String>,
    provider: OnceLock<Result<SharedProvider, Error>>,
}

impl DeferredProvider {
    /// The provider.
    ///
    /// # Errors
    ///
    /// The resolver's errors (an unsupported or invalid DSN).
    pub fn provider(&self) -> Result<&SharedProvider, Error> {
        self.provider
            .get_or_init(|| self.resolver.resolver()?.from_string(self.dsn.as_deref()))
            .as_ref()
            .map_err(Clone::clone)
    }
}

impl ProviderInterface for DeferredProvider {
    fn get_name(&self) -> String {
        self.provider()
            .map_or_else(|_| String::new(), |provider| provider.get_name())
    }

    fn generate_url(&self, transformation: &ImageTransformation) -> Result<String, Error> {
        self.provider()?.generate_url(transformation)
    }

    fn get_supported_operations(&self) -> Vec<String> {
        self.provider().map_or_else(
            |_| Vec::new(),
            |provider| provider.get_supported_operations(),
        )
    }

    fn get_supported_formats(&self) -> Vec<String> {
        self.provider()
            .map_or_else(|_| Vec::new(), |provider| provider.get_supported_formats())
    }

    fn supports_auto_format(&self) -> bool {
        self.provider()
            .is_ok_and(|provider| provider.supports_auto_format())
    }

    /// The resolved provider, so that `instanceof` sees its class.
    fn as_any(&self) -> &dyn Any {
        match self.provider() {
            Ok(provider) => provider.as_any(),
            Err(_) => self,
        }
    }
}

/// A service whose object is a Rust value: the layout resolver, the
/// presets, the URL generator and the renderer.
#[derive(Debug, Clone)]
pub struct ServiceObject<T> {
    class: &'static str,
    /// The Rust value.
    pub inner: Arc<T>,
}

impl<T: Debug + Send + Sync + 'static> ServiceObject<T> {
    /// `inner` as a PHP object of the class `class`.
    #[must_use]
    pub fn value(class: &'static str, inner: Arc<T>) -> Value {
        Value::Object(new_object(Self { class, inner }))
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
        self.class == ImageRenderer::CLASS
            && class
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(IMAGE_RENDERER_INTERFACE)
    }
}

/// The renderer service (`ux_image.renderer`).
pub type ImageRendererObject = ServiceObject<ImageRenderer>;

/// The URL generator service (`ux_image.url_generator`).
pub type ImageUrlGeneratorObject = ServiceObject<ImageUrlGenerator>;

/// The services of an `iterable` argument.
fn iterated(value: &Value) -> Result<Vec<Value>, Error> {
    match value {
        Value::Array(values) => Ok(values.values().cloned().collect()),
        Value::Object(object) => object.downcast_ref::<RewindableGenerator>().map_or_else(
            || Ok(Vec::new()),
            |generator| {
                generator
                    .get_iterator()
                    .map(|item| item.map(|(_, service)| service))
                    .collect::<DiResult<Vec<_>>>()
                    .map_err(|e| Error::logic(e.to_string()))
            },
        ),
        _ => Ok(Vec::new()),
    }
}

/// Argument `name` of a constructor, or `position`: the container keys a
/// named argument by its name.
fn argument(arguments: &PhpArray, name: &str, position: i64) -> Option<Value> {
    arguments
        .get(&Key::from(name))
        .or_else(|| arguments.get(&Key::from(format!("${name}").as_str())))
        .or_else(|| arguments.get(&Key::Int(position)))
        .cloned()
}

/// PHP's `TypeError` for argument `position` of `class`'s constructor.
fn type_error(class: &str, position: i64, name: &str, ty: &str, value: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
            position + 1,
            value.debug_type()
        ),
    )
}

/// A package error as a container error of its class.
fn di_error(error: &Error) -> DiError {
    DiError::new(
        ErrorKind::Other(error.class().name().to_owned()),
        error.message().to_owned(),
    )
}

/// The `ProviderInterface` argument `name` of `class`'s constructor.
fn provider(
    class: &str,
    arguments: &PhpArray,
    name: &str,
    position: i64,
) -> DiResult<SharedProvider> {
    let value = argument(arguments, name, position).unwrap_or_default();
    ProviderObject::of(&value)
        .ok_or_else(|| type_error(class, position, name, PROVIDER_INTERFACE, &value))
}

/// The `?ImagePresets` argument of `class`'s constructor.
fn presets(class: &str, arguments: &PhpArray, position: i64) -> DiResult<Option<ImagePresets>> {
    match argument(arguments, "presets", position) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => ServiceObject::<ImagePresets>::of(&value)
            .map(|presets| Some((*presets).clone()))
            .ok_or_else(|| {
                type_error(
                    class,
                    position,
                    "presets",
                    "?Symfony\\UX\\Image\\ImagePresets",
                    &value,
                )
            }),
    }
}

/// The strings of an `array` argument.
fn strings(array: &PhpArray) -> Vec<String> {
    array
        .values()
        .map(|value| {
            value
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        })
        .collect()
}

/// `new ImageUrlGenerator($provider, $providerNames, $defaultQuality, $presets)`.
fn new_url_generator(arguments: &PhpArray) -> DiResult<Value> {
    let class = ImageUrlGenerator::CLASS;
    let provider = provider(class, arguments, "provider", 0)?;
    let names = match argument(arguments, "providerNames", 1) {
        None | Some(Value::Null) => None,
        Some(Value::Array(names)) => Some(strings(&names)),
        Some(other) => return Err(type_error(class, 1, "providerNames", "?array", &other)),
    };
    let quality = match argument(arguments, "defaultQuality", 2) {
        None | Some(Value::Null) => None,
        Some(Value::Int(quality)) => Some(quality),
        Some(other) => return Err(type_error(class, 2, "defaultQuality", "?int", &other)),
    };
    let presets = presets(class, arguments, 3)?;
    Ok(ImageUrlGeneratorObject::value(
        class,
        Arc::new(ImageUrlGenerator::with(provider, names, quality, presets)),
    ))
}

/// `new ImageRenderer($provider, $layoutResolver, $formats, $urlGenerator, $presets)`.
fn new_renderer(arguments: &PhpArray) -> DiResult<Value> {
    let class = ImageRenderer::CLASS;
    let provider = provider(class, arguments, "provider", 0)?;
    let layout_value = argument(arguments, "layoutResolver", 1).unwrap_or_default();
    let layout_resolver = ServiceObject::<LayoutResolver>::of(&layout_value).ok_or_else(|| {
        type_error(
            class,
            1,
            "layoutResolver",
            LayoutResolver::CLASS,
            &layout_value,
        )
    })?;
    let formats = match argument(arguments, "formats", 2) {
        None => ImageRenderer::default_formats(),
        Some(Value::Array(formats)) => strings(&formats),
        Some(other) => return Err(type_error(class, 2, "formats", "array", &other)),
    };
    let url_generator = match argument(arguments, "urlGenerator", 3) {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            (*ImageUrlGeneratorObject::of(&value).ok_or_else(|| {
                type_error(
                    class,
                    3,
                    "urlGenerator",
                    "?Symfony\\UX\\Image\\ImageUrlGenerator",
                    &value,
                )
            })?)
            .clone(),
        ),
    };
    let presets = presets(class, arguments, 4)?;
    Ok(ImageRendererObject::value(
        class,
        Arc::new(ImageRenderer::with(
            provider,
            (*layout_resolver).clone(),
            formats,
            url_generator,
            presets,
        )),
    ))
}

/// The renderer of a PHP value, if it is one.
#[must_use]
pub fn image_renderer_of(value: &Value) -> Option<SharedImageRenderer> {
    ImageRendererObject::of(value).map(|renderer| {
        let renderer: SharedImageRenderer = renderer;
        renderer
    })
}

/// `new ImageRuntime($renderer, $urlGenerator, $twig)`.
fn new_runtime(arguments: &PhpArray) -> DiResult<Value> {
    let class = ImageRuntime::CLASS;
    let renderer_value = argument(arguments, "renderer", 0).unwrap_or_default();
    let renderer = image_renderer_of(&renderer_value).ok_or_else(|| {
        type_error(
            class,
            0,
            "renderer",
            IMAGE_RENDERER_INTERFACE,
            &renderer_value,
        )
    })?;
    let generator_value = argument(arguments, "urlGenerator", 1).unwrap_or_default();
    let url_generator = ImageUrlGeneratorObject::of(&generator_value).ok_or_else(|| {
        type_error(
            class,
            1,
            "urlGenerator",
            ImageUrlGenerator::CLASS,
            &generator_value,
        )
    })?;
    let runtime = ImageRuntime::new(renderer, url_generator);
    let object = new_object(ServiceObject {
        class,
        inner: Arc::new(runtime.clone()),
    });
    Ok(RuntimeObject::with_object(
        class,
        move || {
            let runtime: Runtime = Rc::new(runtime.clone());
            Ok(runtime)
        },
        object,
    ))
}

/// `new Image($renderer)` or `new Picture($renderer)`.
fn new_component(class: &str, arguments: &PhpArray) -> DiResult<SharedImageRenderer> {
    let value = argument(arguments, "renderer", 0).unwrap_or_default();
    image_renderer_of(&value)
        .ok_or_else(|| type_error(class, 0, "renderer", IMAGE_RENDERER_INTERFACE, &value))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's run-time
/// services, and the components to twig-component.
pub fn register_classes(registry: &mut ClassRegistry) {
    image_props::register();
    let constructors: [(&str, Constructor); 10] = [
        (ProviderResolver::CLASS, |arguments| {
            let factories = argument(arguments, "factories", 0).unwrap_or_default();
            Ok(Value::Object(new_object(ProviderResolverObject::new(
                factories,
            ))))
        }),
        (NullProviderFactory::CLASS, |_| {
            Ok(ProviderFactoryObject::value(
                NullProviderFactory::CLASS,
                Arc::new(NullProviderFactory),
            ))
        }),
        (LayoutResolver::CLASS, |arguments| {
            let resolver = match argument(arguments, "resolutions", 0) {
                None => LayoutResolver::default(),
                Some(Value::Array(resolutions)) => LayoutResolver::new(
                    resolutions
                        .values()
                        .map(|value| match value {
                            Value::Int(int) => *int,
                            other => to_int(other),
                        })
                        .collect(),
                ),
                Some(other) => {
                    return Err(type_error(
                        LayoutResolver::CLASS,
                        0,
                        "resolutions",
                        "array",
                        &other,
                    ));
                }
            };
            Ok(ServiceObject::value(
                LayoutResolver::CLASS,
                Arc::new(resolver),
            ))
        }),
        (ImagePresets::CLASS, |arguments| {
            let presets = match argument(arguments, "presets", 0) {
                Some(Value::Array(presets)) => presets,
                other => {
                    return Err(type_error(
                        ImagePresets::CLASS,
                        0,
                        "presets",
                        "array",
                        &other.unwrap_or_default(),
                    ));
                }
            };
            let presets = ImagePresets::new(&presets).map_err(|e| di_error(&e))?;
            Ok(ServiceObject::value(ImagePresets::CLASS, Arc::new(presets)))
        }),
        (ImageUrlGenerator::CLASS, new_url_generator),
        (ImageRenderer::CLASS, new_renderer),
        (ImageRuntime::CLASS, new_runtime),
        (ImageExtension::CLASS, |_| {
            Ok(ExtensionObject::value(ImageExtension::CLASS, || {
                let extension: Rc<dyn Extension> = Rc::new(ImageExtension);
                Ok(extension)
            }))
        }),
        (Image::CLASS, |arguments| {
            Ok(Image::value(new_component(Image::CLASS, arguments)?))
        }),
        (Picture::CLASS, |arguments| {
            Ok(Picture::value(new_component(Picture::CLASS, arguments)?))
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

/// What installing a provider bridge package does in PHP: its factory
/// class `class` exists (see [`bridges::install`]), and the container can
/// make it (`new $class()` gives `factory`).
pub fn register_bridge(
    registry: &mut ClassRegistry,
    class: &'static str,
    factory: SharedProviderFactory,
) {
    bridges::install(class);
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(move |_| Ok(ProviderFactoryObject::value(class, Arc::clone(&factory))));
    registry.add_class(metadata);
}
