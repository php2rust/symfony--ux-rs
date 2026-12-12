//! Port of `Symfony\UX\LiveComponent\Test\TestLiveComponent`: a live
//! component that a test mounts, renders, and calls actions on through
//! requests to the booted kernel (a `KernelBrowser`).
//!
//! The factory, hydrator and metadata factory are the services of the
//! calling thread, so a `TestLiveComponent` is bound to its thread.
//!
//! Upstream: symfony/ux-live-component src/Test/TestLiveComponent.php

#![expect(
    clippy::disallowed_types,
    reason = "the hydrator and metadata factory are the thread's shared services (Rc)"
)]

use std::fmt;
use std::rc::Rc;

use php_value::json::{JSON_THROW_ON_ERROR, decode_assoc, encode};
use php_value::{Handle, Key, Object, PhpArray, PhpString, Thrown, Value};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_framework_bundle::test::SharedClient;
use symfony_http_foundation::response::Response;
use symfony_security_core::user::UserRef;
use symfony_ux_twig_component::component_factory::ComponentFactory;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::test::rendered_component::RenderedComponent;

use crate::attribute::as_live_component::AsLiveComponent;
use crate::live_component_hydrator::LiveComponentHydrator;
use crate::metadata::live_component_metadata_factory::{
    Error as MetadataError, LiveComponentMetadataFactory, live_component_class,
};

/// The `id` attribute a component gets when the data gives none.
const DUMMY_ID: &str =
    "in-a-real-scenario-it-would-already-have-one---provide-one-yourself-if-needed";

/// A Twig error as the PHP exception it is.
pub(crate) fn twig_thrown(error: &twig::Error) -> Thrown {
    Thrown::new(error.class(), PhpString::from(error.message()), 0)
}

fn metadata_thrown(error: MetadataError) -> Thrown {
    match error {
        MetadataError::Twig(error) => twig_thrown(&error),
        MetadataError::Thrown(thrown) => thrown,
    }
}

fn browser_thrown(error: symfony_browser_kit::Error) -> Thrown {
    match error {
        symfony_browser_kit::Error::Thrown(thrown) => thrown,
        other => Thrown::new(other.class(), other.message(), 0),
    }
}

fn logic(message: &str) -> Thrown {
    Thrown::new("LogicException", message, 0)
}

/// `json_encode($value, JSON_THROW_ON_ERROR)`.
fn json_encode(value: &Value) -> Result<String, Thrown> {
    encode(value, JSON_THROW_ON_ERROR, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .ok_or_else(|| {
            Thrown::new(
                "JsonException",
                "Malformed UTF-8 characters, possibly incorrectly encoded",
                5,
            )
        })
}

/// `json_decode($json, true, flags: JSON_THROW_ON_ERROR)`.
fn json_decode(json: &str) -> Result<PhpArray, Thrown> {
    match decode_assoc(json.as_bytes(), 512, false) {
        Ok(Value::Array(array)) => Ok(array),
        Ok(_) => Ok(PhpArray::new()),
        Err(error) => Err(Thrown::new("JsonException", error.message(), error.code())),
    }
}

/// `final class TestLiveComponent`.
pub struct TestLiveComponent {
    metadata: ComponentMetadata,
    name: String,
    data: PhpArray,
    factory: ComponentFactory,
    client: SharedClient,
    hydrator: Rc<LiveComponentHydrator>,
    metadata_factory: Rc<LiveComponentMetadataFactory>,
    router: Value,
    performed_initial_request: bool,
    locale: Option<String>,
}

impl fmt::Debug for TestLiveComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestLiveComponent")
            .field("name", &self.name)
            .field("performed_initial_request", &self.performed_initial_request)
            .finish_non_exhaustive()
    }
}

impl TestLiveComponent {
    /// `new TestLiveComponent($metadata, $data, $factory, $client,
    /// $hydrator, $metadataFactory, $router)` (internal): the client
    /// throws exceptions, and the component gets an `id` attribute.
    ///
    /// # Errors
    ///
    /// The metadata's, for a component without a name.
    pub fn new(
        metadata: ComponentMetadata,
        data: PhpArray,
        factory: ComponentFactory,
        client: SharedClient,
        hydrator: Rc<LiveComponentHydrator>,
        metadata_factory: Rc<LiveComponentMetadataFactory>,
        router: Value,
    ) -> Result<Self, Thrown> {
        client.with_mut(|browser| browser.catch_exceptions(false));
        let mut data = data;
        let mut attributes = match data.get(&Key::from("attributes")) {
            Some(Value::Array(attributes)) => attributes.clone(),
            _ => PhpArray::new(),
        };
        if attributes.get(&Key::from("id")).is_none_or(Value::is_null) {
            attributes.insert("id", Value::from(DUMMY_ID));
        }
        data.insert("attributes", Value::Array(attributes));
        let name = metadata
            .name()
            .map_err(|e| twig_thrown(&e))?
            .to_string_lossy()
            .into_owned();
        Ok(Self {
            metadata,
            name,
            data,
            factory,
            client,
            hydrator,
            metadata_factory,
            router,
            performed_initial_request: false,
            locale: None,
        })
    }

