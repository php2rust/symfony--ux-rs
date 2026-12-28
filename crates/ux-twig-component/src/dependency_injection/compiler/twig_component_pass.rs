//! Port of `Symfony\UX\TwigComponent\DependencyInjection\Compiler\TwigComponentPass`:
//! the component registry it builds.
//!
//! The name, template and mount hooks of each `twig.component` service,
//! as the arguments of `ComponentFactory` (`$config`, `$classMap`) and of
//! the component locator.
//!
//! [`process`] builds the registry from [`TaggedComponent`]s and the
//! `ux.twig_component.component_defaults` array; [`TwigComponentPass`] is
//! the compiler pass, which reads them from a `ContainerBuilder` (each
//! class's methods and their `#[PreMount]` and `#[PostMount]` from the
//! container's class registry, as `new \ReflectionClass()` sees them) and
//! gives the registry to the factory, the component properties and the
//! debug command.
//!
//! Upstream: symfony/ux-twig-component src/DependencyInjection/Compiler/TwigComponentPass.php

use std::cmp::Reverse;

use php_value::ops::to_int;
use php_value::reflection::{ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility};
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_dependency_injection::class_metadata::{
    ClassRegistry, MethodMetadata, Visibility as MemberVisibility,
};
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use crate::attribute::ComponentClass;
use crate::attribute::as_twig_component::AsTwigComponent;
use crate::attribute::post_mount::PostMount;
use crate::attribute::pre_mount::PreMount;

/// A service tagged `twig.component`: its id, class and tags.
#[derive(Debug, Clone)]
pub struct TaggedComponent {
    /// The service id.
    pub id: String,
    /// The service's class, with its attributes.
    pub class: ComponentClass,
    /// The attributes of each `twig.component` tag.
    pub tags: Vec<PhpArray>,
    /// The public properties with a `#[WithAccessors]` attribute.
    pub with_accessors_properties: Vec<String>,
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
            with_accessors_properties: Vec::new(),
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

/// `final class TwigComponentPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TwigComponentPass;

impl TwigComponentPass {
    /// `TwigComponentPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\UX\\TwigComponent\\DependencyInjection\\Compiler\\TwigComponentPass";

    /// `new TwigComponentPass()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for TwigComponentPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.has_definition("twig")
            && container.has_definition("ux.twig_component.twig.lexer")
        {
            container.get_definition("twig")?.add_method_call(
                "setLexer",
                PhpArray::list([Value::from(Reference::new("ux.twig_component.twig.lexer"))]),
                false,
            )?;
        }

        let component_defaults =
            match container.get_parameter("ux.twig_component.component_defaults")? {
                Value::Array(defaults) => defaults,
                _ => PhpArray::new(),
            };
        container
            .get_parameter_bag_mut()
            .remove("ux.twig_component.component_defaults")?;

        let classes = container.class_registry();
        let mut services = Vec::new();
        for (id, tags) in container
            .find_tagged_service_ids("twig.component", false)?
            .iter()
        {
            let definition = container.find_definition(id)?;

            // component services must not be shared
            definition.set_shared(false);
            let fqcn = definition.class().unwrap_or_default();
            let (class, with_accessors_properties) = component_class(&classes, &fqcn);
            services.push(TaggedComponent {
                id: id.to_owned(),
                class,
                with_accessors_properties,
                tags: tags
                    .values()
                    .filter_map(|tag| match tag {
                        Value::Array(tag) => Some(tag.clone()),
                        _ => None,
                    })
                    .collect(),
            });
        }
        let registry = process(&services, &component_defaults).map_err(|e| {
            Error::new(
                ErrorKind::Other(e.class.clone()),
                e.message.to_string_lossy().into_owned(),
            )
        })?;

        let mut references = PhpArray::new();
        for (name, id) in &registry.references {
            references.insert(Key::from_bytes(name), Value::from(Reference::new(id)));
        }
        let locator = ServiceLocatorTagPass::register(container, &references, None)?;
        let factory_definition =
            container.find_definition("ux.twig_component.component_factory")?;
        factory_definition.set_argument(1, Value::from(locator));
        factory_definition.set_argument(4, Value::Array(registry.config.clone()));
        factory_definition.set_argument(5, Value::Array(registry.class_map.clone()));

        let component_properties_definition =
            container.find_definition("ux.twig_component.component_properties")?;
        component_properties_definition.set_argument(
            1,
            Value::Array(
                registry
                    .class_map
                    .keys()
                    .map(|class| (class.clone(), Value::Null))
                    .collect(),
            ),
        );

        let debug_command_definition =
            container.find_definition("ux.twig_component.command.debug")?;
        debug_command_definition.set_argument(3, Value::Array(registry.class_map));
        Ok(())
    }
}

