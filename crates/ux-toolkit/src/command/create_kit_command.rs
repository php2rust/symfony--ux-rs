//! `CreateKitCommand`: `ux:toolkit:create-kit`, which creates a new kit
//! in the working directory.
//!
//! Upstream: symfony/ux-toolkit src/Command/CreateKitCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "console question validators are shared as Arc"
)]

use std::sync::Arc;

use php_value::json::{JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, encode};
use php_value::{Key, PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::question::question::Question;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};
use symfony_filesystem::Filesystem;

use crate::assert::Assert;
use crate::command::{console_error, text};
use crate::installer::InstallationDirectories;
use crate::php::filter_validate_url;

/// `CreateKitCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Toolkit\\Command\\CreateKitCommand";

/// The component the new kit ships.
const BUTTON_TEMPLATE: &str = include_str!("create_kit/Button.html.twig");

/// The README.md of that component.
const BUTTON_README: &str = include_str!("create_kit/README.md");

/// `class CreateKitCommand extends Command`.
#[derive(Debug)]
pub struct CreateKitCommand {
    filesystem: Filesystem,
    /// The directory relative paths resolve against: PHP's working
    /// directory, unless a test gives another.
    working_dir: Option<String>,
}

impl CreateKitCommand {
    /// `new CreateKitCommand($filesystem)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(filesystem: Filesystem) -> Result<Command> {
        Command::with_handler(
            Self {
                filesystem,
                working_dir: None,
            },
            None,
        )
    }

    /// The command, creating the kit in `working_dir` instead of the
    /// process's working directory (upstream's test `chdir()`s there).
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command_in(filesystem: Filesystem, working_dir: impl Into<String>) -> Result<Command> {
        Command::with_handler(
            Self {
                filesystem,
                working_dir: Some(working_dir.into()),
            },
            None,
        )
    }

    fn dump_file(&self, path: &str, content: &str) -> Result<()> {
        let path = self
            .working_dir
            .as_ref()
            .map_or_else(|| path.to_owned(), |dir| format!("{dir}/{path}"));
        self.filesystem
            .dump_file(path.as_bytes(), content.as_bytes())
            .map_err(|e| ConsoleError::Other {
                class: e.class().name().to_owned(),
                message: String::from_utf8_lossy(e.message()).into_owned(),
            })
    }
}

/// PHP's `empty($value)` for a question's answer.
fn empty(value: &Value) -> bool {
    !value.is_truthy()
}

/// `new \Exception($message)`.
fn exception(message: &str) -> ConsoleError {
    ConsoleError::Other {
        class: "Exception".to_owned(),
        message: message.to_owned(),
    }
}

/// `json_encode($data, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES)`.
fn json(data: PhpArray) -> String {
    encode(
        &Value::Array(data),
        JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES,
        512,
    )
    .ok()
    .and_then(|encoded| encoded.json)
    .unwrap_or_default()
}

fn object(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from(key), value);
    }
    array
}

fn list(values: &[&str]) -> Value {
    let mut array = PhpArray::new();
    for (i, value) in (0_i64..).zip(values) {
        array.insert(Key::Int(i), Value::from(*value));
    }
    Value::Array(array)
}

impl CommandHandler for CreateKitCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:toolkit:create-kit",
            Some("Create a new kit"),
            &[],
            true,
            None,
            &[],
        ))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut io = SymfonyStyle::new(input, output)?;

        // Get the kit name
        let mut question = Question::new("What's the name of your kit?", Value::Null);
        question.set_validator(Some(Arc::new(|value: Value| {
            if empty(&value) {
                return Err(ConsoleError::Runtime(
                    "Kit name cannot be empty.".to_owned(),
                ));
            }
            Assert::kit_name(&text(&value)).map_err(|e| console_error(&e))?;

            Ok(value)
        })));
        let kit_name = text(&io.ask_question(&question)?);

        // Get the kit homepage
        let mut question = Question::new("What's the Homepage URL of your kit?", Value::Null);
        question.set_validator(Some(Arc::new(|value: Value| {
            if empty(&value) || !filter_validate_url(&text(&value)) {
                return Err(exception("The homepage URL must be valid."));
            }

            Ok(value)
        })));
        let kit_homepage = text(&io.ask_question(&question)?);

        // Get the kit license
        let mut question = Question::new("What is the license of your kit?", Value::Null);
        question.set_validator(Some(Arc::new(|value: Value| {
            if empty(&value) {
                return Err(exception("The license cannot be empty."));
            }

            Ok(value)
        })));
        let kit_license = text(&io.ask_question(&question)?);

        // Create the kit
        self.dump_file(
            "manifest.json",
            &json(object(vec![
                (
                    "$schema",
                    Value::from("../vendor/symfony/ux-toolkit/schema-kit-v1.json"),
                ),
                ("name", Value::from(kit_name.as_str())),
                (
                    "description",
                    Value::from("A custom kit for Symfony UX Toolkit."),
                ),
                ("homepage", Value::from(kit_homepage.as_str())),
                ("license", Value::from(kit_license.as_str())),
            ])),
        )?;

        // Create a component
        self.dump_file(
            "Button/templates/components/Button.html.twig",
            BUTTON_TEMPLATE,
        )?;

        self.dump_file(
            "Button/manifest.json",
            &json(object(vec![
                (
                    "$schema",
                    Value::from("../vendor/symfony/ux-toolkit/schema-kit-recipe-v1.json"),
                ),
                ("name", Value::from("Button")),
                (
                    "copy-files",
                    Value::Array(object(vec![(
                        "templates/components/",
                        Value::from(format!(
                            "{}/",
                            InstallationDirectories::COMPONENTS_DIR_PLACEHOLDER
                        )),
                    )])),
                ),
                (
                    "dependencies",
                    Value::Array(object(vec![(
                        "composer",
                        list(&[
                            "twig/extra-bundle",
                            "twig/html-extra:^3.24.0",
                            "symfony/ux-twig-component:^3.5",
                            "tales-from-a-dev/twig-tailwind-extra:^1.3.0",
                        ]),
                    )])),
                ),
            ])),
        )?;

        // Document the component in its README — the single doc source rendered on ux.symfony.com.
        // Examples are inline ```twig {"preview":true} blocks, not separate files.
        self.dump_file("Button/README.md", BUTTON_README)?;

        io.success(&["Your kit has been created successfully, happy coding!"])?;

        Ok(SUCCESS)
    }
}