    /// `render()`: the HTML of the last response.
    ///
    /// # Errors
    ///
    /// What the first request throws.
    pub fn render(&mut self) -> Result<RenderedComponent, Thrown> {
        let response = self.response()?;
        // getContent(): false for a streamed response
        let html = response.with(|response| {
            response
                .get_content()
                .map_or_default(|content| content.to_string_lossy().into_owned())
        });
        Ok(RenderedComponent::new(html))
    }

    /// `component()`: a new component hydrated from the props of the
    /// last response.
    ///
    /// # Errors
    ///
    /// What the factory, the hydrator or the request throws.
    pub fn component(&mut self) -> Result<Object, Thrown> {
        let component = self
            .factory
            .get(self.name.as_bytes())
            .map_err(|e| twig_thrown(&e))?;
        let metadata = self
            .metadata_factory
            .get_metadata(self.name.as_bytes())
            .map_err(metadata_thrown)?;
        let props = self.props()?;
        self.hydrator.hydrate(
            &component,
            props,
            &PhpArray::new(),
            &metadata,
            PhpArray::new(),
        )?;
        Ok(component)
    }

    /// `actingAs($user, $firewallContext)`: logs the user in on the raw
    /// client (in case the entire component requires authentication).
    ///
    /// # Errors
    ///
    /// What the client's `loginUser()` throws.
    pub fn acting_as(
        &mut self,
        user: UserRef,
        firewall_context: &str,
    ) -> Result<&mut Self, Thrown> {
        // we call loginUser() on the raw client in case the entire component requires authentication
        self.client
            .with_mut(|browser| browser.login_user(user, firewall_context, PhpArray::new()))
            .map_err(browser_thrown)?;

        Ok(self)
    }

    /// `call($action, $arguments, $files)`.
    ///
    /// # Errors
    ///
    /// What the request throws.
    pub fn call(
        &mut self,
        action: &str,
        arguments: PhpArray,
        files: PhpArray,
    ) -> Result<&mut Self, Thrown> {
        let mut content = PhpArray::new();
        content.insert("args", Value::Array(arguments));
        self.request(content, Some(action), files)
    }

    /// `emit($event, $arguments)`: the component's listeners of the
    /// event, as an action or a batch.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for an event no listener listens to,
    /// and what the request throws.
    pub fn emit(&mut self, event: &str, arguments: PhpArray) -> Result<&mut Self, Thrown> {
        let component = self.component()?;
        let listeners = live_component_class(component.class())
            .map_or_default(|class| AsLiveComponent::live_listeners(&class));
        let mut actions = Vec::new();

        for listener in &listeners {
            let listener_event = listener
                .get(&Key::from("event"))
                .and_then(Value::to_php_string);
            if listener_event.is_some_and(|e| e.as_bytes() == event.as_bytes()) {
                let mut action = PhpArray::new();
                action.insert(
                    "name",
                    listener
                        .get(&Key::from("action"))
                        .cloned()
                        .unwrap_or_default(),
                );
                action.insert("args", Value::Array(arguments.clone()));
                actions.push(action);
            }
        }

        if actions.is_empty() {
            return Err(Thrown::new(
                "InvalidArgumentException",
                format!(
                    "Event \"{event}\" does not exist on component \"{}\".",
                    self.name
                ),
                0,
            ));
        }

        if 1 == listeners.len() {
            let name = actions[0]
                .get(&Key::from("name"))
                .and_then(Value::to_php_string)
                .map_or_default(|name| name.to_string_lossy().into_owned());
            return self.call(&name, arguments, PhpArray::new());
        }

        let mut content = PhpArray::new();
        content.insert(
            "actions",
            Value::Array(PhpArray::list(actions.into_iter().map(Value::Array))),
        );
        self.request(content, Some("_batch"), PhpArray::new())
    }

    /// `set($prop, $value)`.
    ///
    /// # Errors
    ///
    /// What the request throws.
    pub fn set(&mut self, prop: &str, value: Value) -> Result<&mut Self, Thrown> {
        let mut updated = PhpArray::new();
        updated.insert(prop, value);
        let mut content = PhpArray::new();
        content.insert("updated", Value::Array(updated));
        self.request(content, None, PhpArray::new())
    }

