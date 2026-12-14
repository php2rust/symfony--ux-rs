//! The constructors of the bundle's run-time services (`config/services.php`).
//!
//! They make the ICS builder, the four providers, the registry over the
//! `ux_calendar_link.provider` services, the Twig runtime (a twig-bridge
//! `RuntimeObject`) and extension (an `ExtensionObject`).
//!
//! The registry reads its `tagged_iterator` when it is first used, not
//! in its constructor: a constructor here never resolves an iterator.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects; twig shares its extensions and runtimes (Rc)"
)]

use std::rc::Rc;
use std::result::Result as StdResult;
use std::sync::{Arc, OnceLock};

use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_clock::{AnyClock, Clock, SharedClock};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};
use symfony_framework_bundle::clock_services::ClockObject;
use symfony_twig_bridge::service::{ExtensionObject, RuntimeObject};
use twig::extension::Extension;
use twig::runtime_loader::Runtime;

use crate::exception::{Error, Result};
use crate::ics::ics_builder::{self, IcsBuilder};
use crate::provider::calendar_link_provider_interface::{
    CalendarLinkProviderInterface, INTERFACE as PROVIDER_INTERFACE,
};
use crate::provider::google_calendar_link_provider::{self, GoogleCalendarLinkProvider};
use crate::provider::ics_calendar_link_provider::{self, IcsCalendarLinkProvider};
use crate::provider::office365_calendar_link_provider::{self, Office365CalendarLinkProvider};
use crate::provider::outlook_calendar_link_provider::{self, OutlookCalendarLinkProvider};
use crate::registry::calendar_link_provider_registry::{
    self, CalendarLinkProviderRegistry, SharedProvider,
};
use crate::twig::ux_calendar_link_extension::{self, UxCalendarLinkExtension};
use crate::twig::ux_calendar_link_runtime::{self, UxCalendarLinkRuntime};

/// An `IcsBuilder` service.
#[derive(Debug, Clone)]
pub struct IcsBuilderObject(pub IcsBuilder);

impl PhpObject for IcsBuilderObject {
    fn class(&self) -> &str {
        ics_builder::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// A provider service.
#[derive(Debug, Clone)]
pub struct ProviderObject(pub SharedProvider);

impl PhpObject for ProviderObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(PROVIDER_INTERFACE)
    }
}

/// The `CalendarLinkProviderRegistry` service: the registry, made from
/// its `iterable $providers` argument when first used.
#[derive(Debug, Clone)]
pub struct RegistryObject {
    providers: Value,
    registry: Arc<OnceLock<StdResult<CalendarLinkProviderRegistry, Error>>>,
}

impl RegistryObject {
    /// A registry over `providers` (an array or a `tagged_iterator`).
    #[must_use]
    pub fn new(providers: Value) -> Self {
        Self {
            providers,
            registry: Arc::new(OnceLock::new()),
        }
    }

    /// The registry.
    ///
    /// # Errors
    ///
    /// A provider that is no `CalendarLinkProviderInterface`, or the
    /// container's exceptions while it makes the providers.
    pub fn registry(&self) -> Result<&CalendarLinkProviderRegistry> {
        self.registry
            .get_or_init(|| {
                let providers = iterated(&self.providers)?
                    .iter()
                    .map(provider_of)
                    .collect::<Result<Vec<_>>>()?;
                Ok(CalendarLinkProviderRegistry::new(providers))
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}

impl PhpObject for RegistryObject {
    fn class(&self) -> &str {
        calendar_link_provider_registry::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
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
                    .map_err(|e| Error::Service(e.to_string()))
            },
        ),
        _ => Ok(Vec::new()),
    }
}

/// The provider a service is.
fn provider_of(value: &Value) -> Result<SharedProvider> {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<ProviderObject>())
        .map(|provider| Arc::clone(&provider.0))
        .ok_or_else(|| {
            Error::Service(format!(
                "{}::__construct(): a provider must implement {PROVIDER_INTERFACE}, {} given",
                calendar_link_provider_registry::CLASS,
                value.debug_type()
            ))
        })
}

/// The argument at `index`, or named `name`.
fn argument(arguments: &PhpArray, index: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(index))
        .or_else(|| arguments.get(&Key::from(name)))
        .or_else(|| arguments.get(&Key::from(name.trim_start_matches('$'))))
        .cloned()
        .unwrap_or_default()
}

