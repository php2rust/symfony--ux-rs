//! Port of `Symfony\UX\Autocomplete\DependencyInjection\AutocompleteFormTypePass`:
//! one wrapped autocompleter service per autocomplete form type, and the
//! service locator of the autocompleters by alias.
//!
//! The `#[AsAutocompleteField]` attributes that PHP reads by reflection
//! are the ones declared with
//! [`crate::form::as_autocomplete_field::declare_class_attribute`], else
//! those of the class in the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-autocomplete src/DependencyInjection/AutocompleteFormTypePass.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::bundle_support::attribute_argument;
use symfony_dependency_injection::compiler::{CompilerPassInterface, ServiceLocatorTagPass};
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::exception::Error;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use crate::form::as_autocomplete_field::{AsAutocompleteField, Kind};

/// `AutocompleteFormTypePass::class`.
pub const CLASS: &str = "Symfony\\UX\\Autocomplete\\DependencyInjection\\AutocompleteFormTypePass";

/// `ENTITY_AUTOCOMPLETE_FIELD_TAG`: the tag of the entity form types used
/// for autocompletion.
pub const ENTITY_AUTOCOMPLETE_FIELD_TAG: &str = "ux.entity_autocomplete_field";
/// `AUTOCOMPLETE_FIELD_TAG`: the tag of the choice-based form types used
/// for autocompletion.
pub const AUTOCOMPLETE_FIELD_TAG: &str = "ux.autocomplete_field";
/// `ENTITY_AUTOCOMPLETER_TAG`: the tag of `EntityAutocompleterInterface`
/// classes.
pub const ENTITY_AUTOCOMPLETER_TAG: &str = "ux.entity_autocompleter";
/// `AUTOCOMPLETER_TAG`: the tag of `AutocompleterInterface` classes.
pub const AUTOCOMPLETER_TAG: &str = "ux.autocompleter";

/// `class AutocompleteFormTypePass implements CompilerPassInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct AutocompleteFormTypePass;

/// `$tags[0][$key]`.
fn first_tag_attribute(tags: &PhpArray, key: &str) -> Option<Value> {
    tags.values()
        .next()
        .and_then(Value::as_array)
        .and_then(|tag| tag.get(&Key::from(key)))
        .cloned()
}

/// `$attributeClass::getInstance($class)`.
fn field_attribute(
    container: &ContainerBuilder,
    kind: Kind,
    class: &str,
) -> Option<AsAutocompleteField> {
    AsAutocompleteField::get_instance(kind, class).or_else(|| {
        let class = container.class_registry().class(class)?;
        let attribute = class
            .attributes
            .iter()
            .find(|attribute| attribute.class == kind.class())?;
        let argument = |position, name| {
            attribute_argument(&attribute.arguments, position, name)
                .and_then(Value::to_php_string)
                .map(|value| value.to_string_lossy().into_owned())
        };
        Some(AsAutocompleteField::new(
            argument(0, "alias").as_deref(),
            argument(1, "route").as_deref(),
        ))
    })
}

impl AutocompleteFormTypePass {
    /// `processFieldTag($container, $tag, $abstractServiceId,
    /// $autocompleterTag, $attributeClass)`.
    fn process_field_tag(
        container: &mut ContainerBuilder,
        tag: &str,
        abstract_service_id: &str,
        autocompleter_tag: &str,
        kind: Kind,
    ) -> Result<()> {
        let tagged: Vec<(String, PhpArray)> = container
            .find_tagged_service_ids(tag, true)?
            .iter()
            .map(|(id, tags)| (id.to_owned(), tags.clone()))
            .collect();
        for (service_id, tags) in tagged {
            let service_definition = container.get_definition(&service_id)?;
            if !service_definition.has_tag("form.type") {
                return Err(Error::logic(format!(
                    "Service \"{service_id}\" has the \"{tag}\" tag, but is not tagged with \"form.type\". Did you add the \"{}\" attribute to a class that is not a form type?",
                    kind.class()
                )));
            }
            let alias = Self::resolve_alias(
                container,
                &service_id,
                &service_definition,
                &tags,
                tag,
                kind,
            )?;

            let mut autocompleter_tag_attributes = php_array!["alias" => alias.as_str()];
            if let Some(attribute) = service_definition
                .class()
                .and_then(|class| field_attribute(container, kind, &class))
            {
                autocompleter_tag_attributes.insert("route", Value::from(attribute.get_route()));
            }

            let wrapped_definition = Definition::child(abstract_service_id);
            // the "formType" string
            wrapped_definition.replace_argument(
                0,
                service_definition
                    .class()
                    .map_or(Value::Null, |class| Value::from(class.as_str())),
            )?;
            wrapped_definition
                .add_tag(autocompleter_tag, autocompleter_tag_attributes)
                .add_tag("kernel.reset", php_array!["method" => "reset"]);
            container.set_definition(
                &format!("{abstract_service_id}.{alias}"),
                wrapped_definition,
            )?;
        }
        Ok(())
    }

