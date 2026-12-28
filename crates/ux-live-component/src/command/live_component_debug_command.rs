//! Port of `Symfony\UX\LiveComponent\Command\LiveComponentDebugCommand`:
//! `debug:live-component`, which lists the live components or shows one.
//!
//! A console command must be `Send`, and the metadata factory is bound
//! to its thread (it asks the component factory, which renders with
//! Twig). So the command takes it as a closure and calls it when it
//! runs. `\ReflectionProperty` and `\ReflectionMethod` are the
//! [`LiveComponentClass`] of the component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Command/LiveComponentDebugCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the metadata factory closure is shared (Arc), as console commands are Send; the factory itself is thread-bound (Rc)"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::json::encode;
use php_value::reflection::ParameterInfo;
use php_value::{Key, PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::helper::table::Row;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};
use symfony_type_info::Type;

use crate::attribute::LiveComponentClass;
use crate::attribute::as_live_component::AsLiveComponent;
use crate::metadata::live_component_metadata::LiveComponentMetadata;
use crate::metadata::live_component_metadata_factory::{
    Error as MetadataError, LiveComponentMetadataFactory, attribute, live_component_class,
    properties_for,
};

/// `LiveComponentDebugCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Command\\LiveComponentDebugCommand";

/// The closure that gives the metadata factory of the running thread.
pub type MetadataFactoryClosure =
    Arc<dyn Fn() -> Result<Rc<LiveComponentMetadataFactory>> + Send + Sync>;

/// `class LiveComponentDebugCommand extends Command`.
pub struct LiveComponentDebugCommand {
    metadata_factory: MetadataFactoryClosure,
    /// `$liveComponentList`: the classes of the live components.
    live_component_list: Vec<String>,
}

impl LiveComponentDebugCommand {
    /// `new LiveComponentDebugCommand($metadataFactory,
    /// $liveComponentList)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(
        metadata_factory: MetadataFactoryClosure,
        live_component_list: &PhpArray,
    ) -> Result<Command> {
        let live_component_list = live_component_list
            .iter()
            .map(|(_, class)| string(class))
            .collect();
        Command::with_handler(
            Self {
                metadata_factory,
                live_component_list,
            },
            None,
        )
    }

    /// `findComponentName($io, $name, $interactive)`.
    fn find_component_name(
        &self,
        factory: &LiveComponentMetadataFactory,
        io: &mut SymfonyStyle<'_>,
        name: &str,
        interactive: bool,
    ) -> Result<Option<String>> {
        let mut components: Vec<String> = Vec::new();
        for class_name in &self.live_component_list {
            let metadata = get_metadata(factory, class_name)?;
            let component_name = component_name(&metadata)?;
            if name == component_name {
                return Ok(Some(name.to_owned()));
            }
            if component_name.contains(name) && !components.contains(&component_name) {
                components.push(component_name);
            }
        }

        if interactive && !components.is_empty() {
            let choices: PhpArray = components
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    (
                        Key::Int(i64::try_from(i).unwrap_or(i64::MAX)),
                        Value::from(name),
                    )
                })
                .collect();
            let chosen = io.choice(
                "Select one of the following component to display its information",
                choices,
                Value::Int(0),
                false,
            )?;
            return Ok(Some(string(&chosen)));
        }

        Ok(None)
    }

    /// `findComponents($eventFilter)`: class => metadata.
    fn find_components(
        &self,
        factory: &LiveComponentMetadataFactory,
        event_filter: Option<&str>,
    ) -> Result<Vec<(String, LiveComponentMetadata)>> {
        let mut components: Vec<(String, LiveComponentMetadata)> = Vec::new();
        for class_name in &self.live_component_list {
            if components.iter().any(|(class, _)| class == class_name) {
                continue;
            }
            if let Some(event_filter) = event_filter {
                let listening = live_listeners(class_name)
                    .iter()
                    .any(|listener| entry(listener, "event") == event_filter);
                if !listening {
                    continue;
                }
            }
            components.push((class_name.clone(), get_metadata(factory, class_name)?));
        }

        Ok(components)
    }

    /// `displayComponentDetails($io, $name)`.
    fn display_component_details(
        factory: &LiveComponentMetadataFactory,
        io: &mut SymfonyStyle<'_>,
        name: &str,
    ) -> Result<()> {
        let metadata = get_metadata(factory, name)?;
        let class = component_class(&metadata)?;

        let mut table = io.create_table()?;
        table.set_header_title(Some("Component"));
        table.set_headers(["Property", "Value"]);
        table.add_rows(vec![
            Row::cells(["Name".to_owned(), component_name(&metadata)?]),
            Row::cells(["Class".to_owned(), class.clone()]),
        ]);

        table.add_rows(vec![
            Row::cells([
                "LiveProps".to_owned(),
                get_component_live_props(&metadata, &class)?.join("\n"),
            ]),
            Row::cells([
                "LiveListeners".to_owned(),
                get_component_live_listeners(&class)?.join("\n"),
            ]),
        ]);

        table.render()
    }

    /// `displayComponentsTable($components, $io)`.
    fn display_components_table(
        components: &[(String, LiveComponentMetadata)],
        io: &mut SymfonyStyle<'_>,
    ) -> Result<()> {
        let mut table = io.create_table()?;
        table.set_style("default")?;
        table.set_header_title(Some("Components"));
        table.set_headers(["Name", "Class"]);
        for (_, component) in components {
            table.add_row(Row::cells([
                component_name(component)?,
                // getClass() ?? ''
                component_class(component).unwrap_or_default(),
            ]));
        }
        table.render()
    }
}

