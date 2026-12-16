//! Port of `Symfony\UX\Autocomplete\Controller\AutocompleteController`
//! and its subclass `EntityAutocompleteController`: the JSON results of
//! an autocompleter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/Controller/AutocompleteController.php src/Controller/EntityAutocompleteController.php

#![expect(
    clippy::disallowed_types,
    reason = "throwables are shared (Arc), as the kernel takes them"
)]

use std::error::Error;
use std::sync::Arc;

use php_value::base64::decode as base64_decode;
use php_value::json::decode_assoc;
use php_value::{Handle, Key, PhpArray, Thrown, Value};
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::{HttpArgs, HttpException, Throwable};
use symfony_security_core::exception::Error as SecurityError;

use crate::autocomplete_results_executor::{ACCESS_DENIED_EXCEPTION, AutocompleteResultsExecutor};
use crate::autocompleter_registry::AutocompleterRegistry;
use crate::checksum::checksum_calculator::ChecksumCalculator;
use crate::form::autocomplete_choice_type_extension::CHECKSUM_KEY;
use crate::url_generator::UrlGenerator;

/// `AutocompleteController::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\Controller\\AutocompleteController";

/// `EntityAutocompleteController::class`: the same controller.
pub const ENTITY_CLASS: &str =
    "Symfony\\UX\\Autocomplete\\Controller\\EntityAutocompleteController";

/// `AutocompleteController::EXTRA_OPTIONS`.
pub const EXTRA_OPTIONS: &str = "extra_options";

/// `class AutocompleteController`.
#[derive(Debug, Clone)]
pub struct AutocompleteController {
    autocomplete_field_registry: AutocompleterRegistry,
    autocomplete_results_executor: AutocompleteResultsExecutor,
    url_generator: UrlGenerator,
    checksum_calculator: ChecksumCalculator,
}

/// A throwable from an exception of the autocomplete code.
fn throwable(thrown: Thrown) -> Throwable {
    Arc::new(thrown)
}

/// What the executor throws: its `AccessDeniedException` is Security's,
/// which the firewall's exception listener handles.
fn executor_error(thrown: Thrown) -> Throwable {
    if thrown.class == ACCESS_DENIED_EXCEPTION {
        return Arc::new(SecurityError::access_denied(
            thrown.message.to_string_lossy().into_owned(),
        ));
    }
    throwable(thrown)
}

/// A throwable from another error.
fn error<E: Error + Send + Sync + 'static>(e: E) -> Throwable {
    Arc::new(e)
}

/// `new BadRequestHttpException($message, $previous)`.
fn bad_request(message: &str, previous: Option<Throwable>) -> Throwable {
    let mut args = HttpArgs::message(message);
    args.previous = previous;
    Arc::new(HttpException::bad_request(args))
}

/// `array_merge($a, $b)`: string keys of `b` replace those of `a`, int
/// keys are renumbered.
fn array_merge(arrays: &[&PhpArray]) -> PhpArray {
    let mut merged = PhpArray::new();
    for array in arrays {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    // a new list always has a next index
                    let _ = merged.push(value.clone());
                }
                Key::Str(_) => {
                    merged.insert(key.clone(), value.clone());
                }
            }
        }
    }
    merged
}

impl AutocompleteController {
    /// `new AutocompleteController($autocompleteFieldRegistry,
    /// $autocompleteResultsExecutor, $urlGenerator, $checksumCalculator)`.
    #[must_use]
    pub const fn new(
        autocomplete_field_registry: AutocompleterRegistry,
        autocomplete_results_executor: AutocompleteResultsExecutor,
        url_generator: UrlGenerator,
        checksum_calculator: ChecksumCalculator,
    ) -> Self {
        Self {
            autocomplete_field_registry,
            autocomplete_results_executor,
            url_generator,
            checksum_calculator,
        }
    }

