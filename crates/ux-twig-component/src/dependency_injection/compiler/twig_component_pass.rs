//! Port of `Symfony\UX\TwigComponent\DependencyInjection\Compiler\TwigComponentPass`:
//! the component registry it builds.
//!
//! The name, template and mount hooks of each `twig.component` service,
//! as the arguments of `ComponentFactory` (`$config`, `$classMap`) and of
//! the component locator.
//!
//! symfony/dependency-injection's `ContainerBuilder` is not used here: the
//! tagged services come as [`TaggedComponent`]s, the
//! `ux.twig_component.component_defaults` parameter as an array. The
//! `setLexer()` call on `twig` and the debug command argument are left to
//! the caller.
//!
//! Upstream: symfony/ux-twig-component src/DependencyInjection/Compiler/TwigComponentPass.php

use std::cmp::Reverse;

use php_value::{Key, PhpArray, PhpString, Thrown, Value};

use crate::attribute::ComponentClass;
use crate::attribute::as_twig_component::AsTwigComponent;

/// A service tagged `twig.component`: its id, class and tags.
#[derive(Debug, Clone)]
pub struct TaggedComponent {
    /// The service id.
    pub id: String,
    /// The service's class, with its attributes.
    pub class: ComponentClass,
    /// The attributes of each `twig.component` tag.
    pub tags: Vec<PhpArray>,
}

impl TaggedComponent {
    /// A service autoconfigured from its `#[AsTwigComponent]`: one tag,
    /// `array_filter($attribute->serviceConfig())`; the class name is the
    /// id.
    #[must_use]
    pub fn autoconfigured(class: ComponentClass) -> Self {
        let tags = class
            .as_twig_component
            .iter()
            .map(AsTwigComponent::tag)
            .collect();
        Self {
            id: class.info.name.clone(),
            class,
            tags,
        }
    }
}

/// What the pass gives the factory and the locator.
#[derive(Debug, Clone, Default)]
pub struct ComponentRegistry {
    /// `$componentConfig` (`ComponentFactory`'s `$config`).
    pub config: PhpArray,
    /// `$componentClassMap` (`ComponentFactory`'s `$classMap`).
    pub class_map: PhpArray,
    /// `$componentReferences`: the service id of each component name.
    pub references: Vec<(Vec<u8>, String)>,
}

fn logic_exception(message: String) -> Thrown {
    Thrown::new(
        "Symfony\\UX\\TwigComponent\\Exception\\LogicException",
        message,
        0,
    )
}

/// `process($container)`'s registry.
///
/// # Errors
///
/// The `LogicException`s for a class outside of the default namespaces
/// and for a duplicate automatic name.
pub fn process(
    services: &[TaggedComponent],
    component_defaults: &PhpArray,
) -> Result<ComponentRegistry, Thrown> {
    let mut registry = ComponentRegistry::default();
    let mut component_names: Vec<Vec<u8>> = Vec::new();

    for service in services {
        // component services must not be shared
        let fqcn = service.class.info.name.as_str();
        let defaults = find_matching_defaults(fqcn, component_defaults);

        for tag in &service.tags {
            let mut tag = tag.clone();
            let key = Key::from("key");
            if !tag.contains_key(&key) {
                let Some(defaults) = &defaults else {
                    return Err(logic_exception(format!(
                        "Could not generate a component name for class \"{fqcn}\": no matching namespace found under the \"twig_component.defaults\" to use as a root. Check the config or give your component an explicit name."
                    )));
                };

                let namespace = string(defaults.get(&Key::from("namespace")));
                let mut name = fqcn
                    .as_bytes()
                    .get(namespace.len()..)
                    .unwrap_or_default()
                    .iter()
                    .map(|&b| if b == b'\\' { b':' } else { b })
                    .collect::<Vec<u8>>();
                let prefix = defaults.get(&Key::from("name_prefix"));
                if prefix.is_some_and(Value::is_truthy) {
                    let mut prefixed = string(prefix);
                    prefixed.push(b':');
                    prefixed.extend_from_slice(&name);
                    name = prefixed;
                }
                if component_names.contains(&name) {
                    let name = String::from_utf8_lossy(&name);
                    return Err(logic_exception(format!(
                        "Failed creating the \"{fqcn}\" component with the automatic name \"{name}\": another component already has this name. To fix this, give the component an explicit name (hint: using \"{name}\" will override the existing component)."
                    )));
                }

                tag.insert("key", Value::String(PhpString::from(name)));
            }

            tag.insert("service_id", Value::from(service.id.as_str()));
            tag.insert("class", Value::from(fqcn));
            let key_name = string(tag.get(&key));
            if tag.get(&Key::from("template")).is_none_or(Value::is_null) {
                let template = calculate_template(&key_name, defaults.as_ref());
                tag.insert("template", Value::String(PhpString::from(template)));
            }
            for (name, methods) in mount_methods(&service.class) {
                tag.insert(
                    name,
                    Value::Array(PhpArray::list(methods.into_iter().map(Value::from))),
                );
            }
            registry
                .config
                .insert(Key::from_bytes(&key_name), Value::Array(tag));
            registry.references.retain(|(name, _)| *name != key_name);
            registry
                .references
                .push((key_name.clone(), service.id.clone()));
            component_names.push(key_name.clone());
            registry
                .class_map
                .insert(fqcn, Value::String(PhpString::from(key_name)));
        }
    }

    Ok(registry)
}

