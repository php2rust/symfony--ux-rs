//! Port of `Symfony\UX\Icons\Command\LockIconsCommand` (internal):
//! `ux:icons:lock`, which imports the icons the project uses (the finder's
//! and the aliases') from iconify.design into the local icon directory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/Command/LockIconsCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the local registry is a service the command shares (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_console::Result as ConsoleResult;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::{OUTPUT_NORMAL, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;

use super::import_icon_command::{console_error, filesystem_error, metadata_text};
use crate::exception::Error;
use crate::icon::Icon;
use crate::icon_finder_interface::IconFinderInterface;
use crate::iconify::IconifyInterface;
use crate::registry::local_svg_icon_registry::LocalSvgIconRegistry;

/// `LockIconsCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Command\\LockIconsCommand";

/// `final class LockIconsCommand extends Command`.
pub struct LockIconsCommand {
    /// `$iconify`.
    iconify: Box<dyn IconifyInterface>,
    /// `$registry`.
    registry: Arc<LocalSvgIconRegistry>,
    /// `$iconFinder`.
    icon_finder: Box<dyn IconFinderInterface>,
    /// `$iconAliases`: alias => icon name.
    icon_aliases: PhpArray,
    /// `$iconSetAliases`: alias => icon set prefix.
    icon_set_aliases: PhpArray,
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl LockIconsCommand {
    /// `new LockIconsCommand($iconify, $registry, $iconFinder,
    /// $iconAliases, $iconSetAliases)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(
        iconify: Box<dyn IconifyInterface>,
        registry: Arc<LocalSvgIconRegistry>,
        icon_finder: Box<dyn IconFinderInterface>,
        icon_aliases: PhpArray,
        icon_set_aliases: PhpArray,
    ) -> ConsoleResult<Command> {
        Command::with_handler(
            Self {
                iconify,
                registry,
                icon_finder,
                icon_aliases,
                icon_set_aliases,
            },
            None,
        )
    }
}

impl LockIconsCommand {
    /// `$this->iconSetAliases[$prefix] ?? $prefix`.
    fn prefix(&self, prefix: &str) -> String {
        self.icon_set_aliases
            .get(&Key::from(prefix))
            .filter(|p| !p.is_null())
            .map_or_else(|| prefix.to_owned(), text)
    }

    /// Whether the icon directory has the icon already.
    fn is_imported(&self, prefix: &str, name: &str) -> ConsoleResult<bool> {
        self.registry
            .has(&format!("{prefix}:{name}"))
            .map_err(|e| console_error(&e))
    }

    /// `prefetch($icons, $force)`.
    fn prefetch(&self, icons: &[String], force: bool) -> ConsoleResult<()> {
        for icon in icons {
            let parts: Vec<&str> = icon.split(':').collect();
            let [prefix, name] = parts[..] else {
                continue;
            };

            let prefix = self.prefix(prefix);
            if !force && self.is_imported(&prefix, name)? {
                continue;
            }

            self.iconify
                .prefetch_icon(&prefix, name)
                .map_err(|e| console_error(&e))?;
        }

        Ok(())
    }
}

impl CommandHandler for LockIconsCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:icons:lock",
            Some("Scan project and import icon(s) from iconify.design"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> ConsoleResult<()> {
        command.add_option(
            "force",
            Shortcut::None,
            Some(VALUE_NONE),
            "Force re-import of all found icons",
            Value::Null,
            SuggestedValues::None,
        )?;
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> ConsoleResult<i64> {
        let force = input.get_option("force")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;
        let mut count = 0;

        io.comment(&["Scanning project for icons..."])?;
        let finder_icons = self
            .icon_finder
            .icons()
            .collect::<Result<Vec<String>, Error>>();

        if !self.icon_aliases.is_empty() {
            io.comment(&["Adding icons aliases..."])?;
        }

        let finder_icons = finder_icons.map_err(|e| console_error(&e))?;
        let icons: Vec<String> = self
            .icon_aliases
            .values()
            .map(text)
            .chain(finder_icons)
            // A finder can return any string, while a name becomes a path in the icon directory
            .filter(|icon| Icon::is_valid_name(icon))
            .collect();
        self.prefetch(&icons, force)?;

        for icon in icons {
            let parts: Vec<&str> = icon.split(':').collect();
            let [prefix, name] = parts[..] else {
                continue;
            };

            let prefix = self.prefix(prefix);

            if !force && self.is_imported(&prefix, name)? {
                // icon already imported
                continue;
            }

            if !self
                .iconify
                .has_icon_set(&prefix)
                .map_err(|e| console_error(&e))?
            {
                // not an icon set? example: "og:twitter"
                if io.output().is_very_verbose() {
                    io.writeln_all(
                        &[format!(
                            " <fg=bright-yellow;options=bold>✗</> IconSet Not Found: <fg=bright-white;bg=black>{prefix}:{name}</>."
                        )],
                        OUTPUT_NORMAL,
                    )?;
                }
                continue;
            }

            let icon_svg = match self.iconify.fetch_icon(&prefix, name) {
                Ok(icon) => icon.to_html(),
                Err(Error::IconNotFound(_)) => {
                    // icon not found on iconify
                    if io.output().is_verbose() {
                        io.writeln_all(
                            &[format!(
                                " <fg=bright-red;options=bold>✗</> Icon Not Found: <fg=bright-white;bg=black>{prefix}:{name}</>."
                            )],
                            OUTPUT_NORMAL,
                        )?;
                    }
                    continue;
                }
                Err(e) => return Err(console_error(&e)),
            };

            self.registry
                .add(&format!("{prefix}/{name}"), &icon_svg)
                .map_err(|e| filesystem_error(&e))?;

            let metadata = self
                .iconify
                .metadata_for(&prefix)
                .map_err(|e| console_error(&e))?;
            let url = match metadata_text(&metadata, &["license", "url"]) {
                url if url.is_empty() => "#".to_owned(),
                url => url,
            };
            count += 1;

            io.writeln_all(
                &[format!(
                    " <fg=bright-green;options=bold>✓</> Imported <fg=bright-white;bg=black>{prefix}:</><fg=bright-magenta;bg=black;options>{name}</> (License: <href={url}>{}</>). Render with: <comment>{{{{ ux_icon('{icon}') }}}}</comment>",
                    metadata_text(&metadata, &["license", "title"]),
                )],
                OUTPUT_NORMAL,
            )?;
        }

        io.success(&[&format!("Imported {count} icons.")])?;

        Ok(SUCCESS)
    }
}
