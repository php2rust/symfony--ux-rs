//! Constructors of the test kernel's request-handling services that
//! symfony-rs does not register yet (a copy of ux-pagination's
//! `tests/integration/kernel_services.rs`): `locale_aware_listener` (over the
//! services of its iterator, read at the first event: the container is
//! busy while it creates the listener) and `slugger`, whose class
//! (`AsciiSlugger`) symfony-rs has not ported: here only a locale holder
//! (`setLocale()`, `getLocale()`), what `LocaleAwareListener` calls.
//!
//! The `asset_mapper.dev_server_subscriber` is the real subscriber, over
//! an asset mapper that maps no asset: symfony-rs has no constructors for
//! the asset mapper's services yet, and the functional tests request no
//! `/assets/` path. The services the asset mapper is built from are
//! placeholders.
//!
//! The `twig.error_renderer.html` service (`TwigErrorRenderer`) is its
//! fallback `HtmlErrorRenderer`: symfony-rs has not ported
//! `TwigErrorRenderer`, and it renders with its fallback in this kernel,
//! which has no `@Twig/Exception/error*.html.twig` template.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "container services are shared (Arc), as PHP shares objects"
)]

use std::iter;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_asset_mapper::asset_mapper_dev_server_subscriber::{
    self as dev_server_subscriber, AssetMapperDevServerSubscriber,
};
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, Result as AssetResult};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription,
};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::locale_aware_listener::{self, LocaleAwareListener};
use symfony_http_kernel::services::ErrorRendererObject;

/// `Symfony\Bridge\Twig\ErrorRenderer\TwigErrorRenderer`.
const TWIG_ERROR_RENDERER: &str = "Symfony\\Bridge\\Twig\\ErrorRenderer\\TwigErrorRenderer";

/// `Symfony\Component\String\Slugger\AsciiSlugger`.
const ASCII_SLUGGER: &str = "Symfony\\Component\\String\\Slugger\\AsciiSlugger";

/// The `slugger` service: its locale.
#[derive(Debug)]
struct Slugger(Mutex<Value>);

impl PhpObject for Slugger {
    fn class(&self) -> &str {
        ASCII_SLUGGER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            ASCII_SLUGGER,
            "Symfony\\Component\\String\\Slugger\\SluggerInterface",
            "Symfony\\Contracts\\Translation\\LocaleAwareInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        vec!["setLocale".to_owned(), "getLocale".to_owned()]
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards one value that is replaced whole, so a panic cannot leave it half-written"
    )]
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let mut locale = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if name.eq_ignore_ascii_case("setLocale") {
            *locale = arguments.first().cloned().unwrap_or_default();
            return Some(Ok(Value::Null));
        }
        if name.eq_ignore_ascii_case("getLocale") {
            return Some(Ok(locale.clone()));
        }
        None
    }
}

/// `locale_aware_listener`: a [`LocaleAwareListener`] made at its first
/// event, from the services of its iterator then.
struct LazyLocaleAwareListener {
    services: Value,
    request_stack: RequestStack,
    listener: OnceLock<LocaleAwareListener>,
}

impl LazyLocaleAwareListener {
    fn listener(&self) -> &LocaleAwareListener {
        self.listener.get_or_init(|| {
            let services: Vec<(Key, Value)> = match &self.services {
                Value::Object(object) => object.downcast_ref::<RewindableGenerator>().map_or_else(
                    Vec::new,
                    |generator| {
                        generator
                            .get_iterator()
                            .filter_map(Result::ok)
                            .map(|(key, service)| (key_of(&key), service))
                            .collect()
                    },
                ),
                Value::Array(array) => array.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                _ => Vec::new(),
            };
            LocaleAwareListener::new(services, self.request_stack.clone())
        })
    }
}

/// An iterator key as an array key.
fn key_of(key: &Value) -> Key {
    match key {
        Value::Int(i) => Key::Int(*i),
        other => Key::from(
            other
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned())
                .as_str(),
        ),
    }
}

impl Callable for LazyLocaleAwareListener {
    fn class(&self) -> &'static str {
        locale_aware_listener::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        event_name: &str,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        self.listener().call(method, event, event_name, dispatcher)
    }
}

impl EventSubscriber for LazyLocaleAwareListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        LocaleAwareListener::get_subscribed_events()
    }
}

/// `Symfony\Component\AssetMapper\AssetMapper`.
const ASSET_MAPPER: &str = "Symfony\\Component\\AssetMapper\\AssetMapper";

