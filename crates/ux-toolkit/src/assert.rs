//! `Assert`: the name and path checks of kits, recipes and components.
//!
//! Upstream: symfony/ux-toolkit src/Assert.php

use php_pcre::Pcre;
use symfony_filesystem::Path;

use crate::exception::{Error, Result};
use crate::installer::InstallationDirectories;
use crate::regex;

/// C0 and C1 controls, DEL, and the Unicode controls that change the
/// direction of the text.
const CONTROL_CHARACTERS: &str = "/[\\x00-\\x1F\\x7F]|\\xC2[\\x80-\\x9F]|\\xD8\\x9C|\\xE2\\x80[\\x8E\\x8F\\xAA-\\xAE]|\\xE2\\x81[\\xA6-\\xA9]/";

/// `preg_match($pattern, $subject) === 1`.
fn matches(pattern: &[u8], subject: &str) -> bool {
    Pcre::new(pattern)
        .ok()
        .and_then(|re| re.is_match(subject.as_bytes()).ok())
        .unwrap_or(false)
}

/// Fails with `message` when `subject` does not match `pattern`.
fn check(pattern: &[u8], subject: &str, message: impl FnOnce() -> String) -> Result<()> {
    if matches(pattern, subject) {
        Ok(())
    } else {
        Err(Error::invalid_argument(message()))
    }
}

/// `showControlCharacters($value)`: each character that `pattern` matches
/// as an escape sequence.
pub(crate) fn show_control_characters(pattern: &str, value: &str) -> String {
    regex::replace_callback(pattern, value, |found| {
        let code_point = found.get(0).chars().next().map_or(0, u32::from);
        if code_point < 0x100 {
            format!("\\x{code_point:02X}")
        } else {
            format!("\\u{{{code_point:04X}}}")
        }
    })
}

/// `final class Assert`.
#[derive(Debug, Clone, Copy)]
pub struct Assert;

impl Assert {
    /// Asserts that the kit name is valid (ex: "Shadcn", "Tailwind",
    /// "Bootstrap", etc.).
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the kit name is invalid.
    pub fn kit_name(name: &str) -> Result<()> {
        check(
            b"/^[a-zA-Z0-9](?:[a-zA-Z0-9-_ ]{0,61}[a-zA-Z0-9])?$/",
            name,
            || format!("Invalid kit name \"{name}\"."),
        )
    }

    /// Asserts that the component name is valid (ex: "Button", "Input",
    /// "Card", "Card:Header", etc.).
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the component name is invalid.
    pub fn component_name(name: &str) -> Result<()> {
        check(
            b"/^[A-Z][a-zA-Z0-9]*(?::[A-Z][a-zA-Z0-9]*)*$/",
            name,
            || format!("Invalid component name \"{name}\"."),
        )
    }

    /// Asserts that the PHP package name is valid (ex: "twig/html-extra",
    /// "symfony/framework-bundle", etc.).
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the PHP package name is invalid.
    pub fn php_package_name(name: &str) -> Result<()> {
        // Taken from https://github.com/composer/composer/blob/main/res/composer-schema.json
        check(
            b"/^[a-z0-9]([_.-]?[a-z0-9]+)*\\/[a-z0-9](([_.]|-{1,2})?[a-z0-9]+)*$/",
            name,
            || format!("Invalid PHP package name \"{name}\"."),
        )
    }

    /// Asserts that the NPM package name is valid (ex: "react",
    /// "@hotwired/stimulus", etc.).
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the NPM package name is invalid.
    pub fn npm_package_name(name: &str) -> Result<()> {
        // Taken from https://github.com/dword-design/package-name-regex/blob/master/src/index.ts
        check(
            b"/^(@[a-z0-9~][a-z0-9-._~]*\\/)?[a-z0-9~][a-z0-9-._~]*$/D",
            name,
            || format!("Invalid NPM package name \"{name}\"."),
        )
    }

    /// Asserts that a component prop name is valid (a camelCase Twig
    /// variable, ex: "id", "openOnLoad").
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the prop name is invalid.
    pub fn prop_name(name: &str) -> Result<()> {
        check(b"/^[a-z][a-zA-Z0-9]*$/", name, || {
            format!("Invalid prop name \"{name}\".")
        })
    }

    /// Asserts that a component block name is valid (a Twig block name,
    /// ex: "content", "icon").
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the block name is invalid.
    pub fn block_name(name: &str) -> Result<()> {
        check(b"/^[a-zA-Z_][a-zA-Z0-9_]*$/", name, || {
            format!("Invalid block name \"{name}\".")
        })
    }

    /// Asserts that a version constraint is valid for Composer and NPM
    /// (ex: "^1.0", ">=1.2 <2.0", "^1.0 || ^2.0", "dev-main", "latest",
    /// etc.).
    ///
    /// Operators are only accepted at the start of a constraint, parts are
    /// separated by a single space, a comma or "|" / "||", so the
    /// constraint cannot hold an option, a shell metacharacter, a control
    /// character or a console markup tag.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the constraint version is invalid.
    pub fn constraint_version(version: &str) -> Result<()> {
        const PART: &str = "(?:(?:[<>]=?|!=|[=^~]) ?)?[A-Za-z0-9*][A-Za-z0-9.*+@_-]*";

        check(
            format!("/^{PART}(?:(?: ?\\|\\|? ?| ?, ?| - | ){PART})*$/D").as_bytes(),
            version,
            || format!("Invalid constraint version \"{version}\"."),
        )
    }

