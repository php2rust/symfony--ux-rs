//! The objects of the bundle's run-time services and their constructors.
//!
//! The adapters, the cursor codec (behind the container's lazy proxy),
//! the info formatter and the paginator; with Twig, the renderer and the
//! extension (a Twig runtime: `#[AsTwigFunction]` methods are called on
//! the runtime of their class).
//!
//! The paginator's `$adapters` is a `tagged_iterator`, which the
//! container cannot iterate while it creates the paginator: the
//! paginator is made on its first use.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects; twig shares its runtimes (Rc)"
)]

use core::result::Result as StdResult;
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_routing::exception::{Class as RoutingClass, Error as RoutingError};
use symfony_routing::request_context::RequestContext;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_translation_contracts::translator_object::TranslatorObject;
use symfony_twig_bridge::service::{EnvironmentObject, RuntimeObject};
use twig::runtime_loader::Runtime;

#[cfg(feature = "doctrine-dbal")]
use crate::adapter::DoctrineDbalAdapter;
#[cfg(feature = "doctrine-orm")]
use crate::adapter::DoctrineOrmAdapter;
use crate::adapter::{
    ArrayPaginationAdapter, CURSOR_ADAPTER_INTERFACE, LOOKAHEAD_ADAPTER_INTERFACE,
    OFFSET_ADAPTER_INTERFACE, PAGINATION_ADAPTER_INTERFACE, SharedAdapter,
};
use crate::cursor::cursor_codec::{
    CURSOR_CODEC_INTERFACE, CursorCodec, CursorCodecInterface, DecodedCursor,
};
use crate::cursor_pagination::SharedCursorCodec;
use crate::exception::RUNTIME_EXCEPTION;
use crate::navigation::NavigationMode;
use crate::navigation::pagination_url_generator::SharedUrlGenerator;
use crate::pagination_info_formatter::PaginationInfoFormatter;
use crate::paginator::{PAGINATOR_INTERFACE, Paginator, PaginatorArgs};
use crate::twig::pagination_renderer::{DEFAULT_THEME, twig_error};
use crate::twig::{PaginationExtension, PaginationRenderer};
use crate::{Error, Result};

/// The result of a URL generator call.
type RoutingResult<T> = StdResult<T, RoutingError>;

/// The result of a Twig call.
type TwigResult<T> = StdResult<T, twig::Error>;

/// An adapter service (`ux_pagination.adapter`).
#[derive(Debug, Clone)]
pub struct AdapterObject {
    class: String,
    adapter: SharedAdapter,
}

impl AdapterObject {
    /// The service of class `class` over `adapter`.
    #[must_use]
    pub fn value(class: impl Into<String>, adapter: SharedAdapter) -> Value {
        Value::Object(new_object(Self {
            class: class.into(),
            adapter,
        }))
    }

    /// The adapter of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<SharedAdapter> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.adapter))
    }
}

impl PhpObject for AdapterObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let is = |interface: &str| class.eq_ignore_ascii_case(interface);
        is(&self.class)
            || is(PAGINATION_ADAPTER_INTERFACE)
            || (is(OFFSET_ADAPTER_INTERFACE) && self.adapter.as_offset().is_some())
            || (is(LOOKAHEAD_ADAPTER_INTERFACE) && self.adapter.as_lookahead().is_some())
            || (is(CURSOR_ADAPTER_INTERFACE) && self.adapter.as_cursor().is_some())
    }
}

/// The `ux_pagination.cursor_codec` service's real instance.
#[derive(Debug, Clone)]
pub struct CursorCodecObject(pub Arc<CursorCodec>);

impl PhpObject for CursorCodecObject {
    fn class(&self) -> &str {
        CursorCodec::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![String::from("encode"), String::from("decode")]
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CursorCodec::CLASS)
            || class.eq_ignore_ascii_case(CURSOR_CODEC_INTERFACE)
    }
}

