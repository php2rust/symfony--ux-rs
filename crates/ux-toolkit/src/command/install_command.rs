//! `InstallCommand`: `ux:install`, which installs a UX Toolkit recipe in
//! the project.
//!
//! Upstream: symfony/ux-toolkit src/Command/InstallCommand.php

use std::collections::BTreeSet;
use std::{env, fmt, mem};

use php_value::{Key, PhpArray, Value, php_array};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::{Input, escapeshellarg};
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_OPTIONAL};
use symfony_console::output::output::{OUTPUT_NORMAL, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};
use symfony_filesystem::{Filesystem, Path};
use symfony_process::{ExecutableFinder, Process};

use crate::command::{console_error, text};
use crate::exception::Error;
use crate::installer::{DiffHighlighter, InstallationDirectories, Installer};
use crate::kit::Kit;
use crate::recipe::Recipe;
use crate::regex;
use crate::registry::{LocalRegistry, RegistryFactory};

/// `InstallCommand::class`.
pub const CLASS: &str = "Symfony\\UX\\Toolkit\\Command\\InstallCommand";

/// The command's help.
const HELP: &str = include_str!("install_command_help.txt");

/// `class InstallCommand extends Command`.
pub struct InstallCommand {
    registry_factory: RegistryFactory,
    filesystem: Filesystem,
    directories: InstallationDirectories,
}

impl fmt::Debug for InstallCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstallCommand").finish_non_exhaustive()
    }
}

impl InstallCommand {
    /// `new InstallCommand($registryFactory, $filesystem, $directories)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(
        registry_factory: RegistryFactory,
        filesystem: Filesystem,
        directories: InstallationDirectories,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                registry_factory,
                filesystem,
                directories,
            },
            None,
        )
    }

    fn get_kit(&self, kit_name: &str) -> Result<Kit> {
        self.registry_factory
            .get_for_kit(kit_name)
            .and_then(|registry| registry.get_kit(kit_name))
            .map_err(|e| console_error(&e))
    }
}

/// The selected kit and recipe, or the exit code when there is none.
enum Selection {
    Recipe(Box<Kit>, String),
    Exit(i64),
}