    /// Asserts that the Importmap package name is valid (ex: "react",
    /// "@hotwired/stimulus", "bootstrap/dist/css/bootstrap.min.css", etc.).
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the Importmap package name is
    /// invalid.
    pub fn importmap_package_name(name: &str) -> Result<()> {
        check(
            b"/^(@[a-z0-9~][a-z0-9-._~]*\\/)?[a-z0-9~][a-z0-9-._~]*(\\/[A-Za-z0-9_~-][A-Za-z0-9._~-]*)*$/D",
            name,
            || format!("Invalid importmap package name \"{name}\"."),
        )
    }

    /// Asserts that a relative path does not escape its target directory
    /// through a ".." segment.
    ///
    /// This rejects any path containing a ".." segment (using either "/"
    /// or "\" as separator), which would let a crafted recipe read from or
    /// write to a location outside its directory.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the path escapes its target
    /// directory.
    pub fn path_does_not_escape_directory(path: &str) -> Result<()> {
        if path.split(['/', '\\']).any(|segment| segment == "..") {
            return Err(Error::invalid_argument(format!(
                "The path \"{path}\" must not escape its target directory."
            )));
        }
        Ok(())
    }

    /// Asserts that a relative path is not in a ".git" directory, whose
    /// configuration can make Git run commands.
    ///
    /// Like Git, this also refuses the other names that some filesystems
    /// give to this directory.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the path is reserved by Git.
    pub fn path_is_not_reserved_by_git(path: &str) -> Result<()> {
        for segment in path.split(['/', '\\']) {
            // HFS+ ignores these code points, NTFS ignores trailing dots and spaces and accepts "GIT~1" and alternate data streams
            let segment = regex::replace(
                "/[\\x{200C}-\\x{200F}\\x{202A}-\\x{202E}\\x{206A}-\\x{206F}\\x{FEFF}]/u",
                "",
                segment,
            );

            if regex::is_match("/^(?:\\.git|git~\\d+)[. ]*(?::.*)?$/Di", &segment) {
                return Err(Error::invalid_argument(format!(
                    "The path \"{path}\" is reserved by Git."
                )));
            }
        }
        Ok(())
    }

    /// Asserts that the "copy-files" entries of a kit or recipe manifest
    /// are valid: relative paths that do not escape their directory, with
    /// only known placeholders in the destinations, which are not reserved
    /// by Git.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if an entry is invalid.
    pub fn copy_files(copy_files: &[(String, String)]) -> Result<()> {
        for (source, destination) in copy_files {
            Self::path_has_no_control_characters(source)?;
            Self::path_has_no_control_characters(destination)?;

            if !Path::is_relative(source.as_bytes()) {
                return Err(Error::invalid_argument(format!(
                    "Copy file source \"{source}\" must be a relative path."
                )));
            }
            if !Path::is_relative(destination.as_bytes()) {
                return Err(Error::invalid_argument(format!(
                    "Copy file destination \"{destination}\" must be a relative path."
                )));
            }

            Self::path_does_not_escape_directory(source)?;
            Self::path_has_no_glob_characters(source)?;
            Self::path_does_not_escape_directory(destination)?;
            Self::path_is_not_reserved_by_git(destination)?;
            InstallationDirectories::assert_known_placeholders(destination)?;
        }
        Ok(())
    }

    /// Asserts that a relative path does not contain glob characters, so
    /// that it is always read literally.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the path contains a glob
    /// character.
    pub fn path_has_no_glob_characters(path: &str) -> Result<()> {
        if path.contains(['*', '?', '[', ']', '{', '}']) {
            return Err(Error::invalid_argument(format!(
                "The path \"{path}\" must not contain glob characters."
            )));
        }
        Ok(())
    }

    /// Asserts that a path of a kit does not contain control characters,
    /// since the path is printed in the terminal.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the path contains a control
    /// character.
    pub fn path_has_no_control_characters(path: &str) -> Result<()> {
        if regex::is_match(CONTROL_CHARACTERS, path) {
            return Err(Error::invalid_argument(format!(
                "The path \"{}\" must not contain control characters.",
                show_control_characters(CONTROL_CHARACTERS, path)
            )));
        }
        Ok(())
    }

    /// Asserts that a recipe name does not contain control characters,
    /// since the name is printed in the terminal.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` if the recipe name contains a control
    /// character.
    pub fn recipe_name(name: &str) -> Result<()> {
        if regex::is_match(CONTROL_CHARACTERS, name) {
            return Err(Error::invalid_argument(format!(
                "Invalid recipe name \"{}\".",
                show_control_characters(CONTROL_CHARACTERS, name)
            )));
        }
        Ok(())
    }

    /// `commonMarkAvailable()`: league/commonmark is linked into this
    /// crate, so `class_exists(Environment::class)` is always true.
    ///
    /// # Errors
    ///
    /// Never; PHP's `\RuntimeException` is for an install without
    /// league/commonmark.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "PHP's method throws when league/commonmark is missing"
    )]
    pub const fn common_mark_available() -> Result<()> {
        Ok(())
    }
}
