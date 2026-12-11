//! Port of src/Form/Type/LiveCollectionType.php: a `CollectionType`
//! whose add and delete buttons call the `addCollectionItem` and
//! `removeCollectionItem` live actions (`LiveCollectionTrait`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Form/Type/LiveCollectionType.php

use std::any::Any;

use php_value::{Key, PhpArray, Thrown, Value};
use symfony_form::exception::Error;
use symfony_form::extension::core::types::{button_type, collection_type};
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_interface::{FormRef, form_object, form_of};
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_form::form_view::FormViewRef;
use symfony_options_resolver::OptionsResolver;

/// `LiveCollectionType::class`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Form\\Type\\LiveCollectionType";

/// `LiveCollectionType`.
#[derive(Debug, Default, Clone, Copy)]
pub struct LiveCollectionType;

/// `$options[$name]`, `null` when missing.
fn option(options: &PhpArray, name: &str) -> Value {
    options
        .get(&Key::from(name))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `$options[$name]` as an array, `[]` when it is not one.
fn array_option(options: &PhpArray, name: &str) -> PhpArray {
    match option(options, name) {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

/// `(string) $options[$name]` of a class-name option.
fn type_option(options: &PhpArray, name: &str) -> String {
    option(options, name)
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `array_splice($view->vars['block_prefixes'], $offset, 0, $prefix)`.
fn splice_block_prefix(view: &FormViewRef, offset: i64, prefix: &str) {
    view.with_vars(|vars| {
        let mut prefixes: Vec<Value> = match vars.get(&Key::from("block_prefixes")) {
            Some(Value::Array(prefixes)) => prefixes.values().cloned().collect(),
            _ => Vec::new(),
        };
        let len = i64::try_from(prefixes.len()).unwrap_or(i64::MAX);
        let at = if offset < 0 {
            (len + offset).max(0)
        } else {
            offset.min(len)
        };
        prefixes.insert(usize::try_from(at).unwrap_or(0), Value::from(prefix));
        vars.insert(
            Key::from("block_prefixes"),
            Value::Array(PhpArray::list(prefixes)),
        );
    });
}

/// `$attr[$name] ??= $value`.
fn default_attr(attr: &mut PhpArray, name: &str, value: Value) {
    let key = Key::from(name);
    if matches!(attr.get(&key), None | Some(Value::Null)) {
        attr.insert(key, value);
    }
}

/// Sets the live action attributes of a button view: `data-action`,
/// `data-live-action-param`, `data-live-name-param` and the `extra` ones.
fn live_button_attr(button: &FormViewRef, action: &str, name: Value, extra: &[(&str, Value)]) {
    let mut attr = match button.var("attr") {
        Value::Array(attr) => attr,
        _ => PhpArray::new(),
    };
    default_attr(&mut attr, "data-action", Value::from("live#action"));
    default_attr(&mut attr, "data-live-action-param", Value::from(action));
    default_attr(&mut attr, "data-live-name-param", name);
    for (key, value) in extra {
        default_attr(&mut attr, key, value.clone());
    }
    button.set_var("attr", Value::Array(attr));
}

/// The prototype form a config attribute holds.
fn prototype(form: &FormRef, attribute: &str) -> Option<FormRef> {
    let config = form.get_config();
    if !config.has_attribute(attribute) {
        return None;
    }
    form_of(&config.get_attribute(attribute, Value::Null))
}

impl FormTypeInterface for LiveCollectionType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if option(options, "allow_add").is_truthy() {
            let prototype = builder.create(
                "add",
                Some(&type_option(options, "button_add_type")),
                array_option(options, "button_add_options"),
            )?;
            builder.set_attribute("button_add_prototype", form_object(&prototype.get_form()?))?;
        }

        if option(options, "allow_delete").is_truthy() {
            let prototype = builder.create(
                "delete",
                Some(&type_option(options, "button_delete_type")),
                array_option(options, "button_delete_options"),
            )?;
            builder.set_attribute(
                "button_delete_prototype",
                form_object(&prototype.get_form()?),
            )?;
        }
        Ok(())
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        if let Some(prototype) = prototype(form, "button_add_prototype") {
            prototype.set_parent(Some(form))?;
            let button = prototype.create_view(Some(view))?;
            view.set_view_var("button_add", &button);

            live_button_attr(&button, "addCollectionItem", view.var("full_name"), &[]);

            splice_block_prefix(&button, 1, "live_collection_button_add");
        }
        Ok(())
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        let entries = form.all();
        let mut prefix_offset = -2;
        // check if the entry type also defines a block prefix
        if let Some((_name, entry)) = entries.first()
            && entry
                .get_config()
                .get_option("block_prefix", Value::Null)
                .is_truthy()
        {
            prefix_offset -= 1;
        }

        let entry_views = view.children();
        for (_name, entry_view) in &entry_views {
            splice_block_prefix(entry_view, prefix_offset, "live_collection_entry");
        }

        if let Some(prototype) = prototype(form, "button_delete_prototype") {
            let mut prototypes = Vec::with_capacity(entries.len());
            for (name, entry) in &entries {
                let clone = prototype.php_clone();
                clone.set_parent(Some(entry))?;
                prototypes.push((name.clone(), clone));
            }

            for (name, entry_view) in &entry_views {
                let Some((_name, prototype)) = prototypes.iter().find(|(k, _)| k == name) else {
                    // PHP: `null->createView()`; the views mirror the forms.
                    return Err(Error::php(Thrown::new(
                        "Error",
                        "Call to a member function createView() on null",
                        0,
                    )));
                };
                let button = prototype.create_view(Some(entry_view))?;
                entry_view.set_view_var("button_delete", &button);

                live_button_attr(
                    &button,
                    "removeCollectionItem",
                    view.var("full_name"),
                    &[(
                        "data-live-index-param",
                        Value::from(Key::from(name.as_str())),
                    )],
                );

                splice_block_prefix(&button, 1, "live_collection_button_delete");
            }
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let mut entry_options = PhpArray::new();
        entry_options.insert(Key::from("label"), Value::Bool(false));
        resolver
            .set_defaults([
                ("prototype", Value::Bool(false)),
                ("entry_options", Value::Array(entry_options)),
                ("button_add_type", Value::from(button_type::CLASS)),
                ("button_add_options", Value::Array(PhpArray::new())),
                ("button_delete_type", Value::from(button_type::CLASS)),
                ("button_delete_options", Value::Array(PhpArray::new())),
                ("allow_add", Value::Bool(true)),
                ("allow_delete", Value::Bool(true)),
                ("by_reference", Value::Bool(false)),
            ])
            .map(|_| ())
            .map_err(|e| Error::php(Thrown::new(e.class().name(), e.message().clone(), 0)))
    }

    fn get_block_prefix(&self) -> String {
        "live_collection".to_owned()
    }

    fn get_parent(&self) -> Option<String> {
        Some(collection_type::CLASS.to_owned())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