    /// `refresh()`.
    ///
    /// # Errors
    ///
    /// What the request throws.
    pub fn refresh(&mut self) -> Result<&mut Self, Thrown> {
        self.request(PhpArray::new(), None, PhpArray::new())
    }

    /// `response()`: the response of the last request (the first one
    /// is made now if none was).
    ///
    /// # Errors
    ///
    /// What the first request throws, and a client without a response.
    pub fn response(&mut self) -> Result<Handle<Response>, Thrown> {
        let client = self.client()?;
        client.with(|browser| browser.get_response().cloned().map_err(browser_thrown))
    }

    /// `submitForm($formValues, $action)`.
    ///
    /// # Errors
    ///
    /// What the request throws.
    pub fn submit_form(
        &mut self,
        form_values: &PhpArray,
        action: Option<&str>,
    ) -> Result<&mut Self, Thrown> {
        let flatten_values = flatten_form_values(form_values, "");
        let mut content = PhpArray::new();
        content.insert(
            "validatedFields",
            Value::Array(PhpArray::list(flatten_values.keys().map(|key| match key {
                Key::Int(i) => Value::Int(*i),
                Key::Str(s) => Value::String(s.clone()),
            }))),
        );
        content.insert("updated", Value::Array(flatten_values));
        // ['updated' => ..., 'validatedFields' => ...]
        let mut ordered = PhpArray::new();
        for key in ["updated", "validatedFields"] {
            ordered.insert(
                key,
                content.get(&Key::from(key)).cloned().unwrap_or_default(),
            );
        }
        self.request(ordered, action, PhpArray::new())
    }

    /// `setRouteLocale($locale)` (experimental): the next request mounts
    /// the component again, on the route of that locale.
    pub fn set_route_locale(&mut self, locale: &str) -> &mut Self {
        self.performed_initial_request = false;
        self.locale = Some(locale.to_owned());
        self
    }

    /// `$this->router->generate($route, array_filter($parameters))`.
    fn generate(&self, parameters: &[(&str, Option<String>)]) -> Result<String, Thrown> {
        let route = self.metadata.get("route", Value::Null);
        let mut filtered = PhpArray::new();
        for (name, value) in parameters {
            if let Some(value) = value {
                filtered.insert(*name, Value::from(value.as_str()));
            }
        }
        let url = self
            .router
            .as_object()
            .and_then(|router| router.call_method("generate", &[route, Value::Array(filtered)]))
            .unwrap_or_else(|| Err(logic("The router cannot generate URLs.")))?;
        Ok(url
            .to_php_string()
            .map_or_default(|url| url.to_string_lossy().into_owned()))
    }

    fn request(
        &mut self,
        content: PhpArray,
        action: Option<&str>,
        files: PhpArray,
    ) -> Result<&mut Self, Thrown> {
        let client = self.client()?;
        let url = self.generate(&[
            ("_live_component", Some(self.name.clone())),
            ("_live_action", action.map(str::to_owned)),
            ("_locale", self.locale.clone()),
        ])?;
        let mut data = content;
        data.insert("props", Value::Array(self.props()?));
        let mut parameters = PhpArray::new();
        parameters.insert("data", Value::from(json_encode(&Value::Array(data))?));
        client
            .with_mut(|browser| {
                browser.request(
                    "POST",
                    &url,
                    RequestOptions {
                        parameters,
                        files,
                        ..RequestOptions::default()
                    },
                )
            })
            .map_err(browser_thrown)?;
        Ok(self)
    }

    /// The props of the component in the last response.
    fn props(&mut self) -> Result<PhpArray, Thrown> {
        let client = self.client()?;
        let props = client.with(|browser| -> Result<Option<String>, Thrown> {
            let crawler = browser.get_crawler().map_err(browser_thrown)?;
            let node = crawler
                .filter("[data-live-props-value]")
                .map_err(|e| Thrown::new("RuntimeException", e.to_string(), 0))?;
            if 0 == node.count() {
                return Ok(None);
            }
            node.attr("data-live-props-value", None)
                .map_err(|e| Thrown::new("InvalidArgumentException", e.to_string(), 0))
        })?;
        let Some(props) = props else {
            return Err(logic(
                "A live component action has redirected and you can no longer access the component.",
            ));
        };
        json_decode(&props)
    }

