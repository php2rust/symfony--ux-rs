//! Port of `Symfony\UX\Native\Command\BuildConfigurationsCommand`:
//! `ux:native:build-configs`, which writes the configuration files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-native src/Command/BuildConfigurationsCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the configuration builder is a shared service, as PHP shares objects"
)]

use std::sync::Arc;

use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};

use crate::configuration_builder::ConfigurationBuilder;

/// `BuildConfigurationsCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Native\\Command\\BuildConfigurationsCommand";

/// The command's name (`#[AsCommand]`).
pub const NAME: &str = "ux:native:build-configs";

/// The command's description (`#[AsCommand]`).
pub const DESCRIPTION: &str = "Build Hotwire Native configuration files (iOS, Android)";

/// `final class BuildConfigurationsCommand extends Command`.
#[derive(Debug)]
pub struct BuildConfigurationsCommand {
    configuration_builder: Arc<ConfigurationBuilder>,
}

impl BuildConfigurationsCommand {
    /// `new BuildConfigurationsCommand($configurationBuilder)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(configuration_builder: Arc<ConfigurationBuilder>) -> Result<Command> {
        Command::with_handler(
            Self {
                configuration_builder,
            },
            None,
        )
    }
}

impl CommandHandler for BuildConfigurationsCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            NAME,
            Some(DESCRIPTION),
            &[],
            false,
            None,
            &[],
        ))
    }

    /// `execute($input, $output)`.
    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut io = SymfonyStyle::new(input, output)?;
        io.comment(&["Building UX Native configuration files..."])?;

        self.configuration_builder
            .build()
            .map_err(|e| ConsoleError::Other {
                class: e.class,
                message: e.message,
            })?;
        io.success(&["UX Native configuration files built successfully."])?;

        Ok(SUCCESS)
    }
}
