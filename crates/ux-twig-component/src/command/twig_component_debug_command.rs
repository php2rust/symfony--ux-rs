//! Port of `Symfony\UX\TwigComponent\Command\TwigComponentDebugCommand`:
//! `debug:twig-component`, which lists the components or shows one.
//!
//! A console command must be `Send`, and the component factory and the
//! Twig environment are not (Twig shares its loader and extensions with
//! `Rc`). So the command takes them as a service closure (as
//! `service_closure()` gives a lazy service) and calls it when it runs.
//! The closure also gives:
//!
//! - the Twig loader when it is a `FilesystemLoader` (twig-rs has no
//!   `instanceof` on a loader), and
//! - the component classes, which are what `new \ReflectionClass()` sees.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-twig-component src/Command/TwigComponentDebugCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the service closure is shared (Arc), as console commands are Send; Twig shares its loader (Rc)"
)]

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use php_value::json::encode;
use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo, Visibility};
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::helper::table::Row;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};
use symfony_finder::Finder;
use twig::environment::Environment;
use twig::loader::{FilesystemLoader, MAIN_NAMESPACE};
use twig::node::{Attr, Node};

use crate::attribute::ComponentClass;
use crate::component_factory::ComponentFactory;
use crate::component_metadata::ComponentMetadata;
use crate::twig::props_node;

/// `TwigComponentDebugCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\Command\\TwigComponentDebugCommand";

/// The services the command uses.
pub struct Services {
    /// `ux.twig_component.component_factory`.
    pub component_factory: ComponentFactory,
    /// `twig`.
    pub twig: Environment,
    /// `$twig->getLoader()` when it is a `FilesystemLoader`.
    pub filesystem_loader: Option<Rc<FilesystemLoader>>,
    /// The component classes, as `ReflectionClass` sees them.
    pub classes: Vec<ComponentClass>,
}

/// The closure that gives the [`Services`].
pub type ServicesClosure = Arc<dyn Fn() -> Services + Send + Sync>;

/// `class TwigComponentDebugCommand extends Command`.
pub struct TwigComponentDebugCommand {
    twig_templates_path: String,
    services: ServicesClosure,
    /// `$componentClassMap`: class => component name.
    component_class_map: Vec<(String, String)>,
    anonymous_directory: String,
}