/// A cursor codec service, which may be the container's lazy proxy: its
/// real instance (and the exception of its constructor) comes on first
/// use, as the proxy's does.
pub struct ServiceCursorCodec {
    service: Value,
    codec: OnceLock<Result<Arc<CursorCodec>>>,
}

impl fmt::Debug for ServiceCursorCodec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServiceCursorCodec").finish_non_exhaustive()
    }
}

impl ServiceCursorCodec {
    /// The codec of `service`, if it is a cursor codec service.
    #[must_use]
    pub fn of(service: &Value) -> Option<SharedCursorCodec> {
        let object = service.as_object()?;
        if !object.instance_of(CURSOR_CODEC_INTERFACE) {
            return None;
        }
        Some(Arc::new(Self {
            service: service.clone(),
            codec: OnceLock::new(),
        }))
    }

    /// The real codec.
    fn codec(&self) -> Result<Arc<CursorCodec>> {
        self.codec
            .get_or_init(|| {
                let instance = initialize_lazy_object(&self.service).map_err(|e| from_di(&e))?;
                instance
                    .as_object()
                    .and_then(|object| object.downcast_ref::<CursorCodecObject>())
                    .map(|object| Arc::clone(&object.0))
                    .ok_or_else(|| Error::Thrown {
                        class: String::from("TypeError"),
                        message: format!(
                            "The cursor codec service must be a {}.",
                            CursorCodec::CLASS
                        ),
                    })
            })
            .clone()
    }
}

impl CursorCodecInterface for ServiceCursorCodec {
    fn encode(
        &self,
        values: &[Value],
        points_forward: bool,
        order_fingerprint: &str,
        context: &str,
    ) -> Result<String> {
        self.codec()?
            .encode(values, points_forward, order_fingerprint, context)
    }

    fn decode(
        &self,
        cursor: &str,
        order_fingerprint: &str,
        context: &str,
    ) -> Result<DecodedCursor> {
        self.codec()?.decode(cursor, order_fingerprint, context)
    }
}

/// The package's exception of a container exception.
fn from_di(error: &DiError) -> Error {
    let class = error.class();
    if class == RUNTIME_EXCEPTION {
        Error::runtime(error.message())
    } else {
        Error::Thrown {
            class,
            message: error.message(),
        }
    }
}

/// The container exception of the package's exception.
fn to_di(error: &Error) -> DiError {
    DiError::new(ErrorKind::Other(error.class().to_owned()), error.message())
}

/// The `ux_pagination.info_formatter` service.
#[derive(Debug, Clone)]
pub struct InfoFormatterObject(pub PaginationInfoFormatter);

impl InfoFormatterObject {
    /// The formatter of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<PaginationInfoFormatter> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| object.0.clone())
    }
}

impl PhpObject for InfoFormatterObject {
    fn class(&self) -> &str {
        PaginationInfoFormatter::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// A `UrlGeneratorInterface` service (the router), called through its
/// `generate()` method.
#[derive(Debug)]
struct ServiceUrlGenerator {
    service: Object,
    context: RequestContext,
}

impl UrlGeneratorInterface for ServiceUrlGenerator {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> RoutingResult<PhpString> {
        let result = self.service.call_method(
            "generate",
            &[
                Value::String(PhpString::from(name.to_vec())),
                Value::Array(parameters),
                Value::Int(reference_type.value()),
            ],
        );
        match result {
            Some(Ok(url)) => Ok(url.to_php_string().unwrap_or_default()),
            Some(Err(thrown)) => Err(RoutingError::new(
                routing_class(&thrown.class),
                thrown.message,
            )),
            None => Err(RoutingError::new(
                RoutingClass::Runtime,
                format!(
                    "Call to undefined method {}::generate()",
                    self.service.class()
                ),
            )),
        }
    }

    fn set_context(&mut self, context: RequestContext) {
        self.context = context;
    }

    fn context(&self) -> &RequestContext {
        &self.context
    }
}

/// The routing exception class of a thrown class name.
fn routing_class(class: &str) -> RoutingClass {
    match class.rsplit('\\').next().unwrap_or(class) {
        "RouteNotFoundException" => RoutingClass::RouteNotFound,
        "InvalidParameterException" => RoutingClass::InvalidParameter,
        "MissingMandatoryParametersException" => RoutingClass::MissingMandatoryParameters,
        "InvalidArgumentException" => RoutingClass::InvalidArgument,
        _ => RoutingClass::Runtime,
    }
}

/// The `ux_pagination.paginator` service (and the named paginators): the
/// paginator is made on first use (see the module).
#[derive(Clone)]
pub struct PaginatorObject {
    arguments: PhpArray,
    paginator: Arc<OnceLock<Result<Arc<Paginator>>>>,
}

impl fmt::Debug for PaginatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaginatorObject").finish_non_exhaustive()
    }
}

