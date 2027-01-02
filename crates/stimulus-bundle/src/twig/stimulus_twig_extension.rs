//! Port of `Symfony\UX\StimulusBundle\Twig\StimulusTwigExtension`: the
//! `stimulus_controller`, `stimulus_action` and `stimulus_target` Twig
//! functions and filters.
//!
//! The callables are in `callables.rs`. The `*_function` and `*_filter`
//! functions here are what compiled templates call: they check the
//! arguments as PHP's coercive typing mode does.
//!
//! Upstream: symfony/stimulus-bundle src/Twig/StimulusTwigExtension.php

use std::any::Any;

use php_value::{PhpArray, Value};
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{Error, TwigCallable, named_functions};

use crate::dto::stimulus_attributes::{
    self, StimulusAttributes, array_argument, nullable_string_argument, string_argument, type_error,
};
use crate::helper::stimulus_helper::StimulusHelper;
use crate::twig::callables;

/// The extension's class.
pub const EXTENSION: &str = "Symfony\\UX\\StimulusBundle\\Twig\\StimulusTwigExtension";

/// `StimulusTwigExtension`.
///
/// In the bundle, the helper's Twig environment is the environment that
/// renders the templates. [`StimulusTwigExtension::default`] gives that
/// without a helper: a template's call uses a helper of the environment
/// that renders it.
#[derive(Debug, Clone, Default)]
pub struct StimulusTwigExtension {
    stimulus_helper: Option<StimulusHelper>,
}

impl StimulusTwigExtension {
    /// `new StimulusTwigExtension($stimulusHelper)`.
    #[must_use]
    pub const fn new(stimulus_helper: StimulusHelper) -> Self {
        Self {
            stimulus_helper: Some(stimulus_helper),
        }
    }

    /// The helper; without one, a helper of `env`.
    fn helper(&self, env: &twig::Environment) -> StimulusHelper {
        self.stimulus_helper
            .clone()
            .unwrap_or_else(|| StimulusHelper::new(Some(env)))
    }

    fn create_stimulus_attributes(&self) -> StimulusAttributes {
        self.stimulus_helper.as_ref().map_or_else(
            || StimulusHelper::new(None).create_stimulus_attributes(),
            StimulusHelper::create_stimulus_attributes,
        )
    }

    /// `renderStimulusController($controllerName, $controllerValues,
    /// $controllerClasses, $controllerOutlets)`.
    ///
    /// # Errors
    ///
    /// See [`StimulusAttributes::add_controller`].
    pub fn render_stimulus_controller(
        &self,
        controller_name: &[u8],
        controller_values: &PhpArray,
        controller_classes: &PhpArray,
        controller_outlets: &PhpArray,
    ) -> Result<StimulusAttributes, Error> {
        let stimulus_attributes = self.create_stimulus_attributes();
        stimulus_attributes.add_controller(
            controller_name,
            controller_values,
            controller_classes,
            controller_outlets,
        )?;

        Ok(stimulus_attributes)
    }