impl TwigComponentDebugCommand {
    /// `new TwigComponentDebugCommand($twigTemplatesPath,
    /// $componentFactory, $twig, $componentClassMap,
    /// $anonymousDirectory)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(
        twig_templates_path: &str,
        services: ServicesClosure,
        component_class_map: &PhpArray,
        anonymous_directory: Option<&str>,
    ) -> Result<Command> {
        let component_class_map = component_class_map
            .iter()
            .map(|(class, name)| {
                (
                    String::from_utf8_lossy(&class.bytes()).into_owned(),
                    string(name),
                )
            })
            .collect();
        Command::with_handler(
            Self {
                twig_templates_path: twig_templates_path.to_owned(),
                services,
                component_class_map,
                anonymous_directory: anonymous_directory.unwrap_or("components").to_owned(),
            },
            None,
        )
    }

    /// `findComponentName($io, $name, $interactive)`.
    fn find_component_name(
        &self,
        services: &Services,
        io: &mut SymfonyStyle<'_>,
        name: &str,
        interactive: bool,
    ) -> Result<Option<String>> {
        let mut components: Vec<String> = Vec::new();
        for (_, component_name) in &self.component_class_map {
            if name == component_name {
                return Ok(Some(name.to_owned()));
            }
            if component_name.contains(name) && !components.contains(component_name) {
                components.push(component_name.clone());
            }
        }
        for component_name in self.find_anonymous_components(services)? {
            if components.contains(&component_name) {
                continue;
            }
            if name == component_name {
                return Ok(Some(name.to_owned()));
            }
            if component_name.contains(name) {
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
            return Ok(chosen.to_php_string().map(|name| lossy(name.as_bytes())));
        }

        Ok(None)
    }

    /// `findComponents()`: name => metadata.
    fn find_components(&self, services: &Services) -> Result<Vec<(String, ComponentMetadata)>> {
        let mut components: Vec<(String, ComponentMetadata)> = Vec::new();
        let names = self
            .component_class_map
            .iter()
            .map(|(_, name)| name.clone())
            .chain(self.find_anonymous_components(services)?);
        for name in names {
            if components.iter().any(|(n, _)| *n == name) {
                continue;
            }
            let metadata = services
                .component_factory
                .metadata_for(name.as_bytes())
                .map_err(twig_error)?;
            components.push((name, metadata));
        }

        Ok(components)
    }

    /// `findAnonymousComponents()`: the component names (the map's keys
    /// and values are the same).
    fn find_anonymous_components(&self, services: &Services) -> Result<Vec<String>> {
        let components_dir = format!("{}/{}", self.twig_templates_path, self.anonymous_directory);
        let mut dirs: Vec<(String, String)> = vec![(components_dir, MAIN_NAMESPACE.to_owned())];
        if let Some(twig_loader) = &services.filesystem_loader {
            for namespace in twig_loader.namespaces() {
                if namespace.starts_with('!') {
                    continue; // ignore parent convention namespaces
                }

                for path in twig_loader.paths(&namespace) {
                    let components_dir = if namespace == MAIN_NAMESPACE {
                        format!("{path}/{}", self.anonymous_directory)
                    } else {
                        format!("{path}/components")
                    };

                    if !Path::new(&components_dir).is_dir() {
                        continue;
                    }

                    set(&mut dirs, components_dir, namespace.clone());
                }
            }
        }

        let mut components: Vec<String> = Vec::new();
        let mut finder_templates = Finder::new();
        finder_templates
            .files()
            .r#in(dirs.iter().map(|(dir, _)| dir.clone()).collect::<Vec<_>>())
            .map_err(|e| ConsoleError::Other {
                class: e.class().to_owned(),
                message: e.to_string(),
            })?
            .not_path("/_")
            .name("*.html.twig");
        let templates = finder_templates
            .get_iterator()
            .map_err(|e| ConsoleError::Other {
                class: e.class().to_owned(),
                message: e.to_string(),
            })?;
        for template in templates {
            let template = template.map_err(|e| ConsoleError::Other {
                class: e.class().to_owned(),
                message: e.to_string(),
            })?;
            let relative_pathname = lossy(template.get_relative_pathname());
            // The Finder gives `/` on every system, also where upstream
            // reads DIRECTORY_SEPARATOR.
            let mut component = relative_pathname.replace('/', ":");
            // remove file extension ".html.twig"
            component.truncate(component.len().saturating_sub(10));
            let mut path = lossy(template.get_path());

            let relative_path = lossy(template.get_relative_path());
            if !relative_path.is_empty() {
                path.truncate(path.len().saturating_sub(relative_path.len()));
                path = path.trim_end_matches('/').to_owned();
            }

            if let Some((_, namespace)) = dirs.iter().find(|(dir, _)| *dir == path)
                && namespace != MAIN_NAMESPACE
            {
                component = format!("{namespace}:{component}");
            }

            if !components.contains(&component) {
                components.push(component);
            }
        }

        Ok(components)
    }

    /// `displayComponentDetails($io, $name)`.
    fn display_component_details(
        services: &Services,
        io: &mut SymfonyStyle<'_>,
        name: &str,
    ) -> Result<()> {
        let metadata = services
            .component_factory
            .metadata_for(name.as_bytes())
            .map_err(twig_error)?;

        let mut rows = vec![
            Row::cells([
                "Name".to_owned(),
                lossy(metadata.name().map_err(twig_error)?.as_bytes()),
            ]),
            Row::cells([
                "Class".to_owned(),
                string(&metadata.get("class", Value::Null)),
            ]),
            Row::cells([
                "Template".to_owned(),
                lossy(metadata.template().map_err(twig_error)?.as_bytes()),
            ]),
        ];

        // Anonymous Component
        if metadata.is_anonymous() {
            rows.extend([
                Row::cells(["Type", "<comment>Anonymous</comment>"]),
                Row::separator(),
                Row::cells([
                    "Properties".to_owned(),
                    Self::get_anonymous_component_properties(services, &metadata)?.join("\n"),
                ]),
            ]);
            return render_details(io, rows);
        }

        let class_name = lossy(metadata.class().map_err(twig_error)?.as_bytes());
        let reflector = services
            .classes
            .iter()
            .find(|c| c.info.name.eq_ignore_ascii_case(&class_name))
            .ok_or_else(|| ConsoleError::Other {
                class: "ReflectionException".to_owned(),
                message: format!("Class \"{class_name}\" does not exist"),
            })?;

        rows.extend([
            Row::cells([
                "Type",
                if metadata.get("live", Value::Null).is_truthy() {
                    "<info>Live</info>"
                } else {
                    ""
                },
            ]),
            Row::separator(),
            // ['Attributes Var', $metadata->get('attributes_var')],
            Row::cells([
                "Public Props",
                if metadata.is_public_props_exposed() {
                    "Yes"
                } else {
                    "No"
                },
            ]),
            Row::cells([
                "Properties".to_owned(),
                get_component_properties(&metadata, reflector).join("\n"),
            ]),
        ]);

        let mut hooks = Vec::new();
        for (hook, methods) in [
            ("PreMount", metadata.pre_mounts()),
            ("Mount", metadata.mounts()),
            ("PostMount", metadata.post_mounts()),
        ] {
            for method in methods {
                let method = get_method(&reflector.info, &method)?;
                hooks.push(Row::cells([hook.to_owned(), log_method(method)]));
            }
        }
        if !hooks.is_empty() {
            rows.push(Row::separator());
            rows.extend(hooks);
        }

        render_details(io, rows)
    }

    /// `displayComponentsTable($io, $components)`.
    fn display_components_table(
        io: &mut SymfonyStyle<'_>,
        components: &[(String, ComponentMetadata)],
    ) -> Result<()> {
        let mut table = io.create_table()?;
        table.set_style("default")?;
        table.set_header_title(Some("Components"));
        table.set_headers(["Name", "Class", "Template", "Type"]);
        for (_, metadata) in components {
            let class = metadata.get("class", Value::Null);
            let type_ = if metadata.get("live", Value::Null).is_truthy() {
                "<info>Live</info>"
            } else if class.is_truthy() {
                ""
            } else {
                "<comment>Anon</comment>"
            };
            table.add_row(Row::cells([
                lossy(metadata.name().map_err(twig_error)?.as_bytes()),
                if class.is_truthy() {
                    lossy(metadata.class().map_err(twig_error)?.as_bytes())
                } else {
                    String::new()
                },
                lossy(metadata.template().map_err(twig_error)?.as_bytes()),
                type_.to_owned(),
            ]));
        }
        table.render()
    }

    /// `getAnonymousComponentProperties($metadata)`: extract properties
    /// from the `{% props %}` tag in the anonymous template.
    fn get_anonymous_component_properties(
        services: &Services,
        metadata: &ComponentMetadata,
    ) -> Result<Vec<String>> {
        let twig = &services.twig;
        let template = metadata.template().map_err(twig_error)?;
        let source = twig
            .load(template.as_bytes())
            .and_then(|wrapper| wrapper.unwrap_template(twig))
            .map_err(twig_error)?
            .source()
            .as_ref()
            .clone();
        let token_stream = twig.tokenize(source).map_err(twig_error)?;
        let module_node = twig.parse(token_stream).map_err(twig_error)?;

        let props_node = module_node
            .get_node("body")
            .map_err(twig_error)?
            .children()
            .into_iter()
            .flat_map(|(_, body_node)| body_node.children())
            .map(|(_, node)| node)
            .find(is_props_node);
        let Some(props_node) = props_node else {
            return Ok(Vec::new());
        };

        let Some(Attr::Array(property_names)) = props_node.attr("names") else {
            return Ok(Vec::new());
        };
        let mut properties = Vec::new();
        for (_, prop_name) in property_names {
            let prop_name = lossy(prop_name.as_bytes().unwrap_or_default());
            let property = if let Some(value_node) = props_node.node(prop_name.as_bytes())
                && let Some(value) = value_node.attr("value")
            {
                let value = match value {
                    Attr::Bool(value) => if value { "true" } else { "false" }.to_owned(),
                    value => json_encode(&attr_value(&value)),
                };
                format!("{prop_name} = {value}")
            } else {
                prop_name
            };
            properties.push(property);
        }

        Ok(properties)
    }
}

