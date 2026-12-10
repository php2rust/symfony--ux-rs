//! Port of `Symfony\UX\Icons\Command\SearchIconCommand` (internal):
//! `ux:icons:search`, which searches icon sets and icons from
//! ux.symfony.com.
//!
//! When the search fails, upstream writes the exception's trace in debug
//! verbosity (`getTraceAsString()`); a Rust error has no PHP trace, so
//! nothing is written there.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/Command/SearchIconCommand.php

use php_value::{Key, PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, INVALID, SUCCESS};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::cursor::Cursor;
use symfony_console::formatter::output_formatter_style::OutputFormatterStyle;
use symfony_console::helper::table::{Row, Table};
use symfony_console::helper::table_cell::{Cell, CellOption, TableCell, TableCellStyle};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{OPTIONAL, REQUIRED};
use symfony_console::output::output::{OUTPUT_NORMAL, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};

use super::import_icon_command::console_error;
use crate::iconify::IconifyInterface;

/// `SearchIconCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Command\\SearchIconCommand";

/// `final class SearchIconCommand extends Command`.
pub struct SearchIconCommand {
    /// `$iconify`.
    iconify: Box<dyn IconifyInterface>,
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$array[$key1][$key2]...`.
fn at<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let mut value = value;
    for key in keys {
        let Value::Array(array) = value else {
            return None;
        };
        value = array.get(&Key::from(*key))?;
    }
    Some(value)
}

/// `$array[...] ?? $default` as a string.
fn text_at(value: &Value, keys: &[&str], default: &str) -> String {
    at(value, keys)
        .filter(|v| !v.is_null())
        .map_or_else(|| default.to_owned(), text)
}

/// `formatIcon($output, $icon, $padding)`: the icon with the
/// `icon-prefix` and `icon-name` styles (defined on first use).
fn format_icon(output: &mut dyn OutputInterface, icon: &str, padding: bool) -> Result<String> {
    let formatter = output.get_formatter();
    if !formatter.has_style("icon-prefix") {
        formatter.set_style(
            "icon-prefix",
            OutputFormatterStyle::new(Some("bright-white"), Some("black"), &[])?,
        );
    }
    if !formatter.has_style("icon-name") {
        formatter.set_style(
            "icon-name",
            OutputFormatterStyle::new(Some("bright-magenta"), Some("black"), &[])?,
        );
    }

    // explode(':', $icon.':')
    let icon = format!("{icon}:");
    let mut parts = icon.split(':');
    let prefix = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();
    let padding = if padding { " " } else { "" };

    Ok(format!(
        "<icon-prefix>{padding}{prefix}:</><icon-name>{name}{padding}</>"
    ))
}

impl SearchIconCommand {
    /// `new SearchIconCommand($iconify)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(iconify: Box<dyn IconifyInterface>) -> Result<Command> {
        Command::with_handler(Self { iconify }, None)
    }

    /// `findIconSets($query)`: prefix => icon set (with its `prefix`), in
    /// the API's order.
    fn find_icon_sets(&self, query: &str) -> Result<Vec<(String, Value)>> {
        let mut icon_sets = Vec::new();
        let query = query.to_lowercase();
        let sets = self
            .iconify
            .get_icon_sets()
            .map_err(|e| console_error(&e))?;
        for (prefix, icon_set) in sets.iter() {
            let prefix = text(&prefix.to_value());
            if !prefix.contains(&query)
                && !text_at(icon_set, &["name"], "")
                    .to_lowercase()
                    .contains(&query)
            {
                continue;
            }
            // [...$iconSet, 'prefix' => $prefix]
            let mut icon_set = match icon_set {
                Value::Array(icon_set) => icon_set.clone(),
                _ => PhpArray::new(),
            };
            icon_set.insert("prefix", Value::from(prefix.as_str()));
            icon_sets.push((prefix, Value::Array(icon_set)));
        }

        Ok(icon_sets)
    }