    /// `appendStimulusController($stimulusAttributes, ...)`: adds to the
    /// same object.
    ///
    /// # Errors
    ///
    /// See [`StimulusAttributes::add_controller`].
    #[expect(
        clippy::unused_self,
        reason = "upstream's method is an instance method of the extension"
    )]
    pub fn append_stimulus_controller<'a>(
        &self,
        stimulus_attributes: &'a StimulusAttributes,
        controller_name: &[u8],
        controller_values: &PhpArray,
        controller_classes: &PhpArray,
        controller_outlets: &PhpArray,
    ) -> Result<&'a StimulusAttributes, Error> {
        stimulus_attributes.add_controller(
            controller_name,
            controller_values,
            controller_classes,
            controller_outlets,
        )?;

        Ok(stimulus_attributes)
    }

    /// `renderStimulusAction($controllerName, $actionName, $eventName,
    /// $parameters)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` of `addAction()` for a `null` action name, and
    /// see [`StimulusAttributes::add_action`].
    pub fn render_stimulus_action(
        &self,
        controller_name: &[u8],
        action_name: Option<&[u8]>,
        event_name: Option<&[u8]>,
        parameters: &PhpArray,
    ) -> Result<StimulusAttributes, Error> {
        let stimulus_attributes = self.create_stimulus_attributes();
        let Some(action_name) = action_name else {
            return Err(type_error(
                &format!("{}::addAction", stimulus_attributes::CLASS),
                2,
                "actionName",
                "string",
                &Value::Null,
            ));
        };
        stimulus_attributes.add_action(controller_name, action_name, event_name, parameters)?;

        Ok(stimulus_attributes)
    }

    /// `appendStimulusAction($stimulusAttributes, ...)`: adds to the same
    /// object.
    ///
    /// # Errors
    ///
    /// See [`StimulusAttributes::add_action`].
    #[expect(
        clippy::unused_self,
        reason = "upstream's method is an instance method of the extension"
    )]
    pub fn append_stimulus_action<'a>(
        &self,
        stimulus_attributes: &'a StimulusAttributes,
        controller_name: &[u8],
        action_name: &[u8],
        event_name: Option<&[u8]>,
        parameters: &PhpArray,
    ) -> Result<&'a StimulusAttributes, Error> {
        stimulus_attributes.add_action(controller_name, action_name, event_name, parameters)?;

        Ok(stimulus_attributes)
    }

    /// `renderStimulusTarget($controllerName, $targetNames)`.
    ///
    /// # Errors
    ///
    /// See [`StimulusAttributes::add_target`].
    pub fn render_stimulus_target(
        &self,
        controller_name: &[u8],
        target_names: Option<&[u8]>,
    ) -> Result<StimulusAttributes, Error> {
        let stimulus_attributes = self.create_stimulus_attributes();
        stimulus_attributes.add_target(controller_name, target_names)?;

        Ok(stimulus_attributes)
    }

    /// `appendStimulusTarget($stimulusAttributes, ...)`: adds to the same
    /// object.
    ///
    /// # Errors
    ///
    /// See [`StimulusAttributes::add_target`].
    #[expect(
        clippy::unused_self,
        reason = "upstream's method is an instance method of the extension"
    )]
    pub fn append_stimulus_target<'a>(
        &self,
        stimulus_attributes: &'a StimulusAttributes,
        controller_name: &[u8],
        target_names: Option<&[u8]>,
    ) -> Result<&'a StimulusAttributes, Error> {
        stimulus_attributes.add_target(controller_name, target_names)?;

        Ok(stimulus_attributes)
    }
}

impl Extension for StimulusTwigExtension {
    fn name(&self) -> &'static str {
        EXTENSION
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_stimulus_bundle::twig::stimulus_twig_extension",
            crate::twig::stimulus_twig_extension,
            [
                render_stimulus_controller_function,
                render_stimulus_action_function,
                render_stimulus_target_function,
                append_stimulus_controller_filter,
                append_stimulus_action_filter,
                append_stimulus_target_filter
            ]
        )
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The extension of the calling environment, with a helper of that
/// environment when it has none.
fn extension(call: &Call<'_>) -> Result<StimulusTwigExtension, Error> {
    let extension = call.env.extension(EXTENSION)?;
    let helper = extension
        .as_any()
        .and_then(|any| any.downcast_ref::<StimulusTwigExtension>())
        .map_or_else(
            || StimulusHelper::new(Some(call.env)),
            |extension| extension.helper(call.env),
        );
    Ok(StimulusTwigExtension::new(helper))
}

/// The PHP name of a method of the extension.
fn method(name: &str) -> String {
    format!("{EXTENSION}::{name}")
}

/// The `StimulusAttributes $stimulusAttributes` argument of a filter.
fn attributes_argument(method: &str, value: &Value) -> Result<(), Error> {
    match value {
        Value::Object(o) if o.downcast_ref::<StimulusAttributes>().is_some() => Ok(()),
        other => Err(type_error(
            method,
            1,
            "stimulusAttributes",
            stimulus_attributes::CLASS,
            other,
        )),
    }
}

/// A filter's input as the `StimulusAttributes` it holds.
fn attributes(value: &Value) -> Option<&StimulusAttributes> {
    match value {
        Value::Object(o) => o.downcast_ref::<StimulusAttributes>(),
        _ => None,
    }
}