impl CommandHandler for InstallCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "ux:install",
            Some("Install a new UX Toolkit recipe in your project"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let cwd = env::current_dir().unwrap_or_default();
        command
            .add_argument(
                "recipe",
                Some(OPTIONAL),
                "The recipe name (ex: \"button\")",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "kit",
                Shortcut::One("k"),
                Some(VALUE_OPTIONAL),
                "The kit name (ex: \"shadcn\", or \"github.com/user/my-ux-toolkit-kit\")",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "destination",
                Shortcut::One("d"),
                Some(VALUE_OPTIONAL),
                "The destination directory",
                Value::from(cwd.to_string_lossy().as_ref()),
                SuggestedValues::None,
            )?
            .add_option(
                "force",
                Shortcut::One("f"),
                Some(VALUE_NONE),
                "Force the recipe installation, even if the files already exists",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(HELP);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in one piece to follow it"
    )]
    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let name = command.get_name().unwrap_or_default().to_owned();
        let interactive = input.is_interactive();
        let destination_path = text(&input.get_option("destination")?);
        let force = input.get_option("force")?.is_truthy();

        let (kit, recipe_name) = {
            let mut io = SymfonyStyle::new(input, output)?;
            match self.select(&mut io, &name)? {
                Selection::Recipe(kit, recipe_name) => {
                    io.writeln_all(
                        &[format!(
                            "Installing recipe \"<info>{}</>\" from the <info>{}</> kit...",
                            escape(&recipe_name),
                            escape(&kit.manifest.name)
                        )],
                        OUTPUT_NORMAL,
                    )?;
                    (kit, recipe_name)
                }
                Selection::Exit(code) => return Ok(code),
            }
        };
        let Some(recipe) = kit.get_recipe(&recipe_name, None) else {
            return Err(ConsoleError::Logic(format!(
                "The recipe \"{recipe_name}\" does not exist."
            )));
        };

        // `$this->io`, made in initialize().
        let mut io = SymfonyStyle::new(input, output)?;

        let mut ask_error = None;
        let report = {
            let io = &mut io;
            let ask_error = &mut ask_error;
            let filesystem = self.filesystem;
            let mut installer = Installer::new(
                filesystem,
                Box::new(
                    move |question: &str, existing_file: &str, new_contents: &[u8]| {
                        let confirmed = (|| {
                            if interactive {
                                display_diff(io, filesystem, existing_file, new_contents)?;
                            }

                            io.confirm(&escape(question), interactive)
                        })();
                        confirmed.map_err(|e| {
                            *ask_error = Some(e);
                            Error::runtime("The confirmation failed.")
                        })
                    },
                ),
                self.directories.clone(),
            );
            installer.install_recipe(&kit, recipe, &destination_path, force)
        };
        if let Some(e) = ask_error {
            return Err(e);
        }
        let report = report.map_err(|e| console_error(&e))?;

        if report.new_files.is_empty() {
            io.warning(&["The recipe has not been installed."])?;

            return Ok(SUCCESS);
        }

        io.success(&["The recipe has been installed."])?;

        io.section("Installed files")?;
        let mut installed = Vec::new();
        for file in &report.new_files {
            let path = Path::join(&[
                destination_path.as_bytes(),
                file.destination_relative_path_name.as_bytes(),
            ])
            .map_err(|e| {
                ConsoleError::Runtime(String::from_utf8_lossy(e.message()).into_owned())
            })?;
            installed.push(escape(&String::from_utf8_lossy(&path)));
        }
        io.listing(&installed.iter().map(String::as_str).collect::<Vec<_>>())?;

        let php = format_packages(&report.suggested_php_packages);
        let npm = format_packages(&report.suggested_npm_packages);
        let importmap = format_packages(&report.suggested_importmap_packages);

        if !php.is_empty() || !npm.is_empty() || !importmap.is_empty() {
            io.section("Next steps")?;
        }

        let mut step_index = 0;
        let mut step = |io: &mut SymfonyStyle<'_>, lines: &[String]| -> Result<()> {
            step_index += 1;
            for (i, line) in lines.iter().enumerate() {
                if line.is_empty() {
                    io.new_line(1)?;
                } else if i == 0 {
                    io.writeln_all(&[format!("{step_index}. {line}")], OUTPUT_NORMAL)?;
                } else {
                    io.writeln_all(&[line], OUTPUT_NORMAL)?;
                }
            }
            Ok(())
        };
        if !php.is_empty() {
            step(
                &mut io,
                &[
                    "Install suggested PHP package(s) with the command:".to_owned(),
                    String::new(),
                    format!(" $ <info>composer require {php}</>"),
                    String::new(),
                ],
            )?;
        }

        if !npm.is_empty() && !importmap.is_empty() {
            step(
                &mut io,
                &[
                    "Install suggested front-end packages with one of the following commands:"
                        .to_owned(),
                    String::new(),
                    " # with npm/pnpm/yarn".to_owned(),
                    format!(" $ <info>npm install --save {npm}</>"),
                    String::new(),
                    " # or with Importmap".to_owned(),
                    format!(" $ <info>php bin/console importmap:require {importmap}</>"),
                    String::new(),
                ],
            )?;
        } else if !npm.is_empty() {
            step(
                &mut io,
                &[
                    "Install suggested front-end package(s) with the command:".to_owned(),
                    String::new(),
                    format!(" $ <info>npm install --save {npm}</>"),
                    String::new(),
                ],
            )?;
        } else if !importmap.is_empty() {
            step(
                &mut io,
                &[
                    "Install suggested front-end package(s) with the command:".to_owned(),
                    String::new(),
                    format!(" $ <info>php bin/console importmap:require {importmap}</>"),
                    String::new(),
                ],
            )?;
        }

        Ok(SUCCESS)
    }
}

impl InstallCommand {
    /// The kit and recipe the input names or the user picks.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn select(&self, io: &mut SymfonyStyle<'_>, name: &str) -> Result<Selection> {
        let kit_name = match io.input().get_option("kit")? {
            Value::Null => None,
            value => Some(text(&value)),
        };
        let mut recipe_name = match io.input().get_argument("recipe")? {
            Value::Null => None,
            value => Some(text(&value)),
        };

