//! `LintKitCommand`: `ux:toolkit:lint-kit`, which lints a local Kit
//! (structure, manifests, dependencies).
//!
//! Upstream: symfony/ux-toolkit src/Command/LintKitCommand.php

use std::fmt;

use php_value::Value;
use symfony_console::Result;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::{OUTPUT_NORMAL, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::command::{absolute_path, console_error, text};
use crate::kit::KitFactory;
use crate::kit::lint::{KitLinter, LintIssue, LintReport, LintSeverity};

/// `LintKitCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Toolkit\\Command\\LintKitCommand";

/// The command's help.
const HELP: &str = include_str!("lint_kit_command_help.txt");

/// Makes the command's `KitLinter` when it runs: a linter holds Twig
/// environments, which cannot move between threads as a command does.
pub type KitLinterFactory = Box<dyn Fn() -> KitLinter + Send>;

/// `class LintKitCommand extends Command`.
pub struct LintKitCommand {
    kit_factory: KitFactory,
    kit_linter: KitLinterFactory,
}

impl fmt::Debug for LintKitCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LintKitCommand").finish_non_exhaustive()
    }
}

impl LintKitCommand {
    /// `new LintKitCommand($kitFactory, $kitLinter)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(kit_factory: KitFactory, kit_linter: KitLinterFactory) -> Result<Command> {
        Command::with_handler(
            Self {
                kit_factory,
                kit_linter,
            },
            None,
        )
    }
}

impl CommandHandler for LintKitCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:toolkit:lint-kit",
            Some("Lint a local Kit (structure, manifests, dependencies)."),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "kit-path",
                Some(OPTIONAL),
                "The path to the kit to lint",
                Value::from("."),
                SuggestedValues::None,
            )?
            .add_option(
                "fail-on-warning",
                Shortcut::None,
                Some(VALUE_NONE),
                "Exit 1 when at least one warning is reported (errors always exit 1)",
                Value::Null,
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
        let fail_on_warning = input.get_option("fail-on-warning")?.is_truthy();
        let kit_path = text(&input.get_argument("kit-path")?);
        let mut io = SymfonyStyle::new(input, output)?;

        let kit_path = absolute_path(&kit_path);

        let kit = match self.kit_factory.create_kit_from_absolute_path(&kit_path) {
            Ok(kit) => kit,
            Err(e) if e.is_a("InvalidArgumentException") || e.is_a("RuntimeException") => {
                io.title(&format!("Linting kit \"{kit_path}\""))?;
                io.error(&[&format!("Unable to load kit: {}", e.message())])?;

                return Ok(1);
            }
            Err(e) => return Err(console_error(&e)),
        };

        io.title(&format!("Linting kit \"{}\"", kit.manifest.name))?;

        let report = (self.kit_linter)()
            .lint(&kit)
            .map_err(|e| console_error(&e))?;

        render_issues(&mut io, &report)?;

        let errors = report.get_error_count();
        let warnings = report.get_warning_count();

        if errors == 0 && warnings == 0 {
            io.success(&["No issues found."])?;

            return Ok(SUCCESS);
        }

        if errors > 0 {
            io.error(&[&format!("{errors} error(s), {warnings} warning(s).")])?;

            return Ok(FAILURE);
        }

        if fail_on_warning {
            io.error(&[&format!("{warnings} warning(s).")])?;

            return Ok(FAILURE);
        }

        io.warning(&[&format!("{warnings} warning(s).")])?;

        Ok(SUCCESS)
    }
}

/// `LintSeverity::$value`.
const fn severity_value(severity: LintSeverity) -> &'static str {
    match severity {
        LintSeverity::Error => "error",
        LintSeverity::Warning => "warning",
    }
}

fn render_issues(io: &mut SymfonyStyle<'_>, report: &LintReport) -> Result<()> {
    let mut issues: Vec<&LintIssue> = report.get_issues().iter().collect();
    if issues.is_empty() {
        return Ok(());
    }

    // usort() is stable since PHP 8.0.
    issues.sort_by(|a, b| {
        (
            a.recipe.as_deref().unwrap_or_default(),
            severity_value(a.severity),
            &a.category,
        )
            .cmp(&(
                b.recipe.as_deref().unwrap_or_default(),
                severity_value(b.severity),
                &b.category,
            ))
    });

    let mut by_recipe: Vec<(&str, Vec<&LintIssue>)> = Vec::new();
    for issue in issues {
        let recipe = issue.recipe.as_deref().unwrap_or("(kit)");
        if let Some((_, list)) = by_recipe.iter_mut().find(|(name, _)| *name == recipe) {
            list.push(issue);
        } else {
            by_recipe.push((recipe, vec![issue]));
        }
    }

    for (recipe_name, list) in by_recipe {
        io.section(recipe_name)?;
        for issue in list {
            let badge = if issue.severity == LintSeverity::Error {
                "❌"
            } else {
                "⚠️"
            };
            let head = issue.file.as_ref().map_or_else(
                || format!("{badge} <fg=cyan>{}</>", issue.category),
                |file| {
                    format!(
                        "{badge} <fg=cyan>{}</> <fg=gray>({file})</>",
                        issue.category
                    )
                },
            );
            io.writeln_all(&[head], OUTPUT_NORMAL)?;
            io.writeln_all(&[format!("    {}", issue.message)], OUTPUT_NORMAL)?;
            io.new_line(1)?;
        }
    }
    Ok(())
}