impl PaginatorObject {
    /// The paginator of a PHP value, if it is one.
    ///
    /// # Errors
    ///
    /// The exceptions of `new Paginator(...)`: an argument of the wrong
    /// type, or the container's while it makes the adapters.
    pub fn of(value: &Value) -> Option<Result<Arc<Paginator>>> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(Self::paginator)
    }

    /// The paginator.
    ///
    /// # Errors
    ///
    /// See [`Self::of`].
    pub fn paginator(&self) -> Result<Arc<Paginator>> {
        self.paginator
            .get_or_init(|| new_paginator(&self.arguments).map(Arc::new))
            .clone()
    }
}

impl PhpObject for PaginatorObject {
    fn class(&self) -> &str {
        Paginator::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(Paginator::CLASS)
            || class.eq_ignore_ascii_case(PAGINATOR_INTERFACE)
    }
}

/// The `Paginator` parameters, in order.
const PAGINATOR_PARAMETERS: [&str; 11] = [
    "adapters",
    "requestStack",
    "urlGenerator",
    "infoFormatter",
    "defaultPerPage",
    "defaultPageParam",
    "defaultCursorParam",
    "cursorCodec",
    "defaultMaxOffset",
    "defaultNavigationMode",
    "defaultNavigationSize",
];

/// The constructor argument of parameter `name` at `position`: by name
/// (with or without `$`), else by position.
fn named(arguments: &PhpArray, name: &str, position: usize) -> Option<Value> {
    arguments
        .get(&Key::from(name))
        .or_else(|| arguments.get(&Key::from(format!("${name}").as_str())))
        .or_else(|| {
            i64::try_from(position)
                .ok()
                .and_then(|position| arguments.get(&Key::Int(position)))
        })
        .cloned()
}

/// PHP's `TypeError` for argument `position` of `class`'s constructor.
fn type_error(class: &str, position: usize, name: &str, ty: &str, value: &Value) -> Error {
    Error::Thrown {
        class: String::from("TypeError"),
        message: format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {ty}, {} given",
            value.debug_type()
        ),
    }
}

/// The services of an `iterable` argument.
fn iterated(value: &Value) -> Result<Vec<Value>> {
    match value {
        Value::Array(values) => Ok(values.values().cloned().collect()),
        Value::Object(object) => object.downcast_ref::<RewindableGenerator>().map_or_else(
            || Ok(Vec::new()),
            |generator| {
                generator
                    .get_iterator()
                    .map(|item| item.map(|(_, service)| service))
                    .collect::<DiResult<Vec<_>>>()
                    .map_err(|e| from_di(&e))
            },
        ),
        _ => Ok(Vec::new()),
    }
}

/// An `int` argument.
fn int_argument(value: Option<Value>, position: usize, name: &str, default: i64) -> Result<i64> {
    match value {
        None => Ok(default),
        Some(Value::Int(int)) => Ok(int),
        Some(other) => Err(type_error(Paginator::CLASS, position, name, "int", &other)),
    }
}