impl CommandHandler for TwigComponentDebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:twig-component",
            Some("Display components and them usages for an application"),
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
                "A component name or part of the component name",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(include_str!("twig_component_debug_command_help.txt"));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let services = (self.services)();
        let name = input.get_argument("name")?;
        let interactive = input.is_interactive();
        let mut io = SymfonyStyle::new(input, output)?;

        if let Value::String(name) = name {
            let name = lossy(name.as_bytes());
            let Some(component) =
                self.find_component_name(&services, &mut io, &name, interactive)?
            else {
                io.error(&[&format!("Unknown component \"{name}\".")])?;

                return Ok(FAILURE);
            };

            Self::display_component_details(&services, &mut io, &component)?;

            return Ok(SUCCESS);
        }

        let components = self.find_components(&services)?;
        Self::display_components_table(&mut io, &components)?;

        Ok(SUCCESS)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("name") {
            let services = (self.services)();
            let names: Vec<Value> = self
                .find_components(&services)?
                .into_iter()
                .map(|(name, _)| Value::from(name.as_str()))
                .collect();
            suggestions.suggest_values(&names);
        }
        Ok(())
    }
}

/// The details table: `createTable()`, `setHeaderTitle('Component')`,
/// the headers, the rows and `render()`.
fn render_details(io: &mut SymfonyStyle<'_>, rows: Vec<Row>) -> Result<()> {
    let mut table = io.create_table()?;
    table.set_header_title(Some("Component"));
    table.set_headers(["Property", "Value"]);
    table.add_rows(rows);
    table.render()
}

