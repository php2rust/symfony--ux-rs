//! Port of `CleanupCommand`: `ux:upload:cleanup`.
//!
//! Upstream: symfony/ux-upload src/Command/CleanupCommand.php

use std::sync::Arc;

use php_value::{Thrown, Value};
use symfony_console::Result as ConsoleResult;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::exception::ConsoleError;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::php::intval;
use crate::storage::PrunableStorageInterface;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\Command\\CleanupCommand";

/// `CleanupCommand`.
pub struct CleanupCommand {
    storage: Arc<dyn PrunableStorageInterface>,
}

impl CleanupCommand {
    /// `new CleanupCommand($storage)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(storage: Arc<dyn PrunableStorageInterface>) -> ConsoleResult<Command> {
        Command::with_handler(Self { storage }, None)
    }
}

/// `parseAge($age)`, in seconds: `/^(\d+)([mhdw])$/`.
fn parse_age(age: &str) -> Option<i64> {
    let age = age.strip_suffix('\n').unwrap_or(age);
    let (value, unit) = age.split_at_checked(age.len().checked_sub(1)?)?;
    let seconds = match unit {
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        "w" => 604_800,
        _ => return None,
    };
    let is_number = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| intval(value.as_bytes()).saturating_mul(seconds))
}

impl CommandHandler for CleanupCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:upload:cleanup",
            Some("Clean up expired completed uploads and stale upload sessions"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> ConsoleResult<()> {
        command.add_option(
            "age",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "Minimum age of incomplete sessions to clean (e.g., 24h, 48h)",
            Value::from("24h"),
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
        let age = input
            .get_option("age")?
            .to_php_string()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let max_age = parse_age(&age).ok_or_else(|| {
            ConsoleError::Thrown(Thrown::new(
                "InvalidArgumentException",
                "Invalid age format. Use format like \"30m\", \"24h\", \"2d\", or \"1w\".",
                0,
            ))
        })?;
        self.storage
            .prune(max_age)
            .map_err(|error| ConsoleError::Thrown(error.to_thrown()))?;
        SymfonyStyle::new(input, output)?.success(&["Pruning operation completed."])?;
        Ok(SUCCESS)
    }
}