/// A `string` argument.
fn string_argument(
    value: Option<Value>,
    position: usize,
    name: &str,
    default: &str,
) -> Result<String> {
    match value {
        None => Ok(default.to_owned()),
        Some(Value::String(string)) => Ok(string.to_string_lossy().into_owned()),
        Some(other) => Err(type_error(
            Paginator::CLASS,
            position,
            name,
            "string",
            &other,
        )),
    }
}

/// The `NavigationMode` case of a value: a case of the enum.
fn navigation_mode(value: &Value) -> Option<NavigationMode> {
    let object = value.as_object()?;
    if !object.class().eq_ignore_ascii_case(NavigationMode::CLASS) {
        return None;
    }
    let name = object
        .properties()
        .get(&Key::from("name"))
        .and_then(Value::to_php_string)?;
    [
        NavigationMode::Sliding,
        NavigationMode::Fixed,
        NavigationMode::Full,
    ]
    .into_iter()
    .find(|mode| mode.name().as_bytes() == name.as_bytes())
}

/// `new Paginator(...)`.
fn new_paginator(arguments: &PhpArray) -> Result<Paginator> {
    let argument = |position: usize| named(arguments, PAGINATOR_PARAMETERS[position], position);
    let class = Paginator::CLASS;

    let adapters = iterated(&argument(0).unwrap_or_default())?
        .iter()
        .map(|adapter| {
            AdapterObject::of(adapter).ok_or_else(|| Error::Thrown {
                class: String::from("TypeError"),
                message: format!(
                    "A pagination adapter must implement {PAGINATION_ADAPTER_INTERFACE}, {} given.",
                    adapter.debug_type()
                ),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let mut args = PaginatorArgs::new(adapters);
    args.request_stack = match argument(1) {
        None | Some(Value::Null) => None,
        Some(value) => Some(RequestStackObject::stack(&value).ok_or_else(|| {
            type_error(
                class,
                2,
                "requestStack",
                "?Symfony\\Component\\HttpFoundation\\RequestStack",
                &value,
            )
        })?),
    };
    args.url_generator = match argument(2) {
        None | Some(Value::Null) => None,
        Some(Value::Object(object)) => {
            let generator: SharedUrlGenerator = Arc::new(ServiceUrlGenerator {
                service: object,
                context: RequestContext::default(),
            });
            Some(generator)
        }
        Some(other) => {
            return Err(type_error(
                class,
                3,
                "urlGenerator",
                "?Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface",
                &other,
            ));
        }
    };
    args.info_formatter = match argument(3) {
        None | Some(Value::Null) => None,
        Some(value) => Some(InfoFormatterObject::of(&value).ok_or_else(|| {
            type_error(
                class,
                4,
                "infoFormatter",
                "?Symfony\\UX\\Pagination\\PaginationInfoFormatter",
                &value,
            )
        })?),
    };
    args.default_per_page = int_argument(argument(4), 5, "defaultPerPage", 20)?;
    args.default_page_param = string_argument(argument(5), 6, "defaultPageParam", "page")?;
    args.default_cursor_param = string_argument(argument(6), 7, "defaultCursorParam", "cursor")?;
    args.cursor_codec = match argument(7) {
        None | Some(Value::Null) => None,
        Some(value) => Some(ServiceCursorCodec::of(&value).ok_or_else(|| {
            type_error(
                class,
                8,
                "cursorCodec",
                &format!("?{CURSOR_CODEC_INTERFACE}"),
                &value,
            )
        })?),
    };
    args.default_max_offset = int_argument(argument(8), 9, "defaultMaxOffset", 100_000)?;
    args.default_navigation_mode = match argument(9) {
        None => NavigationMode::Sliding,
        Some(value) => navigation_mode(&value).ok_or_else(|| {
            type_error(
                class,
                10,
                "defaultNavigationMode",
                NavigationMode::CLASS,
                &value,
            )
        })?,
    };
    args.default_navigation_size = int_argument(argument(10), 11, "defaultNavigationSize", 5)?;

    Ok(Paginator::new(args))
}

/// The `ux_pagination.renderer` service: the Twig environment service
/// and the default theme. Its `PaginationRenderer` is made with the
/// environment a thread builds.
#[derive(Debug, Clone)]
pub struct PaginationRendererObject {
    twig: Value,
    default_theme: Option<String>,
}

impl PaginationRendererObject {
    /// The renderer service of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .cloned()
    }

    /// The renderer, with this thread's environment.
    ///
    /// # Errors
    ///
    /// What building the environment throws.
    pub fn renderer(&self) -> TwigResult<PaginationRenderer> {
        let environment = EnvironmentObject::of(&self.twig).ok_or_else(|| {
            twig::Error::exception(
                "TypeError",
                format!(
                    "{}::__construct(): Argument #1 ($twig) must be of type Twig\\Environment, {} given",
                    PaginationRenderer::CLASS,
                    self.twig.debug_type()
                ),
            )
        })?;
        let environment = match environment.built_here() {
            Some(environment) => environment,
            None => environment.environment()?,
        };
        Ok(PaginationRenderer::new(
            environment,
            self.default_theme.as_deref(),
        ))
    }
}

impl PhpObject for PaginationRendererObject {
    fn class(&self) -> &str {
        PaginationRenderer::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(PaginationRenderer::CLASS)
    }
}

/// `new PaginationRenderer($twig, $defaultTheme)`.
fn new_pagination_renderer(arguments: &PhpArray) -> DiResult<Value> {
    let twig = named(arguments, "twig", 0).unwrap_or_default();
    let default_theme = match named(arguments, "defaultTheme", 1) {
        None => None,
        Some(Value::String(theme)) => Some(theme.to_string_lossy().into_owned()),
        Some(other) => {
            return Err(to_di(&type_error(
                PaginationRenderer::CLASS,
                2,
                "defaultTheme",
                "string",
                &other,
            )));
        }
    };
    Ok(Value::Object(new_object(PaginationRendererObject {
        twig,
        default_theme,
    })))
}

/// The `ux_pagination.twig.extension` service as the PHP object other
/// services call: `ComponentRuntime` renders the `ux:pagination`
/// component with its `render($args)` (a `ux.twig_component.twig_renderer`).
#[derive(Debug, Clone)]
struct PaginationExtensionObject(PaginationRendererObject);

impl PaginationExtensionObject {
    /// The extension, with this thread's environment.
    fn extension(&self) -> Result<PaginationExtension> {
        let renderer = self.0.renderer().map_err(|e| twig_error(&e))?;
        Ok(PaginationExtension::new(renderer))
    }

    /// `render($args)`.
    fn render(&self, arguments: &[Value]) -> Result<Value> {
        let args = match arguments.first() {
            None => PhpArray::new(),
            Some(Value::Array(args)) => args.clone(),
            Some(other) => {
                return Err(type_error(
                    PaginationExtension::CLASS,
                    1,
                    "args",
                    "array",
                    other,
                ));
            }
        };
        let html = self.extension()?.render(&args)?;
        Ok(Value::from(html.as_str()))
    }
}

impl PhpObject for PaginationExtensionObject {
    fn class(&self) -> &str {
        PaginationExtension::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(PaginationExtension::CLASS)
    }

    fn methods(&self) -> Vec<String> {
        vec!["renderPagination".to_owned(), "render".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<StdResult<Value, Thrown>> {
        name.eq_ignore_ascii_case("render")
            .then(|| self.render(arguments).map_err(Into::into))
    }
}

/// `new PaginationExtension($renderer)`: a Twig runtime, and the object
/// whose `render($args)` renders the `ux:pagination` component.
fn new_pagination_extension(arguments: &PhpArray) -> DiResult<Value> {
    let value = named(arguments, "renderer", 0).unwrap_or_default();
    let renderer = PaginationRendererObject::of(&value).ok_or_else(|| {
        to_di(&type_error(
            PaginationExtension::CLASS,
            1,
            "renderer",
            PaginationRenderer::CLASS,
            &value,
        ))
    })?;
    let object: Object = new_object(PaginationExtensionObject(renderer.clone()));
    Ok(RuntimeObject::with_object(
        PaginationExtension::CLASS,
        move || {
            let runtime: Runtime = Rc::new(PaginationExtension::new(renderer.renderer()?));
            Ok(runtime)
        },
        object,
    ))
}

/// `new CursorCodec($secret)`.
fn new_cursor_codec(arguments: &PhpArray) -> DiResult<Value> {
    let secret = match named(arguments, "secret", 0) {
        Some(Value::String(secret)) => secret.to_string_lossy().into_owned(),
        Some(other) => {
            return Err(to_di(&type_error(
                CursorCodec::CLASS,
                1,
                "secret",
                "string",
                &other,
            )));
        }
        None => String::new(),
    };
    let codec = CursorCodec::new(secret).map_err(|e| to_di(&e))?;
    Ok(Value::Object(new_object(CursorCodecObject(Arc::new(
        codec,
    )))))
}

/// `new PaginationInfoFormatter($translator)`.
fn new_info_formatter(arguments: &PhpArray) -> DiResult<Value> {
    let translator = match named(arguments, "translator", 0) {
        None | Some(Value::Null) => None,
        Some(value) => Some(TranslatorObject::of(&value).ok_or_else(|| {
            to_di(&type_error(
                PaginationInfoFormatter::CLASS,
                1,
                "translator",
                "?Symfony\\Contracts\\Translation\\TranslatorInterface",
                &value,
            ))
        })?),
    };
    Ok(Value::Object(new_object(InfoFormatterObject(
        PaginationInfoFormatter::new(translator),
    ))))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the bundle's interfaces and the constructors of
/// its run-time services.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::interface(PAGINATION_ADAPTER_INTERFACE));
    for interface in [
        OFFSET_ADAPTER_INTERFACE,
        LOOKAHEAD_ADAPTER_INTERFACE,
        CURSOR_ADAPTER_INTERFACE,
    ] {
        registry.add_class(
            ClassMetadata::interface(interface).with_interfaces(&[PAGINATION_ADAPTER_INTERFACE]),
        );
    }
    registry.add_class(ClassMetadata::interface(CURSOR_CODEC_INTERFACE));
    registry.add_class(ClassMetadata::interface(PAGINATOR_INTERFACE));

    #[cfg_attr(
        not(feature = "doctrine-dbal"),
        expect(unused_mut, reason = "the Doctrine adapters add to the list")
    )]
    let mut constructors: Vec<(&str, &[&str], Vec<ParameterMetadata>, Constructor)> = vec![
        (
            ArrayPaginationAdapter::CLASS,
            &[
                OFFSET_ADAPTER_INTERFACE,
                LOOKAHEAD_ADAPTER_INTERFACE,
                CURSOR_ADAPTER_INTERFACE,
            ],
            Vec::new(),
            |_| {
                Ok(AdapterObject::value(
                    ArrayPaginationAdapter::CLASS,
                    Arc::new(ArrayPaginationAdapter::new()),
                ))
            },
        ),
        (
            CursorCodec::CLASS,
            &[CURSOR_CODEC_INTERFACE],
            vec![ParameterMetadata::new("secret", Some("string"))],
            new_cursor_codec,
        ),
        (
            PaginationInfoFormatter::CLASS,
            &[],
            vec![
                ParameterMetadata::new(
                    "translator",
                    Some("?Symfony\\Contracts\\Translation\\TranslatorInterface"),
                )
                .with_default(Value::Null),
            ],
            new_info_formatter,
        ),
        (
            Paginator::CLASS,
            &[PAGINATOR_INTERFACE],
            paginator_parameters(),
            |arguments| {
                Ok(Value::Object(new_object(PaginatorObject {
                    arguments: arguments.clone(),
                    paginator: Arc::new(OnceLock::new()),
                })))
            },
        ),
        (
            PaginationRenderer::CLASS,
            &[],
            vec![
                ParameterMetadata::new("twig", Some("Twig\\Environment")),
                ParameterMetadata::new("defaultTheme", Some("string"))
                    .with_default(Value::from(DEFAULT_THEME)),
            ],
            new_pagination_renderer,
        ),
        (
            PaginationExtension::CLASS,
            &[],
            vec![ParameterMetadata::new(
                "renderer",
                Some(PaginationRenderer::CLASS),
            )],
            new_pagination_extension,
        ),
    ];
    #[cfg(feature = "doctrine-dbal")]
    push_doctrine_constructors(&mut constructors);
    for (class, interfaces, parameters, constructor) in constructors {
        let mut metadata = registry
            .class(class)
            .map_or_else(
                || ClassMetadata::class(class).with_interfaces(interfaces),
                |c| (*c).clone(),
            )
            .with_constructor(constructor);
        if metadata.declared_method("__construct").is_none() && !parameters.is_empty() {
            metadata = metadata
                .with_method(MethodMetadata::public("__construct").with_parameters(parameters));
        }
        registry.add_class(metadata);
    }
}

/// The constructors of the Doctrine adapters.
#[cfg(feature = "doctrine-dbal")]
fn push_doctrine_constructors(
    constructors: &mut Vec<(&str, &[&str], Vec<ParameterMetadata>, Constructor)>,
) {
    constructors.push((
        DoctrineDbalAdapter::CLASS,
        &[
            OFFSET_ADAPTER_INTERFACE,
            LOOKAHEAD_ADAPTER_INTERFACE,
            CURSOR_ADAPTER_INTERFACE,
        ],
        Vec::new(),
        |_| {
            Ok(AdapterObject::value(
                DoctrineDbalAdapter::CLASS,
                Arc::new(DoctrineDbalAdapter),
            ))
        },
    ));
    #[cfg(feature = "doctrine-orm")]
    constructors.push((
        DoctrineOrmAdapter::CLASS,
        &[
            OFFSET_ADAPTER_INTERFACE,
            LOOKAHEAD_ADAPTER_INTERFACE,
            CURSOR_ADAPTER_INTERFACE,
        ],
        Vec::new(),
        |_| {
            Ok(AdapterObject::value(
                DoctrineOrmAdapter::CLASS,
                Arc::new(DoctrineOrmAdapter),
            ))
        },
    ));
}

/// The parameters of `Paginator::__construct()`.
fn paginator_parameters() -> Vec<ParameterMetadata> {
    let types = [
        "iterable",
        "?Symfony\\Component\\HttpFoundation\\RequestStack",
        "?Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface",
        "?Symfony\\UX\\Pagination\\PaginationInfoFormatter",
        "int",
        "string",
        "string",
        "?Symfony\\UX\\Pagination\\Cursor\\CursorCodecInterface",
        "int",
        "Symfony\\UX\\Pagination\\Navigation\\NavigationMode",
        "int",
    ];
    let defaults = [
        None,
        Some(Value::Null),
        Some(Value::Null),
        Some(Value::Null),
        Some(Value::from(20)),
        Some(Value::from("page")),
        Some(Value::from("cursor")),
        Some(Value::Null),
        Some(Value::from(100_000)),
        // NavigationMode::Sliding: an enum case the reflection cannot
        // give; the constructor's own default.
        None,
        Some(Value::from(5)),
    ];
    PAGINATOR_PARAMETERS
        .iter()
        .zip(types)
        .zip(defaults)
        .map(|((name, ty), default)| {
            let parameter = ParameterMetadata::new(name, Some(ty));
            match default {
                Some(default) => parameter.with_default(default),
                None if *name == "defaultNavigationMode" => ParameterMetadata {
                    is_optional: true,
                    ..parameter
                },
                None => parameter,
            }
        })
        .collect()
}
