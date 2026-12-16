//! Port of `Symfony\UX\Native\EventListener\DevServerEventListener`: in
//! debug, answers the main requests for a configuration's URL path with
//! the configuration as JSON.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/EventListener/DevServerEventListener.php

#![expect(
    clippy::disallowed_types,
    reason = "the configuration builder is a shared service, as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Handle, PhpString, Value};
use symfony_http_foundation::json_response::{JsonResponse, JsonResponseError};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::RequestEvent;

use crate::configuration_builder::ConfigurationBuilder;
use crate::error::Error;

/// `DevServerEventListener::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\EventListener\\DevServerEventListener";

/// `final class DevServerEventListener`.
#[derive(Debug, Clone)]
pub struct DevServerEventListener {
    configuration_builder: Arc<ConfigurationBuilder>,
}

impl DevServerEventListener {
    /// `new DevServerEventListener($configurationBuilder)`.
    #[must_use]
    pub const fn new(configuration_builder: Arc<ConfigurationBuilder>) -> Self {
        Self {
            configuration_builder,
        }
    }

    /// `onKernelRequest($event)`.
    ///
    /// # Errors
    ///
    /// What `getPathInfo()` and `new JsonResponse()` throw.
    pub fn on_kernel_request(&self, event: &mut RequestEvent) -> Result<(), Error> {
        if !event.is_main_request() {
            return Ok(());
        }

        let path_info: PhpString = event.get_request().with_mut(Request::get_path_info)?;
        let path_info = path_info.to_string_lossy().into_owned();
        if !self.configuration_builder.has(&path_info) {
            return Ok(());
        }

        let configuration = self.configuration_builder.get(&path_info)?;
        let response = JsonResponse::new(
            Value::Array(configuration.to_array()),
            200,
            Vec::<(&str, &str)>::new(),
            false,
        )
        .map_err(|e| match e {
            JsonResponseError::Exception(exception)
            | JsonResponseError::JsonWithPrevious { exception, .. } => Error::from(exception),
            JsonResponseError::Thrown(thrown) => Error::from(thrown),
        })?;
        event.set_response(Handle::new(Response::from(response)));
        event.stop_propagation();
        Ok(())
    }
}