fn type_error(
    class: &str,
    position: usize,
    parameter: &str,
    expected: &str,
    value: &Value,
) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${parameter}) must be of type {expected}, {} given",
            value.debug_type()
        ),
    )
}

fn di_error(e: &Error) -> DiError {
    DiError::new(
        ErrorKind::Other(e.class().to_owned()),
        e.message().to_owned(),
    )
}

/// `new IcsBuilder(clock: $clock)`.
fn new_ics_builder(arguments: &PhpArray) -> DiResult<Value> {
    let clock = argument(arguments, 1, "$clock");
    let clock: Option<SharedClock> = if clock.is_null() {
        None
    } else {
        let clock = ClockObject::clock(&clock).ok_or_else(|| {
            type_error(
                ics_builder::CLASS,
                2,
                "clock",
                "Symfony\\Component\\Clock\\ClockInterface",
                &clock,
            )
        })?;
        Some(Arc::new(clock))
    };
    let builder = IcsBuilder::new(None, clock).map_err(|e| di_error(&e))?;
    Ok(Value::new_object(IcsBuilderObject(builder)))
}

/// A provider as a service value.
fn provider_value(provider: impl CalendarLinkProviderInterface + 'static) -> Value {
    Value::new_object(ProviderObject(Arc::new(provider)))
}

/// `new IcsCalendarLinkProvider($icsBuilder)`.
fn new_ics_provider(arguments: &PhpArray) -> DiResult<Value> {
    let builder = argument(arguments, 0, "$icsBuilder");
    let builder = builder
        .as_object()
        .and_then(|object| object.downcast_ref::<IcsBuilderObject>())
        .map(|object| object.0.clone())
        .ok_or_else(|| {
            type_error(
                ics_calendar_link_provider::CLASS,
                1,
                "icsBuilder",
                ics_builder::CLASS,
                &builder,
            )
        })?;
    Ok(provider_value(IcsCalendarLinkProvider::new(builder)))
}

/// `new UXCalendarLinkRuntime($registry)`.
fn new_runtime(arguments: &PhpArray) -> DiResult<Value> {
    let registry = argument(arguments, 0, "$registry");
    let registry = registry
        .as_object()
        .and_then(|object| object.downcast_ref::<RegistryObject>())
        .cloned()
        .ok_or_else(|| {
            type_error(
                ux_calendar_link_runtime::CLASS,
                1,
                "registry",
                calendar_link_provider_registry::CLASS,
                &registry,
            )
        })?;
    Ok(RuntimeObject::value(
        ux_calendar_link_runtime::CLASS,
        move || {
            let runtime: Runtime = Rc::new(UxCalendarLinkRuntime::new(registry.clone()));
            Ok(runtime)
        },
    ))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's run-time
/// services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 8] = [
        (ics_builder::CLASS, new_ics_builder),
        (google_calendar_link_provider::CLASS, |_| {
            Ok(provider_value(GoogleCalendarLinkProvider))
        }),
        (outlook_calendar_link_provider::CLASS, |_| {
            Ok(provider_value(OutlookCalendarLinkProvider))
        }),
        (office365_calendar_link_provider::CLASS, |_| {
            Ok(provider_value(Office365CalendarLinkProvider))
        }),
        (ics_calendar_link_provider::CLASS, new_ics_provider),
        (calendar_link_provider_registry::CLASS, |arguments| {
            Ok(Value::new_object(RegistryObject::new(argument(
                arguments,
                0,
                "$providers",
            ))))
        }),
        (ux_calendar_link_runtime::CLASS, new_runtime),
        (ux_calendar_link_extension::CLASS, |_| {
            Ok(ExtensionObject::value(
                ux_calendar_link_extension::CLASS,
                || {
                    let extension: Rc<dyn Extension> = Rc::new(UxCalendarLinkExtension);
                    Ok(extension)
                },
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

/// A clock as the `clock` service holds it: `new Clock($clock)`, for a
/// test that replaces the service (`$container->set('clock', ...)`).
#[must_use]
pub fn clock_value(clock: SharedClock) -> Value {
    ClockObject::value(Clock::new(Some(AnyClock::Symfony(clock)), None))
}
