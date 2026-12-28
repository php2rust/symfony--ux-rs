//! Port of `Symfony\UX\TwigComponent\DependencyInjection\Compiler\ComponentListenerScopesPass`
//! (internal): finds the component events whose listeners all only care
//! about some components.
//!
//! A listener tagged `ux.twig_component.scoped_listener` declares the
//! components it acts on: with a `metadata` attribute, the components
//! whose metadata holds a truthy value under that key; with a `props`
//! attribute, the components rendered with at least one of these props.
//! When every listener of an event declares a scope, and those with a
//! `metadata` attribute all name the same key, the event is only
//! dispatched for the components in the scope of at least one of them.
//!
//! Upstream: symfony/ux-twig-component src/DependencyInjection/Compiler/ComponentListenerScopesPass.php

use std::collections::HashMap;

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use crate::event::post_mount_event::PostMountEvent;
use crate::event::post_render_event::PostRenderEvent;
use crate::event::pre_create_for_render_event::PreCreateForRenderEvent;
use crate::event::pre_mount_event::PreMountEvent;
use crate::event::pre_render_event::PreRenderEvent;

/// `SCOPED_LISTENER_TAG`.
pub const SCOPED_LISTENER_TAG: &str = "ux.twig_component.scoped_listener";

/// `EVENTS`.
const EVENTS: [&str; 5] = [
    PreCreateForRenderEvent::CLASS,
    PreMountEvent::CLASS,
    PostMountEvent::CLASS,
    PreRenderEvent::CLASS,
    PostRenderEvent::CLASS,
];

/// The components a listener acts on.
#[derive(Debug, Clone)]
struct ListenerScope {
    metadata: Option<Value>,
    props: Vec<Value>,
}

impl ListenerScope {
    /// The scope of the first tag of a listener, `None` without one.
    fn of(tag: Option<&Value>) -> Option<Self> {
        let tag = tag?.as_array()?;
        let metadata = tag
            .get(&Key::from("metadata"))
            .filter(|metadata| metadata.is_truthy())
            .cloned();
        // (array) ($tags[0]['props'] ?? [])
        let props = match tag.get(&Key::from("props")) {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(props)) => props.values().cloned().collect(),
            Some(prop) => vec![prop.clone()],
        };
        (metadata.is_some() || !props.is_empty()).then_some(Self { metadata, props })
    }
}

/// `final class ComponentListenerScopesPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ComponentListenerScopesPass;

impl ComponentListenerScopesPass {
    /// `ComponentListenerScopesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\UX\\TwigComponent\\DependencyInjection\\Compiler\\ComponentListenerScopesPass";

    /// `new ComponentListenerScopesPass()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for ComponentListenerScopesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("ux.twig_component.component_factory") {
            return Ok(());
        }

        let scopes = find_event_scopes(container)?;
        container
            .get_definition("ux.twig_component.component_factory")?
            .set_argument(7, Value::Array(scopes));
        Ok(())
    }
}

/// `findEventScopes($container)`: by event class, the metadata key, the
/// props and the number of listeners.
fn find_event_scopes(container: &mut ContainerBuilder) -> Result<PhpArray> {
    if !container.has("event_dispatcher") {
        return Ok(PhpArray::new());
    }

    let scopes: HashMap<String, Option<ListenerScope>> = container
        .find_tagged_service_ids(SCOPED_LISTENER_TAG, false)?
        .iter()
        .map(|(id, tags)| (id.to_owned(), ListenerScope::of(tags.get(&Key::Int(0)))))
        .collect();

    if scopes.is_empty() {
        return Ok(PhpArray::new());
    }

    let mut listener_scopes: Vec<(&str, Vec<Option<ListenerScope>>)> = Vec::new();
    for call in container
        .find_definition("event_dispatcher")?
        .method_calls()
        .values()
    {
        let Some(call) = call.as_array() else {
            continue;
        };
        let (Some(Value::String(method)), Some(Value::Array(arguments))) =
            (call.get(&Key::Int(0)), call.get(&Key::Int(1)))
        else {
            continue;
        };
        let Some(event_class) = EVENTS.into_iter().find(|event| {
            method.as_bytes() == b"addListener"
                && matches!(
                    arguments.get(&Key::Int(0)),
                    Some(Value::String(class)) if class.as_bytes() == event.as_bytes()
                )
        }) else {
            continue;
        };

        let scope = scope_of(arguments.get(&Key::Int(1)), &scopes);
        match listener_scopes
            .iter_mut()
            .find(|(class, _)| *class == event_class)
        {
            Some((_, event_scopes)) => event_scopes.push(scope),
            None => listener_scopes.push((event_class, vec![scope])),
        }
    }

    let mut event_scopes = PhpArray::new();
    for (event_class, event_listener_scopes) in listener_scopes {
        let listener_count = event_listener_scopes.len();
        let Some(event_listener_scopes) = event_listener_scopes
            .into_iter()
            .collect::<Option<Vec<ListenerScope>>>()
        else {
            continue;
        };

        let mut metadata_keys: Vec<&Value> = Vec::new();
        for metadata in event_listener_scopes
            .iter()
            .filter_map(|scope| scope.metadata.as_ref())
        {
            if !metadata_keys.contains(&metadata) {
                metadata_keys.push(metadata);
            }
        }
        if metadata_keys.len() > 1 {
            continue;
        }

        let props: PhpArray = event_listener_scopes
            .iter()
            .flat_map(|scope| &scope.props)
            .filter_map(Value::to_php_string)
            .map(|prop| (Key::from(prop), Value::Bool(true)))
            .collect();
        event_scopes.insert(
            event_class,
            Value::Array(PhpArray::list([
                metadata_keys
                    .first()
                    .map_or(Value::Null, |&key| key.clone()),
                Value::Array(props),
                Value::Int(i64::try_from(listener_count).unwrap_or(i64::MAX)),
            ])),
        );
    }

    Ok(event_scopes)
}

/// `scopeOf($listener, $scopes)`.
fn scope_of(
    listener: Option<&Value>,
    scopes: &HashMap<String, Option<ListenerScope>>,
) -> Option<ListenerScope> {
    let closure = ServiceClosureArgument::from_value(listener?.as_array()?.get(&Key::Int(0))?)?;
    let values = closure.values();
    let reference = Reference::from_value(values.get(&Key::Int(0))?)?;

    scopes.get(reference.id()).cloned().flatten()
}