/// `new \ReflectionClass($class)`, as the pass reads it: the public
/// methods (the class's own first, then its parents'), with their
/// `#[PreMount]` and `#[PostMount]`, and its properties, with the names of
/// those that have a `#[WithAccessors]`. A class the registry does not know
/// has none.
fn component_class(classes: &ClassRegistry, class: &str) -> (ComponentClass, Vec<String>) {
    let mut info = ClassInfo::new(class);
    let mut with_accessors = Vec::new();
    let mut pre_mounts = Vec::new();
    let mut post_mounts = Vec::new();
    let mut next = classes.class(class);
    while let Some(metadata) = next {
        for method in &metadata.methods {
            if info
                .methods
                .iter()
                .any(|m| m.name.eq_ignore_ascii_case(&method.name))
            {
                continue;
            }
            let mut method_info = MethodInfo::new(&method.name);
            method_info.class.clone_from(&metadata.name);
            for parameter in &method.parameters {
                let mut parameter_info = ParameterInfo::new(&parameter.name);
                if let Some(default) = &parameter.default {
                    parameter_info = parameter_info.optional(default.clone());
                }
                method_info = method_info.parameter(parameter_info);
            }
            method_info.visibility = visibility(method.visibility);
            info.methods.push(method_info);
            if let Some(priority) = hook_priority(method, PRE_MOUNT) {
                pre_mounts.push((method.name.clone(), PreMount { priority }));
            }
            if let Some(priority) = hook_priority(method, POST_MOUNT) {
                post_mounts.push((method.name.clone(), PostMount { priority }));
            }
        }
        for property in &metadata.properties {
            if info.has_property(&property.name) {
                continue;
            }
            if property
                .attributes
                .iter()
                .any(|a| a.class.eq_ignore_ascii_case(WITH_ACCESSORS))
            {
                with_accessors.push(property.name.clone());
            }
            let mut property_info = PropertyInfo::new(&property.name);
            property_info.visibility = visibility(property.visibility);
            property_info.class.clone_from(&metadata.name);
            info.properties.push(property_info);
        }
        next = metadata
            .parent
            .as_deref()
            .and_then(|parent| classes.class(parent));
    }
    let mut component = ComponentClass::new(info);
    component.pre_mounts = pre_mounts;
    component.post_mounts = post_mounts;
    (component, with_accessors)
}

/// The visibility of a member of the class registry.
const fn visibility(visibility: MemberVisibility) -> Visibility {
    match visibility {
        MemberVisibility::Public => Visibility::Public,
        MemberVisibility::Protected => Visibility::Protected,
        MemberVisibility::Private => Visibility::Private,
    }
}

const WITH_ACCESSORS: &str = "Symfony\\Component\\PropertyInfo\\Attribute\\WithAccessors";

const PRE_MOUNT: &str = "Symfony\\UX\\TwigComponent\\Attribute\\PreMount";
const POST_MOUNT: &str = "Symfony\\UX\\TwigComponent\\Attribute\\PostMount";

/// `$attribute->newInstance()->priority` of the method's `attribute`
/// (`priority` is its first parameter, 0 by default).
fn hook_priority(method: &MethodMetadata, attribute: &str) -> Option<i64> {
    let attribute = method
        .attributes
        .iter()
        .find(|a| a.class.eq_ignore_ascii_case(attribute))?;
    let priority = attribute
        .arguments
        .get(&Key::from("priority"))
        .or_else(|| attribute.arguments.get(&Key::Int(0)));
    Some(priority.map_or(0, to_int))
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
            tag.insert(
                "mount_parameters",
                Value::Array(mount_parameters(&service.class.info)),
            );
            tag.insert(
                "direct_writes",
                Value::Array(direct_writes(
                    &service.class.info,
                    &service.with_accessors_properties,
                )),
            );
            registry
                .config
                .insert(Key::from_bytes(&key_name), Value::Array(tag));
            // $componentReferences[$tag['key']] = new Reference($id): a key
            // set again keeps its place.
            match registry
                .references
                .iter_mut()
                .find(|(name, _)| *name == key_name)
            {
                Some((_, id)) => id.clone_from(&service.id),
                None => registry
                    .references
                    .push((key_name.clone(), service.id.clone())),
            }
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

/// `getMountMethods($component)`'s `mount_parameters`: the parameters of
/// the `mount()` method, true when the parameter has a default value.
fn mount_parameters(class: &ClassInfo) -> PhpArray {
    class
        .methods
        .iter()
        .find(|m| m.is_public() && m.name == "mount")
        .map_or_default(|mount| {
            mount
                .parameters
                .iter()
                .map(|p| (Key::from(p.name.as_str()), Value::Bool(p.default.is_some())))
                .collect()
        })
}

/// `getDirectWrites($component)`: the public properties whose direct
/// assignment gives the same result as the property accessor.
///
/// The accessor looks for a mutator method before falling back to the
/// property, so a class that declares one must keep going through it.
fn direct_writes(class: &ClassInfo, with_accessors_properties: &[String]) -> PhpArray {
    if class.has_method("__set") {
        return PhpArray::new();
    }

    let normalize = |name: &str| name.replace('_', "").to_ascii_lowercase();
    let methods: Vec<String> = class
        .methods
        .iter()
        .filter(|m| m.is_public())
        .map(|m| normalize(&m.name))
        .collect();
    if methods
        .iter()
        .any(|name| name.starts_with("add") || name.starts_with("remove"))
    {
        return PhpArray::new();
    }

    class
        .properties
        .iter()
        .filter(|property| {
            let name = normalize(&property.name);
            let has_mutator = methods
                .iter()
                .any(|method| *method == name || method.strip_prefix("set") == Some(&name));
            property.is_public()
                && !has_mutator
                && !property.hooks.has_get()
                && !property.hooks.has_set()
                && !with_accessors_properties.contains(&property.name)
        })
        .map(|property| (Key::from(property.name.as_str()), Value::Bool(true)))
        .collect()
}