/// The services `asset_mapper` is built from.
const ASSET_MAPPER_SERVICES: [&str; 6] = [
    "Symfony\\Component\\AssetMapper\\AssetMapperRepository",
    "Symfony\\Component\\AssetMapper\\Factory\\CachedMappedAssetFactory",
    "Symfony\\Component\\AssetMapper\\Factory\\MappedAssetFactory",
    "Symfony\\Component\\AssetMapper\\Path\\PublicAssetsPathResolver",
    "Symfony\\Component\\AssetMapper\\AssetMapperCompiler",
    "Symfony\\Component\\AssetMapper\\CompiledAssetMapperConfigReader",
];

/// A service of a class the test kernel does not build.
#[derive(Debug)]
struct Placeholder(&'static str);

impl PhpObject for Placeholder {
    fn class(&self) -> &str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// An asset mapper without assets.
#[derive(Debug)]
struct NoAssets;

impl AssetMapperInterface for NoAssets {
    fn get_asset(&self, _logical_path: &[u8]) -> AssetResult<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(iter::empty())
    }

    fn get_asset_from_source_path(
        &self,
        _source_path: &[u8],
    ) -> AssetResult<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn get_public_path(&self, _logical_path: &[u8]) -> AssetResult<Option<Vec<u8>>> {
        Ok(None)
    }
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> symfony_dependency_injection::Result<Value>
    + Send
    + Sync
    + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// The static method `name` of `class`, run by `f`.
fn add_static(
    registry: &mut ClassRegistry,
    class: &str,
    name: &str,
    f: impl Fn(&PhpArray) -> symfony_dependency_injection::Result<Value> + Send + Sync + 'static,
) {
    let mut metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone());
    metadata
        .methods
        .retain(|m| !m.name.eq_ignore_ascii_case(name));
    metadata.methods.push(MethodMetadata {
        implementation: MethodMetadata::default()
            .with_implementation(f)
            .implementation,
        ..MethodMetadata::public(name).with_static(true)
    });
    registry.add_class(metadata);
}

/// Declares the constructors to `registry`.
pub fn register(registry: &mut ClassRegistry) {
    add(registry, ASCII_SLUGGER, |arguments| {
        let locale = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
        Ok(Value::Object(Arc::new(Slugger(Mutex::new(locale)))))
    });
    add(registry, locale_aware_listener::CLASS, |arguments| {
        let stack = arguments.get(&Key::Int(1)).cloned().unwrap_or_default();
        let request_stack = RequestStackObject::stack(&stack).ok_or_else(|| {
            Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{}::__construct(): Argument #2 ($requestStack) must be of type Symfony\\Component\\HttpFoundation\\RequestStack, {} given",
                    locale_aware_listener::CLASS,
                    stack.debug_type()
                ),
            )
        })?;
        let listener = LazyLocaleAwareListener {
            services: arguments.get(&Key::Int(0)).cloned().unwrap_or_default(),
            request_stack,
            listener: OnceLock::new(),
        };
        Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
    });
    // new TwigErrorRenderer($twig, $fallbackErrorRenderer, $debug): no
    // error template, so its fallback renders every error
    add(registry, TWIG_ERROR_RENDERER, |arguments| {
        let fallback = arguments.get(&Key::Int(1)).cloned().unwrap_or_default();
        if ErrorRendererObject::of(&fallback).is_none() {
            return Err(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "{TWIG_ERROR_RENDERER}::__construct(): Argument #2 ($fallbackErrorRenderer) must be of type ?Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer, {} given",
                    fallback.debug_type()
                ),
            ));
        }
        Ok(fallback)
    });
    // TwigErrorRenderer::isDebug($requestStack, $debug): the renderer
    // above does not read it
    add_static(registry, TWIG_ERROR_RENDERER, "isDebug", |arguments| {
        Ok(arguments.get(&Key::Int(1)).cloned().unwrap_or_default())
    });
    for class in ASSET_MAPPER_SERVICES.into_iter().chain([ASSET_MAPPER]) {
        add(registry, class, move |_| {
            Ok(Value::Object(Arc::new(Placeholder(class))))
        });
    }
    add(registry, dev_server_subscriber::CLASS, |arguments| {
        let prefix = arguments
            .get(&Key::Int(1))
            .and_then(Value::to_php_string)
            .map(|s| s.as_bytes().to_vec());
        let subscriber =
            AssetMapperDevServerSubscriber::new(Arc::new(NoAssets), prefix.as_deref(), &[], None);
        Ok(CallableObject::subscriber(Arc::new(subscriber)).into_value())
    });
}