/// The `stimulus_controller` function.
pub fn render_stimulus_controller_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method("renderStimulusController");
    let mut arguments = arguments.into_iter();
    let name = string_argument(
        &m,
        1,
        "controllerName",
        &arguments.next().unwrap_or_default(),
    )?;
    let values = array_argument(&m, 2, "controllerValues", arguments.next().as_ref())?;
    let classes = array_argument(&m, 3, "controllerClasses", arguments.next().as_ref())?;
    let outlets = array_argument(&m, 4, "controllerOutlets", arguments.next().as_ref())?;
    let dto = extension(call)?.render_stimulus_controller(&name, &values, &classes, &outlets)?;
    Ok(Value::new_object(dto))
}

/// The `stimulus_action` function.
pub fn render_stimulus_action_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method("renderStimulusAction");
    let mut arguments = arguments.into_iter();
    let name = string_argument(
        &m,
        1,
        "controllerName",
        &arguments.next().unwrap_or_default(),
    )?;
    let action =
        nullable_string_argument(&m, 2, "actionName", &arguments.next().unwrap_or_default())?;
    let event =
        nullable_string_argument(&m, 3, "eventName", &arguments.next().unwrap_or_default())?;
    let parameters = array_argument(&m, 4, "parameters", arguments.next().as_ref())?;
    let dto = extension(call)?.render_stimulus_action(
        &name,
        action.as_deref(),
        event.as_deref(),
        &parameters,
    )?;
    Ok(Value::new_object(dto))
}

/// The `stimulus_target` function.
pub fn render_stimulus_target_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method("renderStimulusTarget");
    let mut arguments = arguments.into_iter();
    let name = string_argument(
        &m,
        1,
        "controllerName",
        &arguments.next().unwrap_or_default(),
    )?;
    let targets =
        nullable_string_argument(&m, 2, "targetNames", &arguments.next().unwrap_or_default())?;
    let dto = extension(call)?.render_stimulus_target(&name, targets.as_deref())?;
    Ok(Value::new_object(dto))
}

/// The `stimulus_controller` filter.
pub fn append_stimulus_controller_filter(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method("appendStimulusController");
    let mut arguments = arguments.into_iter();
    let input = arguments.next().unwrap_or_default();
    attributes_argument(&m, &input)?;
    let name = string_argument(
        &m,
        2,
        "controllerName",
        &arguments.next().unwrap_or_default(),
    )?;
    let values = array_argument(&m, 3, "controllerValues", arguments.next().as_ref())?;
    let classes = array_argument(&m, 4, "controllerClasses", arguments.next().as_ref())?;
    let outlets = array_argument(&m, 5, "controllerOutlets", arguments.next().as_ref())?;
    if let Some(dto) = attributes(&input) {
        extension(call)?.append_stimulus_controller(dto, &name, &values, &classes, &outlets)?;
    }
    Ok(input)
}

/// The `stimulus_action` filter.
pub fn append_stimulus_action_filter(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method("appendStimulusAction");
    let mut arguments = arguments.into_iter();
    let input = arguments.next().unwrap_or_default();
    attributes_argument(&m, &input)?;
    let name = string_argument(
        &m,
        2,
        "controllerName",
        &arguments.next().unwrap_or_default(),
    )?;
    let action = string_argument(&m, 3, "actionName", &arguments.next().unwrap_or_default())?;
    let event =
        nullable_string_argument(&m, 4, "eventName", &arguments.next().unwrap_or_default())?;
    let parameters = array_argument(&m, 5, "parameters", arguments.next().as_ref())?;
    if let Some(dto) = attributes(&input) {
        extension(call)?.append_stimulus_action(
            dto,
            &name,
            &action,
            event.as_deref(),
            &parameters,
        )?;
    }
    Ok(input)
}

/// The `stimulus_target` filter.
pub fn append_stimulus_target_filter(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let m = method("appendStimulusTarget");
    let mut arguments = arguments.into_iter();
    let input = arguments.next().unwrap_or_default();
    attributes_argument(&m, &input)?;
    let name = string_argument(
        &m,
        2,
        "controllerName",
        &arguments.next().unwrap_or_default(),
    )?;
    let targets =
        nullable_string_argument(&m, 3, "targetNames", &arguments.next().unwrap_or_default())?;
    if let Some(dto) = attributes(&input) {
        extension(call)?.append_stimulus_target(dto, &name, targets.as_deref())?;
    }
    Ok(input)
}
