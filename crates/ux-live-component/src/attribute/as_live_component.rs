//! Port of `Symfony\UX\LiveComponent\Attribute\AsLiveComponent`: an
//! `AsTwigComponent` for a live component, with the route, method and
//! hooks that the live machinery reads.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Attribute/AsLiveComponent.php

use php_value::reflection::MethodInfo;
use php_value::{PhpArray, Thrown, Value};
use symfony_ux_twig_component::attribute::as_twig_component::{AsTwigComponent, Template};

use crate::attribute::{LiveComponentClass, MethodAttribute};

/// `UrlGeneratorInterface::ABSOLUTE_PATH` (symfony/routing).
pub const ABSOLUTE_PATH: i64 = 1;

/// The arguments of `new AsLiveComponent(...)`, with upstream's defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsLiveComponentArgs {
    /// `$name`.
    pub name: Option<String>,
    /// `$template`.
    pub template: Template,
    /// `$defaultAction`.
    pub default_action: Option<String>,
    /// `$exposePublicProps`.
    pub expose_public_props: bool,
    /// `$attributesVar`.
    pub attributes_var: String,
    /// `$route`.
    pub route: String,
    /// `$method`.
    pub method: String,
    /// `$urlReferenceType`.
    pub url_reference_type: i64,
    /// `$fetchCredentials`.
    pub fetch_credentials: Option<String>,
}

impl Default for AsLiveComponentArgs {
    fn default() -> Self {
        Self {
            name: None,
            template: Template::Default,
            default_action: None,
            expose_public_props: true,
            attributes_var: "attributes".to_owned(),
            route: "ux_live_component".to_owned(),
            method: "post".to_owned(),
            url_reference_type: ABSOLUTE_PATH,
            fetch_credentials: None,
        }
    }
}

/// `#[AsLiveComponent(...)]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsLiveComponent {
    /// The `AsTwigComponent` part.
    pub base: AsTwigComponent,
    /// `$route`.
    pub route: String,
    /// `$method`, in lowercase.
    pub method: String,
    /// `$urlReferenceType`.
    pub url_reference_type: i64,
    /// `$fetchCredentials`.
    pub fetch_credentials: Option<String>,
    default_action: Option<String>,
}

impl AsLiveComponent {
    /// `new AsLiveComponent(...)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedValueException` when the method is not `get` or `post`,
    /// or the fetch credentials are not `same-origin`, `include` or
    /// `omit`.
    pub fn new(args: AsLiveComponentArgs) -> Result<Self, Thrown> {
        let attribute = Self {
            base: AsTwigComponent {
                name: args.name,
                template: args.template,
                expose_public_props: args.expose_public_props,
                attributes_var: args.attributes_var,
            },
            route: args.route,
            method: args.method.to_ascii_lowercase(),
            url_reference_type: args.url_reference_type,
            fetch_credentials: args.fetch_credentials,
            default_action: args.default_action,
        };

        if !["get", "post"].contains(&attribute.method.as_str()) {
            return Err(Thrown::new(
                "UnexpectedValueException",
                "$method must be either 'get' or 'post'.",
                0,
            ));
        }

        if let Some(credentials) = &attribute.fetch_credentials
            && !["same-origin", "include", "omit"].contains(&credentials.as_str())
        {
            return Err(Thrown::new(
                "UnexpectedValueException",
                "$fetchCredentials must be either 'same-origin', 'include' or 'omit'.",
                0,
            ));
        }

        Ok(attribute)
    }

    /// `liveActions($component)`: the names of the methods with
    /// `#[LiveAction]` (a `#[LiveListener]` is one).
    #[must_use]
    pub fn live_actions(component: &LiveComponentClass) -> Vec<String> {
        component
            .attribute_methods_for(is_live_action)
            .into_iter()
            .map(|method| method.name.clone())
            .collect()
    }

    /// `serviceConfig()`.
    #[must_use]
    pub fn service_config(&self) -> PhpArray {
        let optional =
            |value: Option<&String>| value.map_or(Value::Null, |v| Value::from(v.as_str()));
        let mut config = self.base.service_config();
        config.insert("default_action", optional(self.default_action.as_ref()));
        config.insert("live", Value::Bool(true));
        config.insert("route", Value::from(self.route.as_str()));
        config.insert("method", Value::from(self.method.as_str()));
        config.insert("url_reference_type", Value::Int(self.url_reference_type));
        config.insert(
            "fetch_credentials",
            optional(self.fetch_credentials.as_ref()),
        );
        config
    }

    /// `isActionAllowed($component, $action)`: whether `action` is a
    /// public method with `#[LiveAction]` (or `#[LiveListener]`).
    #[must_use]
    pub fn is_action_allowed(component: &LiveComponentClass, action: &str) -> bool {
        component
            .attribute_methods_for(is_live_action)
            .iter()
            .any(|method| method.name == action)
    }

    /// `preReRenderMethods($component)`, by priority.
    #[must_use]
    pub fn pre_re_render_methods(component: &LiveComponentClass) -> Vec<&MethodInfo> {
        component.attribute_methods_by_priority_for(|attribute| match attribute {
            MethodAttribute::PreReRender(hook) => Some(hook.priority),
            _ => None,
        })
    }

    /// `postHydrateMethods($component)`, by priority.
    #[must_use]
    pub fn post_hydrate_methods(component: &LiveComponentClass) -> Vec<&MethodInfo> {
        component.attribute_methods_by_priority_for(|attribute| match attribute {
            MethodAttribute::PostHydrate(hook) => Some(hook.priority),
            _ => None,
        })
    }

    /// `preDehydrateMethods($component)`, by priority.
    #[must_use]
    pub fn pre_dehydrate_methods(component: &LiveComponentClass) -> Vec<&MethodInfo> {
        component.attribute_methods_by_priority_for(|attribute| match attribute {
            MethodAttribute::PreDehydrate(hook) => Some(hook.priority),
            _ => None,
        })
    }

    /// `liveListeners($component)`: a `['action' => ..., 'event' => ...]`
    /// array for each `#[LiveListener]`.
    #[must_use]
    pub fn live_listeners(component: &LiveComponentClass) -> Vec<PhpArray> {
        let mut listeners = Vec::new();
        for method in component.attribute_methods_for(is_live_listener) {
            for attribute in component.attributes_of(&method.name) {
                if let MethodAttribute::LiveListener(listener) = attribute {
                    let mut entry = PhpArray::new();
                    entry.insert("action", Value::from(method.name.as_str()));
                    entry.insert("event", Value::from(listener.get_event_name()));
                    listeners.push(entry);
                }
            }
        }
        listeners
    }
}

/// `LiveAction` with `\ReflectionAttribute::IS_INSTANCEOF`:
/// `LiveListener` extends `LiveAction`.
pub const fn is_live_action(attribute: &MethodAttribute) -> bool {
    matches!(
        attribute,
        MethodAttribute::LiveAction | MethodAttribute::LiveListener(_)
    )
}

const fn is_live_listener(attribute: &MethodAttribute) -> bool {
    matches!(attribute, MethodAttribute::LiveListener(_))
}