        // If the kit name is not explicitly provided, we need to suggest one
        let kit = if let Some(kit_name) = kit_name {
            self.get_kit(&kit_name)?
        } else {
            let mut kits = Vec::new();
            for available_kit_name in
                LocalRegistry::get_available_kits_name().map_err(|e| console_error(&e))?
            {
                kits.push(self.get_kit(&available_kit_name)?);
            }

            let mut available_kits: Vec<usize> = Vec::new();
            if let Some(name) = &recipe_name {
                // Recipe names are stored in lower-case, so we match them case-insensitively
                // (e.g. "Alert" resolves to the "alert" recipe) and keep the canonical name.
                let mut canonical = name.clone();
                for (i, kit) in kits.iter().enumerate() {
                    if let Some(recipe) = find_recipe_ignoring_case(kit, name) {
                        available_kits.push(i);
                        canonical.clone_from(&recipe.name);
                    }
                }
                recipe_name = Some(canonical);
            } else {
                available_kits = (0..kits.len()).collect();
            }

            // If more than one kit is available, we ask the user which one to use
            if available_kits.len() > 1 {
                let mut choices = PhpArray::new();
                for (key, i) in (0_i64..).zip(&available_kits) {
                    choices.insert(Key::Int(key), Value::from(escape(&kits[*i].manifest.name)));
                }
                let question = recipe_name.as_ref().map_or_else(
                    || "Which Kit do you want to use?".to_owned(),
                    |recipe_name| {
                        format!(
                            "The recipe \"{}\" exists in multiple Kits. Which one do you want to use?",
                            escape(recipe_name)
                        )
                    },
                );
                let chosen = text(&io.choice(&question, choices, Value::Null, false)?);

                // Upstream keeps the last kit of its search loop when no name matches.
                let index = available_kits
                    .iter()
                    .copied()
                    .find(|i| escape(&kits[*i].manifest.name) == chosen)
                    .unwrap_or(kits.len() - 1);
                kits.swap_remove(index)
            } else if let [index] = available_kits[..] {
                kits.swap_remove(index)
            } else {
                let Some(recipe_name) = recipe_name else {
                    io.error(&["It seems that no official kits are available and it should not happens. Please open an issue on https://github.com/symfony/ux to report this."])?;

                    return Ok(Selection::Exit(FAILURE));
                };

                // Suggest close recipes found across all official kits.
                // ksort(): a sorted set of the names
                let mut alternative_recipes = BTreeSet::new();
                for kit in &kits {
                    for alternative_recipe in get_alternative_recipes(kit, &recipe_name) {
                        alternative_recipes.insert(alternative_recipe.name.clone());
                    }
                }

                let message =
                    format!("The recipe \"{recipe_name}\" does not exist in any official kit.");
                if alternative_recipes.is_empty() {
                    io.error(&[&message])?;
                } else {
                    let names: Vec<&str> = alternative_recipes.iter().map(String::as_str).collect();
                    io.warning(&[&format!(
                        "{message}\nPossible alternatives: \"{}\". You can install one of them with: {name} <recipe>",
                        names.join("\", \"")
                    )])?;
                }

                return Ok(Selection::Exit(FAILURE));
            }
        };

        let Some(recipe_name) = recipe_name else {
            // Ask for the recipe name if not provided
            let mut choices = PhpArray::new();
            for recipe in kit.get_recipes(None) {
                choices.insert(
                    Key::from(escape(&recipe.name)),
                    Value::from(escape(&recipe.manifest.name)),
                );
            }
            let chosen = text(&io.choice(
                "Which recipe do you want to install?",
                choices,
                Value::Null,
                false,
            )?);
            let Some(recipe) = kit
                .get_recipes(None)
                .into_iter()
                .find(|recipe| escape(&recipe.name) == chosen)
            else {
                return Err(ConsoleError::Logic(format!(
                    "The recipe \"{chosen}\" does not exist."
                )));
            };
            let recipe_name = recipe.name.clone();
            return Ok(Selection::Recipe(Box::new(kit), recipe_name));
        };

        if let Some(recipe) = find_recipe_ignoring_case(&kit, &recipe_name) {
            let recipe_name = recipe.name.clone();
            return Ok(Selection::Recipe(Box::new(kit), recipe_name));
        }

        // Suggest alternatives if recipe does not exist
        let message = format!("The recipe \"{recipe_name}\" does not exist.");

        let alternative_recipes = get_alternative_recipes(&kit, &recipe_name);

        if let [alternative] = alternative_recipes[..]
            && io.input().is_interactive()
        {
            io.warning(&[&message])?;
            if io.confirm(
                &format!(
                    "Do you want to install the recipe \"{}\" instead?",
                    escape(&alternative.name)
                ),
                true,
            )? {
                let recipe_name = alternative.name.clone();
                return Ok(Selection::Recipe(Box::new(kit), recipe_name));
            }

            return Ok(Selection::Exit(FAILURE));
        }

        if alternative_recipes.is_empty() {
            io.error(&[&message])?;
        } else {
            let names: Vec<&str> = alternative_recipes
                .iter()
                .map(|r| r.name.as_str())
                .collect();
            io.warning(&[&format!(
                "{message}\nPossible alternatives: \"{}\"",
                names.join("\", \"")
            )])?;
        }

        Ok(Selection::Exit(FAILURE))
    }
}