impl CommandHandler for LiveComponentDebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:live-component",
            Some("Display live components and their usage for an application"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputArgument::new(
                "name",
                Some(OPTIONAL),
                "A LiveComponent name or part of the name",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "listening",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Filter list to display only those listening to the given event",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(include_str!("live_component_debug_command_help.txt"));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let factory = (self.metadata_factory)()?;
        let name = input.get_argument("name")?;
        let listening = input.get_option("listening")?;
        let interactive = input.is_interactive();
        let mut io = SymfonyStyle::new(input, output)?;

        if let Value::String(name) = name {
            let name = name.to_string_lossy().into_owned();
            let Some(component_name) =
                self.find_component_name(&factory, &mut io, &name, interactive)?
            else {
                io.error(&[&format!("Unknown component \"{name}\".")])?;

                return Ok(FAILURE);
            };

            Self::display_component_details(&factory, &mut io, &component_name)?;

            return Ok(SUCCESS);
        }

        let event_filter = (!listening.is_null()).then(|| string(&listening));
        let components = self.find_components(&factory, event_filter.as_deref())?;

        Self::display_components_table(&components, &mut io)?;

        Ok(SUCCESS)
    }
}

/// `$this->metadataFactory->getMetadata($name)`.
fn get_metadata(
    factory: &LiveComponentMetadataFactory,
    name: &str,
) -> Result<LiveComponentMetadata> {
    factory.get_metadata(name.as_bytes()).map_err(|e| match e {
        MetadataError::Twig(e) => ConsoleError::Other {
            class: e.class().to_owned(),
            message: e.to_string(),
        },
        MetadataError::Thrown(thrown) => thrown_error(&thrown),
    })
}

/// `$metadata->getComponentMetadata()->getName()`.
fn component_name(metadata: &LiveComponentMetadata) -> Result<String> {
    metadata
        .get_component_metadata()
        .name()
        .map(|name| name.to_string_lossy().into_owned())
        .map_err(|e| ConsoleError::Other {
            class: e.class().to_owned(),
            message: e.to_string(),
        })
}

/// `$metadata->getComponentMetadata()->getClass()`.
fn component_class(metadata: &LiveComponentMetadata) -> Result<String> {
    metadata
        .get_component_metadata()
        .class()
        .map(|class| class.to_string_lossy().into_owned())
        .map_err(|e| ConsoleError::Other {
            class: e.class().to_owned(),
            message: e.to_string(),
        })
}

/// What `new \ReflectionClass($class)` sees: the class with its
/// attributes.
fn reflection_class(class: &str) -> Result<LiveComponentClass> {
    live_component_class(class).ok_or_else(|| ConsoleError::Other {
        class: "ReflectionException".to_owned(),
        message: format!("Class \"{class}\" does not exist"),
    })
}

/// `AsLiveComponent::liveListeners($class)`.
fn live_listeners(class: &str) -> Vec<PhpArray> {
    live_component_class(class)
        .map_or_else(Vec::new, |class| AsLiveComponent::live_listeners(&class))
}

