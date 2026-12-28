//! Port of `Symfony\UX\LiveComponent\EventListener\LiveUrlSubscriber`.
//!
//! On a live component request, the `X-Live-Url` response header is the
//! URL of the page with the component's `url` live props in its path or
//! query string.
//!
//! The metadata factory, the hydrator and the router come from a
//! [`LiveServiceLocator`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/EventListener/LiveUrlSubscriber.php
#![expect(
    clippy::disallowed_types,
    reason = "the service locator is shared with the container (Arc), as PHP shares it"
)]

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php_value::url::http_build_query;
use php_value::vars::parse_str;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_routing::request_context_object::RequestContextObject;
use symfony_ux_twig_component::mounted_component::{MountedComponent, MountedComponentHandle};
use twig::Error;

use crate::metadata::live_component_metadata_factory::Error as MetadataError;
use crate::service_locator::LiveServiceLocator;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\EventListener\\LiveUrlSubscriber";

/// `LiveUrlSubscriber::URL_HEADER`.
const URL_HEADER: &str = "X-Live-Url";

/// `LiveUrlSubscriber::HTML_CONTENT_TYPE`.
const HTML_CONTENT_TYPE: &str = "application/vnd.live-component+html";

/// The namespace of `Symfony\Component\Routing\Exception\ExceptionInterface`
/// and of the exceptions that implement it.
const ROUTING_EXCEPTION: &str = "Symfony\\Component\\Routing\\Exception\\";

/// `class LiveUrlSubscriber`.
pub struct LiveUrlSubscriber {
    container: Arc<dyn LiveServiceLocator>,
}

impl fmt::Debug for LiveUrlSubscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveUrlSubscriber").finish_non_exhaustive()
    }
}

/// `$object->$method(...$arguments)` on a service.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(target) = object else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
            0,
        ));
    };
    target.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", target.class()),
            0,
        ))
    })
}

