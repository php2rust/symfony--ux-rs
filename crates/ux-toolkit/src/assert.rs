//! `Assert`: the name and path checks of kits, recipes and components.
//!
//! Upstream: symfony/ux-toolkit src/Assert.php

use php_pcre::Pcre;

use crate::exception::{Error, Result};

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
            b"/^(@[a-z0-9-~][a-z0-9-._~]*\\/)?[a-z0-9-~][a-z0-9-._~]*$/",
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