    /// `__invoke($alias, $request)`.
    ///
    /// # Errors
    ///
    /// A `NotFoundHttpException` for an unknown alias, a
    /// `BadRequestHttpException` for bad extra options, and what the
    /// autocompleter throws.
    pub fn invoke(&self, alias: &str, request: &Handle<Request>) -> Result<Response, Throwable> {
        let Some(autocompleter) = self
            .autocomplete_field_registry
            .get_autocompleter(alias)
            .map_err(throwable)?
        else {
            return Err(Arc::new(HttpException::not_found(HttpArgs::message(
                format!(
                    "No autocompleter found for \"{alias}\". Available autocompleters are: ({})",
                    self.autocomplete_field_registry
                        .get_autocompleter_names()
                        .join(", ")
                ),
            ))));
        };

        if autocompleter.is_options_aware() {
            let extra_options =
                request.with(|request| self.get_extra_options_from_request(request))?;
            let mut options = PhpArray::new();
            options.insert(Key::from(EXTRA_OPTIONS), Value::Array(extra_options));
            if let Some(result) = autocompleter.set_options(options) {
                result.map_err(throwable)?;
            }
        }

        let (page, query) = request.with(|request| {
            let page = request.query().get_int("page", 1).map_err(error)?;
            let query = request
                .query()
                .get("query", Value::from(""))
                .map_err(error)?
                .to_php_string()
                .unwrap_or_default();
            Ok::<_, Throwable>((page, query))
        })?;
        let mut next_page = Value::Null;

        let data = self
            .autocomplete_results_executor
            .fetch_results(&autocompleter, &query.to_string_lossy(), page)
            .map_err(executor_error)?;

        if data.has_next_page {
            let (route, parameters) = request.with(|request| {
                let route_params = request
                    .attributes()
                    .all_of("_route_params")
                    .map_err(error)?;
                let mut page_parameter = PhpArray::new();
                page_parameter.insert(Key::from("page"), Value::Int(page.saturating_add(1)));
                let parameters =
                    array_merge(&[&route_params, request.query().all(), &page_parameter]);

                let route = request
                    .attributes()
                    .get("_route", Value::Null)
                    .to_php_string()
                    .unwrap_or_default();
                Ok::<_, Throwable>((route, parameters))
            })?;
            next_page = Value::from(
                self.url_generator
                    .generate(&route.to_string_lossy(), parameters)
                    .map_err(throwable)?
                    .as_str(),
            );
        }

        let results = if data.optgroups.is_empty() {
            Value::Array(PhpArray::list(data.results.into_iter().map(Value::Array)))
        } else {
            let mut results = PhpArray::new();
            results.insert(
                Key::from("options"),
                Value::Array(PhpArray::list(data.results.into_iter().map(Value::Array))),
            );
            results.insert(
                Key::from("optgroups"),
                Value::Array(PhpArray::list(data.optgroups.into_iter().map(Value::Array))),
            );
            Value::Array(results)
        };
        let mut body = PhpArray::new();
        body.insert(Key::from("results"), results);
        body.insert(Key::from("next_page"), next_page);

        let response =
            JsonResponse::new(Value::Array(body), 200, Vec::<(&str, &str)>::new(), false)
                .map_err(error)?;
        Ok(response.into())
    }

    /// `getExtraOptionsFromRequest($request)`.
    fn get_extra_options_from_request(&self, request: &Request) -> Result<PhpArray, Throwable> {
        if !request.query().has(EXTRA_OPTIONS) {
            return Ok(PhpArray::new());
        }

        let encoded = request
            .query()
            .get_string(EXTRA_OPTIONS, "")
            .map_err(error)?;
        // `json_decode(base64_decode(...), true, flags: JSON_THROW_ON_ERROR)`
        let extra_options = match decode_assoc(&base64_decode(encoded.as_bytes()), 512, false) {
            Ok(Value::Array(extra_options)) => extra_options,
            Ok(other) => {
                return Err(throwable(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::decodeExtraOptions(): Return value must be of type array, {} returned",
                        other.debug_type()
                    ),
                    0,
                )));
            }
            Err(e) => {
                let previous = throwable(Thrown::new("JsonException", e.message(), e.code()));
                return Err(bad_request(
                    "The extra options cannot be parsed.",
                    Some(previous),
                ));
            }
        };

        let Some(checksum) = extra_options.get(&Key::from(CHECKSUM_KEY)) else {
            return Err(bad_request(
                "The extra options are missing the checksum.",
                None,
            ));
        };

        self.validate_extra_options_checksum(checksum, &extra_options)?;

        Ok(extra_options)
    }

    /// `validateExtraOptionsChecksum($checksum, $extraOptions)`.
    fn validate_extra_options_checksum(
        &self,
        checksum: &Value,
        extra_options: &PhpArray,
    ) -> Result<(), Throwable> {
        let Value::String(checksum) = checksum else {
            return Err(throwable(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::validateExtraOptionsChecksum(): Argument #1 ($checksum) must be of type string, {} given",
                    checksum.debug_type()
                ),
                0,
            )));
        };
        let mut without_checksum = PhpArray::new();
        for (key, value) in extra_options.iter() {
            if *key != Key::from(CHECKSUM_KEY) {
                without_checksum.insert(key.clone(), value.clone());
            }
        }

        if self
            .checksum_calculator
            .calculate_for_array(&without_checksum)
            .as_bytes()
            != checksum.as_bytes()
        {
            return Err(bad_request(
                "The extra options have been tampered with.",
                None,
            ));
        }
        Ok(())
    }
}
