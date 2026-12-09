//! Port of `Symfony\UX\LiveComponent\Util\LiveAttributesCollection`
//! (internal): a collection of HTML attributes useful for `LiveComponent`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/LiveAttributesCollection.php

use php_value::{Key, PhpArray, Thrown, Value};

use crate::util::json_util;

/// `final class LiveAttributesCollection`.
#[derive(Debug, Clone, Default)]
pub struct LiveAttributesCollection {
    attributes: PhpArray,
}

impl LiveAttributesCollection {
    /// `new LiveAttributesCollection()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `toArray()`: the attributes, arrays encoded as JSON objects.
    ///
    /// # Errors
    ///
    /// The `\JsonException` of `JsonUtil::encodeObject()`.
    pub fn to_array(&self) -> Result<PhpArray, Thrown> {
        let mut result = PhpArray::new();
        for (key, value) in self.attributes.iter() {
            let value = match value {
                Value::Array(array) => Value::from(json_util::encode_object(array)?.as_str()),
                other => other.clone(),
            };

            result.insert(key.clone(), value);
        }

        Ok(result)
    }

    fn set(&mut self, name: &str, value: Value) {
        self.attributes.insert(Key::from(name), value);
    }

    /// `setLiveController($componentName)`.
    pub fn set_live_controller(&mut self, component_name: &str) {
        self.set("data-controller", Value::from("live"));
        self.set("data-live-name-value", Value::from(component_name));
    }

    /// `setLiveId($id)`.
    pub fn set_live_id(&mut self, id: &str) {
        self.set("id", Value::from(id));
    }

    /// `setFingerprint($fingerprint)`.
    pub fn set_fingerprint(&mut self, fingerprint: &str) {
        self.set("data-live-fingerprint-value", Value::from(fingerprint));
    }

    /// `setProps($dehydratedProps)`.
    pub fn set_props(&mut self, dehydrated_props: PhpArray) {
        self.set("data-live-props-value", Value::Array(dehydrated_props));
    }

    /// `setPropsUpdatedFromParent($dehydratedProps)`.
    pub fn set_props_updated_from_parent(&mut self, dehydrated_props: PhpArray) {
        self.set(
            "data-live-props-updated-from-parent-value",
            Value::Array(dehydrated_props),
        );
    }

    /// `getProps()`.
    ///
    /// # Errors
    ///
    /// `\LogicException` before `setProps()`.
    pub fn get_props(&self) -> Result<PhpArray, Thrown> {
        match self.attributes.get(&Key::from("data-live-props-value")) {
            Some(Value::Array(props)) => Ok(props.clone()),
            _ => Err(Thrown::new(
                "LogicException",
                "You must call setProps() before calling getProps().",
                0,
            )),
        }
    }

    /// `setUrl($url)`.
    pub fn set_url(&mut self, url: &str) {
        self.set("data-live-url-value", Value::from(url));
    }

    /// `setListeners($listeners)`.
    pub fn set_listeners(&mut self, listeners: PhpArray) {
        self.set("data-live-listeners-value", Value::Array(listeners));
    }

    /// `setEventsToEmit($events)`.
    pub fn set_events_to_emit(&mut self, events: PhpArray) {
        self.set("data-live-events-to-emit-value", Value::Array(events));
    }

    /// `setBrowserEventsToDispatch($browserEventsToDispatch)`.
    pub fn set_browser_events_to_dispatch(&mut self, browser_events_to_dispatch: PhpArray) {
        self.set(
            "data-live-events-to-dispatch-value",
            Value::Array(browser_events_to_dispatch),
        );
    }

    /// `setRequestMethod($requestMethod)`.
    pub fn set_request_method(&mut self, request_method: &str) {
        self.set(
            "data-live-request-method-value",
            Value::from(request_method),
        );
    }

    /// `setFetchCredentials($fetchCredentials)`.
    pub fn set_fetch_credentials(&mut self, fetch_credentials: &str) {
        self.set(
            "data-live-fetch-credentials-value",
            Value::from(fetch_credentials),
        );
    }

    /// `setQueryUrlMapping($queryUrlMapping)`.
    pub fn set_query_url_mapping(&mut self, query_url_mapping: PhpArray) {
        self.set(
            "data-live-query-mapping-value",
            Value::Array(query_url_mapping),
        );
    }
}
