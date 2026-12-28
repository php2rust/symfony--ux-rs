//! Port of `Symfony\UX\Css\Tests\Golden\PandaExpectations`.
//!
//! Upstream loads the expectations as PHP code; this port reads the string
//! literals of the same file, one or two in each line.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaExpectations.php

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// `PandaExpectations`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PandaExpectations {
    /// `$passing`.
    pub passing: BTreeSet<String>,
    /// `$skipped`: reasons, indexed by case id.
    pub skipped: BTreeMap<String, String>,
}

/// The PHP string literal that `text` starts with, and the text after it.
fn literal(text: &str) -> Option<(String, &str)> {
    let mut chars = text.strip_prefix('\'')?.char_indices();
    let mut value = String::new();
    loop {
        match chars.next()? {
            (_, '\\') => value.push(chars.next()?.1),
            (index, '\'') => return Some((value, &text[index + 2..])),
            (_, c) => value.push(c),
        }
    }
}

/// `var_export($text, true)`.
fn export(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

impl PandaExpectations {
    /// `load()`.
    pub fn load(file: &Path) -> Self {
        let mut expectations = Self::default();
        for line in fs::read_to_string(file).unwrap().lines() {
            let Some((id, rest)) = line.strip_prefix("        ").and_then(literal) else {
                continue;
            };
            if let Some((reason, _)) = rest.strip_prefix(" => ").and_then(literal) {
                expectations.skipped.insert(id, reason);
            } else {
                expectations.passing.insert(id);
            }
        }
        expectations
    }

    /// `mustPass()`.
    pub fn must_pass(&self, id: &str) -> bool {
        self.passing.contains(id)
    }

    /// `skipReason()`.
    pub fn skip_reason(&self, id: &str) -> Option<&str> {
        self.skipped.get(id).map(String::as_str)
    }

    /// `dump()`.
    pub fn dump(&self, file: &Path) {
        let mut code = "<?php\n\n/*\n * This file is part of the Symfony package.\n *\n * (c) Fabien Potencier <fabien@symfony.com>\n *\n * For the full copyright and license information, please view the LICENSE\n * file that was distributed with this source code.\n */\n\nreturn [\n    'passing' => [\n".to_owned();
        for id in &self.passing {
            writeln!(code, "        {},", export(id)).unwrap();
        }
        code += "    ],\n    'skipped' => [\n";
        for (id, reason) in &self.skipped {
            writeln!(code, "        {} => {},", export(id), export(reason)).unwrap();
        }
        code += "    ],\n];\n";
        fs::write(file, code).unwrap();
    }
}