/// `(string) $value`.
fn text(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// The `MountedComponent` of the `_mounted_component` attribute.
fn mounted_of(value: &Value) -> Option<MountedComponentHandle> {
    match value {
        Value::Object(object) => {
            let any: Arc<dyn Any + Send + Sync> = object.clone();
            any.downcast::<MountedComponent>().ok()
        }
        _ => None,
    }
}

/// `[...$a, ...$b]`: string keys of `b` replace those of `a`, integer
/// keys are renumbered.
fn spread(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => drop(merged.push(value.clone())),
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

impl LiveUrlSubscriber {
    /// `new LiveUrlSubscriber($container)`.
    #[must_use]
    pub fn new(container: Arc<dyn LiveServiceLocator>) -> Self {
        Self { container }
    }

    /// `getSubscribedEvents()`.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::RESPONSE,
            Subscription::Method("onKernelResponse"),
        )]
    }

    /// `onKernelResponse($event)`.
    ///
    /// # Errors
    ///
    /// What the metadata factory, the hydrator and the router throw.
    pub fn on_kernel_response(&self, event: &ResponseEvent) -> Result<(), Error> {
        let request = event.get_request().clone();
        if !event.is_main_request()
            || !event.get_response().with(Response::is_successful)
            // only the render of the component carries its URL, not a redirect or the
            // error page of a denied request
            || !event.get_response().with(|r| {
                r.headers()
                    .get("Content-Type", None)
                    .is_some_and(|t| t.as_bytes().starts_with(HTML_CONTENT_TYPE.as_bytes()))
            })
            || !request.with(|r| r.attributes().has("_live_component"))
            || !request.with(|r| r.attributes().has("_mounted_component"))
        {
            return Ok(());
        }
        let previous_live_url = request
            .with(|r| r.headers().get(URL_HEADER, None))
            .filter(|url| Value::String(url.clone()).is_truthy());
        let Some(previous_live_url) = previous_live_url else {
            return Ok(());
        };

        let attribute = request.with(|r| r.attributes().get("_mounted_component", Value::Null));
        let Some(mounted) = mounted_of(&attribute) else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::extractUrlLiveProps(): Argument #1 ($mounted) must be of type Symfony\\UX\\TwigComponent\\MountedComponent, {} given",
                    attribute.debug_type()
                ),
                0,
            )
            .into());
        };

        let (path_props, query_props) = self.extract_url_live_props(&mounted)?;

        if path_props.is_empty() && query_props.is_empty() {
            return Ok(());
        }

        let new_url =
            self.generate_new_live_url(previous_live_url.as_bytes(), &path_props, &query_props)?;
        event
            .get_response()
            .with_mut(|r| {
                r.headers_mut()
                    .set(URL_HEADER.as_bytes(), PhpString::from(new_url), true)?;
                // the header is built from the URL of the page, so a shared cache must
                // not serve it to other pages
                r.set_vary(URL_HEADER, false).map(|_| ())
            })
            .map_err(|e| {
                Error::exception(e.class().name(), e.message().to_string_lossy().into_owned())
            })?;
        Ok(())
    }

    /// `extractUrlLiveProps($mounted)`: the path props and the query
    /// props.
    fn extract_url_live_props(
        &self,
        mounted: &MountedComponent,
    ) -> Result<(PhpArray, PhpArray), Error> {
        let mut path_props = PhpArray::new();
        let mut query_props = PhpArray::new();

        let mounted_metadata = self
            .container
            .metadata_factory()?
            .get_metadata(mounted.name())
            .map_err(|e| match e {
                MetadataError::Twig(e) => e,
                MetadataError::Thrown(e) => e.into(),
            })?;

        let url_mappings = mounted_metadata.get_all_url_mappings(mounted.component())?;
        if !url_mappings.is_empty() {
            let dehydrated_props = self.container.hydrator()?.dehydrate(
                mounted.component(),
                mounted.attributes(),
                &mounted_metadata,
            )?;
            let props = dehydrated_props.get_props();

            for (name, url_mapping) in url_mappings {
                if let Some(value) = props.get(&Key::from(name.as_str())) {
                    let key = Key::from(url_mapping.as_.as_deref().unwrap_or(&name));
                    if url_mapping.map_path {
                        path_props.insert(key, value.clone());
                    } else {
                        query_props.insert(key, value.clone());
                    }
                }
            }
        }

        Ok((path_props, query_props))
    }

    /// `generateNewLiveUrl($previousUrl, $pathProps, $queryProps)`.
    fn generate_new_live_url(
        &self,
        previous_url: &[u8],
        path_props: &PhpArray,
        query_props: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let (previous_path, previous_query_string) = previous_url
            .iter()
            .position(|&b| b == b'?')
            .map_or((previous_url, None), |at| {
                (&previous_url[..at], Some(&previous_url[at + 1..]))
            });

        let mut new_url = previous_path.to_vec();
        let mut new_query_string = previous_query_string.map(<[u8]>::to_vec);

        if !path_props.is_empty() {
            let router = self.container.router()?;
            let context = call(&router, "getContext", &[])?;
            // Re-create a context for the URL rendering the current LiveComponent
            let tmp_context = RequestContextObject::of(&context).map(|context| {
                let mut tmp = context.get();
                tmp.set_method("GET");
                RequestContextObject::value(tmp)
            });
            let generated = tmp_context
                .ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        format!(
                            "A Symfony\\Component\\Routing\\RequestContext was expected, {} given",
                            context.debug_type()
                        ),
                        0,
                    )
                })
                .and_then(|tmp_context| {
                    call(&router, "setContext", &[tmp_context])?;
                    Self::generate(&router, previous_path, path_props)
                });
            // finally
            call(&router, "setContext", &[context])?;
            match generated {
                Ok(url) => new_url = url,
                // reuse the previous URL path
                Err(e) if e.class.starts_with(ROUTING_EXCEPTION) => {}
                Err(e) => return Err(e.into()),
            }
        }

        if !query_props.is_empty() {
            let previous_query_props = previous_query_string.map_or_else(PhpArray::new, parse_str);

            new_query_string = http_build_query(&spread(&previous_query_props, query_props), b"&");
        }

        if let Some(query) =
            new_query_string.filter(|q| Value::String(PhpString::from(q.clone())).is_truthy())
        {
            new_url.push(b'?');
            new_url.extend_from_slice(&query);
        }
        Ok(new_url)
    }

    /// The route matching `previous_path`, generated with `path_props`.
    fn generate(
        router: &Value,
        previous_path: &[u8],
        path_props: &PhpArray,
    ) -> Result<Vec<u8>, Thrown> {
        let route_matched = match call(
            router,
            "match",
            &[Value::String(PhpString::from(previous_path.to_vec()))],
        )? {
            Value::Array(matched) => matched,
            _ => PhpArray::new(),
        };
        let mut route_params = PhpArray::new();
        for (key, value) in route_matched.iter() {
            if matches!(key, Key::Str(k) if k.as_bytes() == b"_route" || k.as_bytes() == b"_controller")
            {
                continue;
            }
            let value = path_props.get(key).unwrap_or(value).clone();
            route_params.insert(key.clone(), value);
        }

        let route = route_matched
            .get(&Key::from("_route"))
            .cloned()
            .unwrap_or_default();
        Ok(text(&call(
            router,
            "generate",
            &[route, Value::Array(route_params)],
        )?))
    }
}

impl Callable for LiveUrlSubscriber {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onKernelResponse" => {
                let given = event.class();
                let event = event.downcast_mut::<ResponseEvent>().ok_or_else(|| {
                    symfony_event_dispatcher::Throwable::from(format!(
                        "{CLASS}::onKernelResponse(): Argument #1 ($event) must be of type {}, {given} given",
                        ResponseEvent::CLASS
                    ))
                })?;
                self.on_kernel_response(event)
                    .map_err(symfony_event_dispatcher::Throwable::from)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for LiveUrlSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