    /// `renderIconTable($io, $prefix, $name, $icons)`.
    fn render_icon_table(io: &mut SymfonyStyle<'_>, name: &str, icons: &[String]) -> Result<()> {
        let icons: Vec<String> = icons
            .iter()
            .map(|icon| icon.replace(name, &format!("<fg=bright-blue>{name}</>")))
            .collect();
        let mut table = Table::new(io);
        table.set_style("symfony-style-guide")?;
        table.set_column_widths(&[(0, 40), (1, 40)]);
        table.add_rows(
            icons
                .chunks(2)
                .map(|pair| Row::cells(pair.iter().map(String::as_str)))
                .collect(),
        );
        table.render()
    }

    /// `renderIconSetTable($io, $iconSets)`.
    fn render_icon_set_table(
        io: &mut SymfonyStyle<'_>,
        icon_sets: &[(String, Value)],
    ) -> Result<()> {
        let mut results = Vec::new();
        for (prefix, icon_set) in icon_sets {
            let total = TableCell::with_options(
                text_at(icon_set, &["total"], ""),
                &[(
                    "style",
                    CellOption::Style(TableCellStyle::new(&[("align", Some("right"))])?),
                )],
            )?;
            let sample = text_at(icon_set, &["samples", "0"], "");
            let cells: Vec<Cell> = vec![
                text_at(icon_set, &["name"], prefix).into(),
                total.into(),
                text_at(icon_set, &["license", "title"], "").into(),
                text_at(icon_set, &["prefix"], "").into(),
                format_icon(io, &format!("{prefix}:{sample}"), false)?.into(),
            ];
            results.push(Row::cells(cells));
        }
        io.table(
            ["Icon set", "Icons", "License", "Prefix", "Example"]
                .into_iter()
                .map(Cell::from)
                .collect(),
            results,
        )
    }
}

