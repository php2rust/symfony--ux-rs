//! `Symfony\UX\Toolkit\Command`: the console commands.
//!
//! Upstream: none

pub mod create_kit_command;
pub mod debug_kit_command;
pub mod install_command;
pub mod lint_kit_command;

use std::env;

pub use create_kit_command::CreateKitCommand;
pub use debug_kit_command::DebugKitCommand;
pub use install_command::InstallCommand;
pub use lint_kit_command::{KitLinterFactory, LintKitCommand};
use php_value::Value;
use symfony_console::ConsoleError;
use symfony_filesystem::Path;

use crate::exception::Error;

/// The package's error, thrown out of a command.
pub(crate) fn console_error(e: &Error) -> ConsoleError {
    ConsoleError::Other {
        class: e.class().name().to_owned(),
        message: e.message().to_owned(),
    }
}

/// `(string) $value`.
pub(crate) fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `Path::makeAbsolute($path, getcwd())`.
pub(crate) fn absolute_path(path: &str) -> String {
    let cwd = env::current_dir().unwrap_or_default();
    Path::make_absolute(path.as_bytes(), cwd.to_string_lossy().as_bytes()).map_or_else(
        |_| path.to_owned(),
        |path| String::from_utf8_lossy(&path).into_owned(),
    )
}