/// The bytes of a string value (`null`: empty).
fn string(value: Option<&Value>) -> Vec<u8> {
    value
        .and_then(Value::to_php_string)
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// `findMatchingDefaults($className, $componentDefaults)`.
fn find_matching_defaults(class_name: &str, component_defaults: &PhpArray) -> Option<PhpArray> {
    for (namespace, defaults) in component_defaults.iter() {
        let namespace = namespace.bytes();
        if class_name.as_bytes().starts_with(&namespace) {
            let mut merged = PhpArray::new();
            merged.insert(
                "namespace",
                Value::String(PhpString::from(namespace.to_vec())),
            );
            if let Value::Array(defaults) = defaults {
                for (key, value) in defaults.iter() {
                    merged.insert(key.clone(), value.clone());
                }
            }
            return Some(merged);
        }
    }

    None
}

/// `calculateTemplate($componentName, $defaults)`.
fn calculate_template(component_name: &[u8], defaults: Option<&PhpArray>) -> Vec<u8> {
    let directory = defaults
        .and_then(|d| d.get(&Key::from("template_directory")))
        .filter(|v| !v.is_null())
        .map_or_else(|| b"components".to_vec(), |v| string(Some(v)));

    // if a name_prefix was added to the name, don't include it in the template path
    let mut name = component_name;
    if let Some(prefix) = defaults
        .and_then(|d| d.get(&Key::from("name_prefix")))
        .filter(|p| p.is_truthy())
    {
        let skip = string(Some(prefix)).len() + 1;
        name = name.get(skip..).unwrap_or_default();
    }

    let mut directory = directory;
    while directory.last() == Some(&b'/') {
        directory.pop();
    }
    let mut template = directory;
    template.push(b'/');
    template.extend(name.iter().map(|&b| if b == b':' { b'/' } else { b }));
    template.extend_from_slice(b".html.twig");
    template
}

/// `getMountMethods($component)`: the hooks of each kind, higher priority
/// first (`arsort()`, which keeps the order of equal priorities).
fn mount_methods(class: &ComponentClass) -> [(&'static str, Vec<String>); 3] {
    let sorted = |mut methods: Vec<(String, i64)>| {
        methods.sort_by_key(|m| Reverse(m.1));
        methods
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    };

    let is_public = |name: &str| {
        class
            .info
            .methods
            .iter()
            .any(|m| m.name.eq_ignore_ascii_case(name) && m.is_public())
    };

    let pre_mount = class
        .pre_mounts
        .iter()
        .filter(|(name, _)| is_public(name))
        .map(|(name, attribute)| (name.clone(), attribute.priority))
        .collect();
    let post_mount = class
        .post_mounts
        .iter()
        .filter(|(name, _)| is_public(name))
        .map(|(name, attribute)| (name.clone(), attribute.priority))
        .collect();
    let mount = class
        .info
        .methods
        .iter()
        .filter(|m| m.is_public() && m.name == "mount")
        .map(|m| (m.name.clone(), 0))
        .collect();

    [
        ("pre_mount", sorted(pre_mount)),
        ("mount", sorted(mount)),
        ("post_mount", sorted(post_mount)),
    ]
}