impl CommandHandler for SearchIconCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:icons:search",
            Some("Search icons and icon sets from ux.symfony.com"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "prefix",
                Some(REQUIRED),
                "Prefix or name of the icon set (ex: bootstrap, fa, tabler)",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_argument(
                "name",
                Some(OPTIONAL),
                "Name of the icon (leave empty to search for sets)",
                Value::Null,
                SuggestedValues::None,
            )?;
        command.set_help(include_str!("search_icon_command_help.txt"));
        Ok(())
    }

    fn interact(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        if input.get_argument("prefix")?.is_null() {
            let prefix = {
                let mut io = SymfonyStyle::new(input, output)?;
                io.ask(
                    "Prefix or name of the icon set (ex: bootstrap, fa, tabler)",
                    None,
                    None,
                )?
            };
            if prefix.is_truthy() {
                input.set_argument("prefix", prefix)?;
            }
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut prefix = text(&input.get_argument("prefix")?);
        let name = input.get_argument("name")?;
        let mut io = SymfonyStyle::new(input, output)?;

        let icon_sets = self.find_icon_sets(&prefix)?;

        let Value::String(name) = name else {
            Self::render_icon_set_table(&mut io, &icon_sets)?;
            if let [(_, icon_set)] = icon_sets.as_slice() {
                let search_term = "arrow";
                io.writeln_all(
                    &[format!(
                        "Search <comment>\"{search_term}\"</comment> in <comment>{}</comment> icons:",
                        text_at(icon_set, &["name"], "")
                    )],
                    OUTPUT_NORMAL,
                )?;
                io.new_line(1)?;
                io.writeln_all(
                    &[format!(
                        " php bin/console <comment>ux:icons:search {} {search_term}</comment>",
                        text_at(icon_set, &["prefix"], "")
                    )],
                    OUTPUT_NORMAL,
                )?;
                io.new_line(1)?;
            }

            return Ok(SUCCESS);
        };
        let name = name.to_string_lossy().into_owned();

        let Some((_, first)) = icon_sets.first() else {
            io.error(&[&format!("No icon sets found for prefix \"{prefix}\".")])?;

            return Ok(INVALID);
        };
        let mut icon_set = first.clone();

        if 1 < icon_sets.len() && prefix != text_at(&icon_set, &["prefix"], "") {
            let choices: Vec<(String, String)> = icon_sets
                .iter()
                .map(|(p, set)| (p.clone(), text_at(set, &["name"], "")))
                .collect();
            let choice = io.choice(
                "Select an icon set",
                PhpArray::list(choices.iter().map(|(_, n)| Value::from(n.as_str()))),
                Value::Null,
                false,
            )?;
            // array_search($choice, $choices, true)
            let found = match &choice {
                Value::String(choice) => {
                    let choice = choice.to_string_lossy();
                    choices.iter().find(|(_, n)| *n == choice)
                }
                _ => None,
            };
            let Some((chosen, _)) = found.filter(|_| choice.is_truthy()) else {
                io.error(&["No icon set selected."])?;

                return Ok(INVALID);
            };
            prefix.clone_from(chosen);
            if let Some((_, set)) = icon_sets.iter().find(|(p, _)| *p == prefix) {
                icon_set = set.clone();
            }
        }

        io.write_all(
            &[format!(
                "Searching <comment>{}</comment> icons \"<comment>{name}</comment>\"...",
                text_at(&icon_set, &["name"], "")
            )],
            false,
            OUTPUT_NORMAL,
        )?;
        let results = match self.iconify.search_icons(&prefix, &name) {
            Ok(results) => results,
            Err(e) => {
                io.write_all(&[" <fg=bright-red;options=bold>✗</>"], false, OUTPUT_NORMAL)?;
                io.error(&["An error occurred while searching for icons."])?;
                if io.output().is_verbose() {
                    io.writeln_all(&[e.message()], OUTPUT_NORMAL)?;
                }

                return Ok(FAILURE);
            }
        };
        io.new_line(1)?;

        let mut icons: Vec<String> = match results.get(&Key::from("icons")) {
            Some(Value::Array(icons)) => icons.values().map(text).collect(),
            _ => Vec::new(),
        };
        icons.sort();
        let icon_pages: Vec<&[String]> = icons.chunks(24).collect();
        let nb_pages = icon_pages.len();

        io.writeln_all(
            &[format!("Found <info>{}</info> icons.", icons.len())],
            OUTPUT_NORMAL,
        )?;
        for (page, icon_page) in icon_pages.iter().enumerate() {
            Self::render_icon_table(&mut io, &name, icon_page)?;
            if page + 1 == nb_pages {
                break;
            }
            if !io.confirm(
                &format!(
                    "Page <comment>{}</comment>/<comment>{nb_pages}</comment>. Continue?",
                    page + 1
                ),
                true,
            )? {
                break;
            }
            Cursor::new(io.output(), None)
                .move_up(5)?
                .clear_line_after()?;
        }
        io.new_line(1)?;
        io.writeln_all(
            &[format!(
                "See all the <comment>{prefix}</comment> icons on: https://ux.symfony.com/icons?set={prefix}"
            )],
            OUTPUT_NORMAL,
        )?;
        io.new_line(1)?;

        Ok(SUCCESS)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if !input.must_suggest_argument_values_for("prefix") {
            return Ok(());
        }

        let sets = self
            .iconify
            .get_icon_sets()
            .map_err(|e| ConsoleError::Other {
                class: e.class().to_owned(),
                message: e.message().to_owned(),
            })?;
        let mut prefixes: Vec<String> = sets.keys().map(|k| text(&k.to_value())).collect();
        let argument = input.input().get_argument("prefix")?;
        if argument.is_truthy() {
            let argument = text(&argument);
            prefixes.retain(|prefix| prefix.contains(&argument));
        }

        let values: Vec<Value> = prefixes.iter().map(|p| Value::from(p.as_str())).collect();
        suggestions.suggest_values(&values);
        Ok(())
    }
}
