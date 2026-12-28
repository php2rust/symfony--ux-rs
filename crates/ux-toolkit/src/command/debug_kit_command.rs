//! `DebugKitCommand`: `ux:toolkit:debug-kit`, which shows a local Kit.
//!
//! Upstream: symfony/ux-toolkit src/Command/DebugKitCommand.php

use php_value::Value;
use symfony_console::Result;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::{Row, Table};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::{DefinitionItem, SymfonyStyle};

use crate::command::{absolute_path, console_error, text};
use crate::kit::KitFactory;

/// `DebugKitCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Toolkit\\Command\\DebugKitCommand";

/// The command's help.
const HELP: &str = include_str!("debug_kit_command_help.txt");

/// `class DebugKitCommand extends Command`.
#[derive(Debug)]
pub struct DebugKitCommand {
    kit_factory: KitFactory,
}

impl DebugKitCommand {
    /// `new DebugKitCommand($kitFactory)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(kit_factory: KitFactory) -> Result<Command> {
        Command::with_handler(Self { kit_factory }, None)
    }
}

/// `OutputFormatter::escape($text)`.
fn escape(text: &str) -> String {
    OutputFormatter::escape(text)
}

impl CommandHandler for DebugKitCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:toolkit:debug-kit",
            Some("Debug a local Kit."),
            &[],
            true,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "kit-path",
                Some(OPTIONAL),
                "The path to the kit to debug",
                Value::from("."),
                SuggestedValues::None,
            )?
            .set_help(HELP);
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let kit_path = absolute_path(&text(&input.get_argument("kit-path")?));
        let mut io = SymfonyStyle::new(input, output)?;
        let kit = self
            .kit_factory
            .create_kit_from_absolute_path(&kit_path)
            .map_err(|e| console_error(&e))?;

        io.title(&format!("Kit \"{}\"", escape(&kit.manifest.name)))?;

        io.definition_list(&[
            DefinitionItem::Pair("Name".into(), escape(&kit.manifest.name).into()),
            DefinitionItem::Pair("Homepage".into(), escape(&kit.manifest.homepage).into()),
            DefinitionItem::Pair("License".into(), escape(&kit.manifest.license).into()),
            DefinitionItem::Separator,
            DefinitionItem::Pair("Path".into(), escape(&kit.absolute_path).into()),
        ])?;

        io.section("Recipes")?;
        for recipe in kit.get_recipes(None) {
            let files = recipe
                .get_files()
                .map_err(|e| console_error(&e))?
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n");
            let dependencies = recipe
                .manifest
                .dependencies
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n");
            let or_na = |s: String| {
                if s.is_empty() {
                    "N/A".to_owned()
                } else {
                    escape(&s)
                }
            };

            Table::new(&mut io)
                .set_header_title(Some(&format!("Recipe: \"{}\"", escape(&recipe.name))))
                .set_horizontal(true)
                .set_headers(["File(s)", "Dependencies"])
                .add_row(Row::cells([or_na(files), or_na(dependencies)]))
                .set_column_width(1, 80)
                .set_column_max_width(1, 80)
                .render()?;
            io.new_line(1)?;
        }

        Ok(SUCCESS)
    }
}
