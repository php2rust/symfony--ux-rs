//! Port of `Symfony\UX\Icons\Command\ImportIconCommand` (internal):
//! `ux:icons:import`, which imports icons from iconify.design into the
//! local icon directory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/Command/ImportIconCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the local registry is a service the command shares (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_pcre::Pcre;
use php_value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::cursor::Cursor;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, REQUIRED};
use symfony_console::output::output::{OUTPUT_NORMAL, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};
use symfony_filesystem::exception::Error as FilesystemError;

use crate::exception::Error;
use crate::iconify::IconifyInterface;
use crate::registry::local_svg_icon_registry::LocalSvgIconRegistry;

/// `ImportIconCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Command\\ImportIconCommand";

/// `final class ImportIconCommand extends Command`.
pub struct ImportIconCommand {
    /// `$iconify`.
    iconify: Box<dyn IconifyInterface>,
    /// `$registry`.
    registry: Arc<LocalSvgIconRegistry>,
}

/// The package's error, thrown out of the command.
pub(crate) fn console_error(e: &Error) -> ConsoleError {
    ConsoleError::Other {
        class: e.class().to_owned(),
        message: e.message().to_owned(),
    }
}

/// A symfony/filesystem exception, thrown out of the command.
pub(crate) fn filesystem_error(e: &FilesystemError) -> ConsoleError {
    ConsoleError::Other {
        class: e.class().name().to_owned(),
        message: String::from_utf8_lossy(e.message()).into_owned(),
    }
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$array[$key1][$key2]...` as a string, `''` when absent.
pub(crate) fn metadata_text(metadata: &Value, keys: &[&str]) -> String {
    let mut value = metadata;
    for key in keys {
        let Value::Array(array) = value else {
            return String::new();
        };
        let Some(inner) = array.get(&php_value::Key::from(*key)) else {
            return String::new();
        };
        value = inner;
    }
    text(value)
}

impl ImportIconCommand {
    /// `new ImportIconCommand($iconify, $registry)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(
        iconify: Box<dyn IconifyInterface>,
        registry: Arc<LocalSvgIconRegistry>,
    ) -> Result<Command> {
        Command::with_handler(Self { iconify, registry }, None)
    }
}

impl CommandHandler for ImportIconCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:icons:import",
            Some("Import icon(s) from iconify.design"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "names",
            Some(IS_ARRAY | REQUIRED),
            "Icon name from ux.symfony.com/icons (e.g. \"mdi:home\")",
            Value::Null,
            SuggestedValues::None,
        )?;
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
        let names: Vec<String> = match input.get_argument("names")? {
            Value::Array(names) => names.values().map(text).collect(),
            other => vec![text(&other)],
        };
        let mut io = SymfonyStyle::new(input, output)?;
        let mut result = SUCCESS;
        let mut imported_icons = 0;

        let pattern = Pcre::new(b"#^([\\w-]+):([\\w-]+)$#D")
            .map_err(|e| ConsoleError::Runtime(e.to_string()))?;
        // prefix => icon names (as keys: each once, in their order)
        let mut prefix_icons: Vec<(String, Vec<String>)> = Vec::new();
        for name in &names {
            let groups = pattern
                .captures_from(name.as_bytes(), 0)
                .map_err(|e| ConsoleError::Runtime(e.to_string()))?;
            let group = |i: usize| {
                groups
                    .as_ref()
                    .and_then(|g| g.get(i).copied().flatten())
                    .map(|(start, end)| name[start..end].to_owned())
            };
            let (Some(prefix), Some(icon)) = (group(1), group(2)) else {
                io.error(&[&format!("Invalid icon name \"{name}\".")])?;
                result = FAILURE;

                continue;
            };

            let index = prefix_icons
                .iter()
                .position(|(p, _)| *p == prefix)
                .unwrap_or_else(|| {
                    prefix_icons.push((prefix, Vec::new()));
                    prefix_icons.len() - 1
                });
            let icons = &mut prefix_icons[index].1;
            if !icons.contains(&icon) {
                icons.push(icon);
            }
        }

        for (prefix, icons) in &prefix_icons {
            if !self
                .iconify
                .has_icon_set(prefix)
                .map_err(|e| console_error(&e))?
            {
                io.error(&[&format!("Icon set \"{prefix}\" not found.")])?;
                result = FAILURE;

                continue;
            }

            let metadata = self
                .iconify
                .metadata_for(prefix)
                .map_err(|e| console_error(&e))?;
            io.new_line(1)?;
            io.writeln_all(
                &[format!(
                    " Icon set: {} (License: {})",
                    metadata_text(&metadata, &["name"]),
                    metadata_text(&metadata, &["license", "title"])
                )],
                OUTPUT_NORMAL,
            )?;

            let icons: Vec<&str> = icons.iter().map(String::as_str).collect();
            for icon_names in self.iconify.chunk(prefix, &icons) {
                let icon_names = icon_names.map_err(|e| console_error(&e))?;
                for name in &icon_names {
                    io.writeln_all(&[format!("  Importing {prefix}:{name} ...")], OUTPUT_NORMAL)?;
                }
                Cursor::new(io.output(), None)
                    .move_up(i64::try_from(icon_names.len()).unwrap_or(i64::MAX))?;

                let names: Vec<&str> = icon_names.iter().map(String::as_str).collect();
                let batch_results = match self.iconify.fetch_icons(prefix, &names) {
                    Ok(batch_results) => batch_results,
                    Err(e @ Error::InvalidArgument(_)) => {
                        // At this point no exception should be thrown
                        io.error(&[e.message()])?;

                        return Ok(FAILURE);
                    }
                    Err(e) => return Err(console_error(&e)),
                };

                for name in &icon_names {
                    Cursor::new(io.output(), None).clear_line_after()?;

                    // If the icon is not found, the value will be null
                    let Some((_, icon)) = batch_results.iter().find(|(n, _)| n == name) else {
                        io.writeln_all(
                            &[format!(
                                " <fg=red;options=bold>✗</> Not Found <fg=bright-white;bg=black>{prefix}:</><fg=bright-red;bg=black>{name}</>"
                            )],
                            OUTPUT_NORMAL,
                        )?;

                        continue;
                    };

                    imported_icons += 1;
                    self.registry
                        .add(&format!("{prefix}/{name}"), &icon.to_html())
                        .map_err(|e| filesystem_error(&e))?;
                    io.writeln_all(
                        &[format!(
                            " <fg=bright-green;options=bold>✓</> Imported <fg=bright-white;bg=black>{prefix}:</><fg=bright-magenta;bg=black;options>{name}</>"
                        )],
                        OUTPUT_NORMAL,
                    )?;
                }
            }
        }

        let total_icons = names.len();
        let message = format!("Imported {imported_icons}/{total_icons} icons.");
        if imported_icons == total_icons {
            io.success(&[&message])?;
        } else if imported_icons > 0 {
            io.warning(&[&message])?;
        } else {
            io.error(&[&message])?;
            result = FAILURE;
        }

        Ok(result)
    }
}