    /// The client, after the request that renders the component first.
    fn client(&mut self) -> Result<SharedClient, Thrown> {
        if self.performed_initial_request {
            return Ok(self.client.clone());
        }

        let mounted = self
            .factory
            .create(self.name.as_bytes(), self.data.clone())
            .map_err(|e| twig_thrown(&e))?;
        let metadata = self
            .metadata_factory
            .get_metadata(mounted.name())
            .map_err(metadata_thrown)?;
        let props =
            self.hydrator
                .dehydrate(mounted.component(), mounted.attributes(), &metadata)?;
        let props = Value::Array(props.get_props().clone());

        let method = self
            .metadata
            .get("method", Value::Null)
            .to_php_string()
            .map_or_default(|method| method.to_string_lossy().to_ascii_uppercase());
        let (method, url, options) = if "POST" == method {
            let url = self.generate(&[
                ("_live_component", Some(self.name.clone())),
                ("_locale", self.locale.clone()),
            ])?;
            let mut data = PhpArray::new();
            data.insert("props", props);
            let mut parameters = PhpArray::new();
            parameters.insert("data", Value::from(json_encode(&Value::Array(data))?));
            let options = RequestOptions {
                parameters,
                ..RequestOptions::default()
            };
            ("POST", url, options)
        } else {
            let url = self.generate(&[
                ("_live_component", Some(self.name.clone())),
                ("_locale", self.locale.clone()),
                ("props", Some(json_encode(&props)?)),
            ])?;
            ("GET", url, RequestOptions::default())
        };
        self.client
            .with_mut(|browser| browser.request(method, &url, options))
            .map_err(browser_thrown)?;

        self.performed_initial_request = true;

        Ok(self.client.clone())
    }

    /// `getEmittedEvent($render, $eventName)`.
    ///
    /// # Errors
    ///
    /// What [`Self::get_emitted_events`] throws.
    pub fn get_emitted_event(
        render: &RenderedComponent,
        event_name: &str,
    ) -> Result<Option<PhpArray>, Thrown> {
        Ok(find_event(Self::get_emitted_events(render)?, event_name))
    }

    /// `getEmittedEvents($render)`: the `data-live-events-to-emit-value`
    /// of the component.
    ///
    /// # Errors
    ///
    /// `\JsonException` for an attribute that is not JSON.
    pub fn get_emitted_events(render: &RenderedComponent) -> Result<Vec<PhpArray>, Thrown> {
        events(render, "data-live-events-to-emit-value")
    }

    /// `getDispatchedBrowserEvent($render, $eventName)`.
    ///
    /// # Errors
    ///
    /// What [`Self::get_dispatched_browser_events`] throws.
    pub fn get_dispatched_browser_event(
        render: &RenderedComponent,
        event_name: &str,
    ) -> Result<Option<PhpArray>, Thrown> {
        Ok(find_event(
            Self::get_dispatched_browser_events(render)?,
            event_name,
        ))
    }

    /// `getDispatchedBrowserEvents($render)`: the
    /// `data-live-events-to-dispatch-value` of the component.
    ///
    /// # Errors
    ///
    /// `\JsonException` for an attribute that is not JSON.
    pub fn get_dispatched_browser_events(
        render: &RenderedComponent,
    ) -> Result<Vec<PhpArray>, Thrown> {
        events(render, "data-live-events-to-dispatch-value")
    }

    /// `getName()`.
    #[must_use]
    pub fn get_name(&self) -> &str {
        &self.name
    }
}

/// The first event named `event_name`.
fn find_event(events: Vec<PhpArray>, event_name: &str) -> Option<PhpArray> {
    events.into_iter().find(|event| {
        event
            .get(&Key::from("event"))
            .and_then(Value::to_php_string)
            .is_some_and(|name| name.as_bytes() == event_name.as_bytes())
    })
}

/// The JSON list in `attribute` of the `[data-live-name-value]` element.
fn events(render: &RenderedComponent, attribute: &str) -> Result<Vec<PhpArray>, Thrown> {
    let invalid = |e: &dyn fmt::Display| Thrown::new("InvalidArgumentException", e.to_string(), 0);
    let crawler = render.crawler().map_err(|e| invalid(&e))?;
    let value = crawler
        .filter("[data-live-name-value]")
        .map_err(|e| invalid(&e))?
        .attr(attribute, None)
        .map_err(|e| invalid(&e))?;
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    Ok(json_decode(&value)?
        .values()
        .filter_map(|event| match event {
            Value::Array(event) => Some(event.clone()),
            _ => None,
        })
        .collect())
}

/// `flattenFormValues($values, $prefix)`.
fn flatten_form_values(values: &PhpArray, prefix: &str) -> PhpArray {
    let mut result = PhpArray::new();

    for (key, value) in values.iter() {
        let key = match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => s.to_string_lossy().into_owned(),
        };
        if let Value::Array(value) = value {
            // $result += ...
            for (inner_key, inner_value) in
                flatten_form_values(value, &format!("{prefix}{key}.")).iter()
            {
                if result.get(inner_key).is_none() {
                    result.insert(inner_key.clone(), inner_value.clone());
                }
            }
        } else {
            result.insert(format!("{prefix}{key}").as_str(), value.clone());
        }
    }

    result
}