    /// `resolveAlias($serviceId, $serviceDefinition, $tag, $tagName,
    /// $attributeClass)`.
    fn resolve_alias(
        container: &ContainerBuilder,
        service_id: &str,
        service_definition: &Definition,
        tags: &PhpArray,
        tag_name: &str,
        kind: Kind,
    ) -> Result<String> {
        if let Some(alias) = first_tag_attribute(tags, "alias").filter(Value::is_truthy) {
            return Ok(alias
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned());
        }

        let class = service_definition.class().unwrap_or_default();
        let Some(attribute) = field_attribute(container, kind, &class) else {
            // upstream's message names the tag and the class the other way
            return Err(Error::logic(format!(
                "The service \"{service_id}\" either needs to have the #[{tag_name}] attribute above its class or its \"{}\" tag needs an \"alias\" key.",
                kind.class()
            )));
        };

        Ok(match attribute.get_alias() {
            Some(alias) if !alias.is_empty() && alias != "0" => alias.to_owned(),
            _ => AsAutocompleteField::short_name(&class),
        })
    }

    /// `processAutocompleterTags($container)`.
    fn process_autocompleter_tags(container: &mut ContainerBuilder) -> Result<()> {
        let mut services_map = PhpArray::new();
        let mut routes = PhpArray::new();
        for tag_name in [ENTITY_AUTOCOMPLETER_TAG, AUTOCOMPLETER_TAG] {
            let tagged: Vec<(String, PhpArray)> = container
                .find_tagged_service_ids(tag_name, true)?
                .iter()
                .map(|(id, tags)| (id.to_owned(), tags.clone()))
                .collect();
            for (service_id, tags) in tagged {
                let Some(alias) = first_tag_attribute(&tags, "alias").filter(|a| !a.is_null())
                else {
                    return Err(Error::logic(format!(
                        "The \"{tag_name}\" tag of the \"{service_id}\" service needs \"alias\" key."
                    )));
                };
                let key = Key::from_bytes(alias.to_php_string().unwrap_or_default().as_bytes());
                services_map.insert(key.clone(), Value::from(Reference::new(service_id)));

                if let Some(route) = first_tag_attribute(&tags, "route").filter(|r| !r.is_null()) {
                    // requests are matched with the name of the route, not
                    // with the name of its deprecated alias
                    let route = match &route {
                        Value::String(name) if name.as_bytes() == b"ux_entity_autocomplete" => {
                            Value::from("ux_autocomplete")
                        }
                        _ => route,
                    };
                    routes.insert(key, route);
                }
            }
        }

        let definition = container.find_definition("ux.autocomplete.autocompleter_registry")?;
        let locator = ServiceLocatorTagPass::register(container, &services_map, None)?;
        definition.set_argument(0, locator);
        definition.set_argument(1, Value::Array(routes));
        Ok(())
    }
}

impl CompilerPassInterface for AutocompleteFormTypePass {
    fn class(&self) -> &str {
        CLASS
    }

    /// `process($container)`.
    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        Self::process_field_tag(
            container,
            ENTITY_AUTOCOMPLETE_FIELD_TAG,
            "ux.autocomplete.wrapped_entity_type_autocompleter",
            ENTITY_AUTOCOMPLETER_TAG,
            Kind::Entity,
        )?;
        Self::process_field_tag(
            container,
            AUTOCOMPLETE_FIELD_TAG,
            "ux.autocomplete.wrapped_choice_type_autocompleter",
            AUTOCOMPLETER_TAG,
            Kind::Choice,
        )?;
        Self::process_autocompleter_tags(container)
    }
}