/// `getComponentLiveProps($component)`.
fn get_component_live_props(component: &LiveComponentMetadata, class: &str) -> Result<Vec<String>> {
    let reflection_class = reflection_class(class)?;
    let mut live_props: Vec<String> = Vec::new();
    for live_prop in component
        .get_all_live_props_metadata(None)
        .map_err(|e| thrown_error(&e))?
    {
        let name = live_prop.get_name();
        let declaring_class = find_live_prop_class(&reflection_class, name)?;
        // a child class can redeclare the property to change its default value
        let reflection = properties_for(&reflection_class.info)
            .into_iter()
            .find(|property| property.name == name)
            .ok_or_else(|| ConsoleError::Other {
                class: "ReflectionException".to_owned(),
                message: format!("Property {class}::${name} does not exist"),
            })?;
        let ty = display_type(live_prop.get_type());
        let property_name = format!("${name}");
        // an untyped property's default is null, which displays as nothing
        let default_value_display = display_default_value(reflection.default.as_ref());
        let arguments = declaring_class.live_prop_arguments_of(name);
        let arguments_display = match arguments {
            Some(arguments) if !arguments.is_empty() => {
                let arguments: Vec<String> = arguments
                    .iter()
                    .map(|(key, value)| format!("{}: {}", key_string(key), json_encode(value)))
                    .collect();
                format!(" ({})", arguments.join(", "))
            }
            _ => String::new(),
        };

        live_props.push(format!(
            "{ty}{property_name}{default_value_display}{arguments_display}"
        ));
    }

    Ok(live_props)
}

/// `findLivePropReflection($class, $name)`: the class, or the nearest
/// parent, whose property `name` has the `#[LiveProp]` attribute.
fn find_live_prop_class(class: &LiveComponentClass, name: &str) -> Result<LiveComponentClass> {
    let has_live_prop = |class: &LiveComponentClass| {
        class
            .info
            .properties
            .iter()
            .any(|property| property.name == name && attribute(property).is_some())
    };
    if has_live_prop(class) {
        return Ok(class.clone());
    }
    class
        .info
        .parents
        .iter()
        .filter_map(|parent| live_component_class(parent))
        .find(has_live_prop)
        .ok_or_else(|| {
            ConsoleError::Logic(format!(
                "Property \"{name}\" has no \"#[LiveProp]\" attribute."
            ))
        })
}

/// `getComponentLiveListeners($class)`.
fn get_component_live_listeners(class: &str) -> Result<Vec<String>> {
    let reflection_class = reflection_class(class)?;
    let mut events = Vec::new();
    for live_listener in AsLiveComponent::live_listeners(&reflection_class) {
        let name = entry(&live_listener, "event");
        let method_name = entry(&live_listener, "action");
        let method = reflection_class
            .info
            .methods
            .iter()
            .find(|method| method.name.eq_ignore_ascii_case(&method_name))
            .ok_or_else(|| ConsoleError::Other {
                class: "ReflectionException".to_owned(),
                message: format!("Method {class}::{method_name}() does not exist"),
            })?;
        let parameters: Vec<String> = method
            .parameters
            .iter()
            .filter(|parameter| {
                reflection_class
                    .live_args_of(&method.name, &parameter.name)
                    .next()
                    .is_some()
            })
            .map(display_parameter)
            .collect();
        let parameters_display = if parameters.is_empty() {
            String::new()
        } else {
            format!(" ({})", parameters.join(", "))
        };

        events.push(format!("{name} => {method_name}{parameters_display}"));
    }

    Ok(events)
}

/// `displayType($parameter->getType()).'$'.$parameter->getName()
/// .displayDefaultValue(...)`.
fn display_parameter(parameter: &ParameterInfo) -> String {
    let ty = parameter
        .ty
        .as_ref()
        .map_or_else(String::new, |ty| format!("{ty} "));
    format!(
        "{ty}${}{}",
        parameter.name,
        display_default_value(parameter.default.as_ref())
    )
}

/// `displayType($type)` of a type-info type.
fn display_type(ty: Option<&Type>) -> String {
    let Some(ty) = ty else {
        return String::new();
    };
    let mut display = ty.to_string();
    if ty.is_nullable() && !display.contains("null") {
        display = format!("?{display}");
    }
    if !display.is_empty() {
        display.push(' ');
    }

    display
}

/// `displayDefaultValue($defaultValue)`.
fn display_default_value(default_value: Option<&Value>) -> String {
    match default_value {
        Some(value) if !value.is_null() => format!(" = {}", json_encode(value)),
        _ => String::new(),
    }
}

/// `$array[$key]` as a string.
fn entry(array: &PhpArray, key: &str) -> String {
    array.get(&Key::from(key)).map_or_else(String::new, string)
}

fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

fn json_encode(value: &Value) -> String {
    encode(value, 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

fn thrown_error(thrown: &php_value::Thrown) -> ConsoleError {
    ConsoleError::Other {
        class: thrown.class.clone(),
        message: thrown.message.to_string_lossy().into_owned(),
    }
}
