//! Port of `Symfony\UX\Translator\Command\WarmCacheCommand` (internal):
//! `ux:translator:warm-cache`, which dumps the JS and TS translation
//! files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/Command/WarmCacheCommand.php

use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};

use crate::cache_warmer::translations_cache_warmer::WarmUp;

/// `WarmCacheCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Translator\\Command\\WarmCacheCommand";

/// `final class WarmCacheCommand extends Command`.
pub struct WarmCacheCommand {
    /// `$cacheWarmer`.
    cache_warmer: Box<dyn WarmUp>,
    /// `$cacheDir`.
    cache_dir: String,
}

impl WarmCacheCommand {
    /// `new WarmCacheCommand($cacheWarmer, $cacheDir)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(cache_warmer: Box<dyn WarmUp>, cache_dir: String) -> Result<Command> {
        Command::with_handler(
            Self {
                cache_warmer,
                cache_dir,
            },
            None,
        )
    }
}

impl CommandHandler for WarmCacheCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:translator:warm-cache",
            Some("Warm the translations cache (dump JS/TS translation files)"),
            &[],
            false,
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
        io.comment(&["Warming the translations cache..."])?;

        self.cache_warmer
            .warm_up(&self.cache_dir, None)
            .map_err(|e| ConsoleError::Other {
                class: e.class,
                message: e.message,
            })?;

        io.success(&["Translations cache warmed."])?;

        Ok(SUCCESS)
    }
}