/// `getComponentProperties($metadata)`: property name => display.
fn get_component_properties(metadata: &ComponentMetadata, class: &ComponentClass) -> Vec<String> {
    let mut properties: Vec<(String, String)> = Vec::new();
    for property in &class.info.properties {
        let property_name = &property.name;

        if metadata.is_public_props_exposed() && property.visibility == Visibility::Public {
            let type_name = type_name(property);
            let value = property.default.clone().unwrap_or(Value::Null);
            let property_display = if value.is_null() {
                format!("{type_name} ${property_name}")
            } else {
                format!("{type_name} ${property_name} = {}", json_encode(&value))
            };
            set(&mut properties, property_name.clone(), property_display);
        }

        for (_, attribute) in class
            .exposed_properties
            .iter()
            .filter(|(name, _)| name == property_name)
        {
            set(
                &mut properties,
                property_name.clone(),
                attribute
                    .name
                    .clone()
                    .unwrap_or_else(|| property_name.clone()),
            );
        }
    }

    properties.into_iter().map(|(_, display)| display).collect()
}

/// `$type instanceof \ReflectionNamedType ? $type->getName() : (string)
/// $type`.
fn type_name(property: &PropertyInfo) -> String {
    property.ty.as_ref().map_or_else(String::new, |ty| {
        ty.name().map_or_else(|| ty.to_string(), str::to_owned)
    })
}

/// `$reflector->getMethod($method)`.
fn get_method<'a>(class: &'a ClassInfo, method: &str) -> Result<&'a MethodInfo> {
    class
        .methods
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(method))
        .ok_or_else(|| ConsoleError::Other {
            class: "ReflectionException".to_owned(),
            message: format!("Method {}::{method}() does not exist", class.name),
        })
}

/// `$logMethod`: `name($a, $b)`.
fn log_method(method: &MethodInfo) -> String {
    let params: Vec<String> = method
        .parameters
        .iter()
        .map(|p| format!("${}", p.name))
        .collect();
    format!("{}({})", method.name, params.join(", "))
}

/// `PropsNode::class === $node::class`.
fn is_props_node(node: &Node) -> bool {
    node.attr_bytes("class").as_deref() == Some(props_node::CLASS.as_bytes())
}

/// A node attribute as the PHP value it holds.
fn attr_value(attr: &Attr) -> Value {
    match attr {
        Attr::Bool(b) => Value::Bool(*b),
        Attr::Int(i) => Value::Int(*i),
        Attr::Float(f) => Value::Float(*f),
        Attr::Str(s) => Value::String(s.clone().into()),
        Attr::Array(entries) => {
            let mut array = PhpArray::new();
            for (key, value) in entries {
                let key = match key {
                    twig::Key::Int(i) => Key::Int(*i),
                    twig::Key::Str(s) => Key::from(PhpString::from(s.clone())),
                };
                array.insert(key, attr_value(value));
            }
            Value::Array(array)
        }
        Attr::Null | Attr::Callable(_) | Attr::Node(_) => Value::Null,
    }
}

/// `json_encode($value)`; `false` (printed as "") on failure.
fn json_encode(value: &Value) -> String {
    encode(value, 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// `$map[$key] = $value` on an ordered map.
fn set(map: &mut Vec<(String, String)>, key: String, value: String) {
    if let Some(entry) = map.iter_mut().find(|(k, _)| *k == key) {
        entry.1 = value;
    } else {
        map.push((key, value));
    }
}

/// A value as PHP's string cast gives it, for the strings the command
/// prints.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| lossy(s.as_bytes()))
}

/// Bytes as text.
fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A Twig error as the console's.
#[expect(clippy::needless_pass_by_value, reason = "a map_err() function")]
fn twig_error(e: twig::Error) -> ConsoleError {
    ConsoleError::Other {
        class: e.class().to_owned(),
        message: e.to_string(),
    }
}