/// Recipe names are stored in lower-case, so we resolve them case-insensitively
/// (e.g. "Alert" resolves to the "alert" recipe).
fn find_recipe_ignoring_case<'k>(kit: &'k Kit, recipe_name: &str) -> Option<&'k Recipe> {
    kit.get_recipes(None)
        .into_iter()
        .find(|recipe| recipe.name.eq_ignore_ascii_case(recipe_name))
}

fn get_alternative_recipes<'k>(kit: &'k Kit, recipe_name: &str) -> Vec<&'k Recipe> {
    let mut alternative_recipes: Vec<&Recipe> = kit
        .get_recipes(None)
        .into_iter()
        .filter(|recipe| {
            levenshtein(recipe_name.as_bytes(), recipe.name.as_bytes(), 2, 5, 10) <= 8
                || recipe.name.contains(recipe_name)
        })
        .collect();

    alternative_recipes.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));

    alternative_recipes
}

/// `levenshtein($string1, $string2, $insertionCost, $replacementCost,
/// $deletionCost)`, on bytes as PHP's.
fn levenshtein(s1: &[u8], s2: &[u8], cost_ins: usize, cost_rep: usize, cost_del: usize) -> usize {
    if s1.is_empty() {
        return s2.len() * cost_ins;
    }
    if s2.is_empty() {
        return s1.len() * cost_del;
    }

    let mut p1: Vec<usize> = (0..=s2.len()).map(|i| i * cost_ins).collect();
    let mut p2 = vec![0; s2.len() + 1];
    for &c1 in s1 {
        p2[0] = p1[0] + cost_del;
        for (i2, &c2) in s2.iter().enumerate() {
            let mut c0 = p1[i2] + if c1 == c2 { 0 } else { cost_rep };
            let c1 = p1[i2 + 1] + cost_del;
            if c1 < c0 {
                c0 = c1;
            }
            let c2 = p2[i2] + cost_ins;
            if c2 < c0 {
                c0 = c2;
            }
            p2[i2 + 1] = c0;
        }
        mem::swap(&mut p1, &mut p2);
    }

    p1[s2.len()]
}

/// `OutputFormatter::escape($text)`.
fn escape(text: &str) -> String {
    OutputFormatter::escape(text)
}

fn display_diff(
    io: &mut SymfonyStyle<'_>,
    filesystem: Filesystem,
    existing_file: &str,
    new_contents: &[u8],
) -> Result<()> {
    let Some(git) = ExecutableFinder::new().find("git", None, &[]) else {
        return Ok(());
    };

    let filesystem_error = |e: symfony_filesystem::Error| console_error(&Error::filesystem(&e));
    let new_file = filesystem
        .tempnam(env::temp_dir().to_string_lossy().as_bytes(), b"ux_toolkit_")
        .map_err(filesystem_error)?;
    let process = filesystem
        .dump_file(&new_file, new_contents)
        .map_err(filesystem_error)
        .and_then(|()| run_diff(&git, existing_file, &String::from_utf8_lossy(&new_file)));
    filesystem.remove(&[&new_file]).map_err(filesystem_error)?;
    let process = process?;

    // "git diff --no-index" exits with 1 when the files differ, and above 1 on error
    if process.get_exit_code() != Some(1) {
        return Ok(());
    }

    let lines = DiffHighlighter.highlight(&process.get_output().map_err(process_error)?);
    io.writeln_all(&lines, OUTPUT_NORMAL)
}

fn run_diff(git: &str, existing_file: &str, new_file: &str) -> Result<Process> {
    // The repository around the files could configure Git to run commands.
    // GIT_DIR keeps Git out of any repository, since nothing can exist below a file.
    let process = Process::with(
        [
            git,
            "diff",
            "--no-index",
            "--no-ext-diff",
            "--color=never",
            "--",
            existing_file,
            new_file,
        ],
        None,
        Some(php_array!["GIT_DIR" => format!("{new_file}/.git")]),
        None,
        Some(60.0),
    )
    .map_err(process_error)?;
    process.run().map_err(process_error)?;
    Ok(process)
}

#[expect(clippy::needless_pass_by_value, reason = "given to map_err()")]
fn process_error(e: symfony_process::Error) -> ConsoleError {
    ConsoleError::Runtime(e.to_string())
}

/// `formatPackages($packages)`: each dependency's `__toString()`, quoted
/// for a shell when it needs to be.
fn format_packages<T: fmt::Display>(packages: &[(String, T)]) -> String {
    let arguments: Vec<String> = packages
        .iter()
        .map(|(_, package)| {
            let argument = package.to_string();
            if regex::is_match("/^[A-Za-z0-9_.:@\\/^~=+-]+$/D", &argument) {
                argument
            } else {
                escapeshellarg(&argument)
            }
        })
        .collect();
    escape(&arguments.join(" "))
}
