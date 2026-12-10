//! Port of `Symfony\UX\Icons\Command\WarmCacheCommand` (internal):
//! `ux:icons:warm-cache`, which fetches the icons the application uses
//! into the cache.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-icons src/Command/WarmCacheCommand.php

use std::cell::RefCell;

use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::input::Input;
use symfony_console::output::output::{OUTPUT_NORMAL, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};

use crate::icon_cache_warmer::WarmIcons;

/// `WarmCacheCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Icons\\Command\\WarmCacheCommand";

/// `final class WarmCacheCommand extends Command`.
pub struct WarmCacheCommand {
    /// `$warmer`.
    warmer: Box<dyn WarmIcons>,
}

impl WarmCacheCommand {
    /// `new WarmCacheCommand($warmer)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(warmer: Box<dyn WarmIcons>) -> Result<Command> {
        Command::with_handler(Self { warmer }, None)
    }
}

impl CommandHandler for WarmCacheCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:icons:warm-cache",
            Some("Warm the icon cache"),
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
        io.comment(&["Warming the icon cache..."])?;

        // Both callbacks write to the style; a write error is kept until
        // the warmer returns.
        let io = RefCell::new(io);
        let written = RefCell::new(Ok(()));
        let writeln = |message: String| {
            let mut io = io.borrow_mut();
            if io.output().is_verbose() {
                let result = io.writeln_all(&[message], OUTPUT_NORMAL);
                if result.is_err() && written.borrow().is_ok() {
                    *written.borrow_mut() = result;
                }
            }
        };
        let warmed = self.warmer.warm(
            &mut |name, _| writeln(format!(" Warmed icon <comment>{name}</comment>.")),
            &mut |name, _| {
                writeln(format!(
                    " Failed to warm (potential) icon <error>{name}</error>."
                ));
            },
        );
        written.into_inner()?;
        warmed.map_err(|e| ConsoleError::Other {
            class: e.class().to_owned(),
            message: e.message().to_owned(),
        })?;
        let mut io = io.into_inner();

        io.success(&["Icon cache warmed."])?;

        Ok(SUCCESS)
    }
}
