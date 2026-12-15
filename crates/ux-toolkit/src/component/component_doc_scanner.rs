//! `ComponentDocScanner`: the blocks a component template renders, and
//! their `{## ... #}` documentation.
//!
//! Upstream: symfony/ux-toolkit src/Component/ComponentDocScanner.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig environments are shared (Rc), as PHP shares objects"
)]

use std::fmt;
use std::rc::Rc;

use twig::{Environment, Source, Token, TokenType};

use crate::regex;

/// A documented block: `array{name: string, description: string}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDoc {
    /// `name`.
    pub name: String,
    /// `description`.
    pub description: String,
}

/// What [`ComponentDocScanner::scan_blocks`] finds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockScan {
    /// `docs`: the blocks documented with a `{## <description> #}`
    /// comment.
    pub docs: Vec<BlockDoc>,
    /// `used`: every block rendered in the template, once each.
    pub used: Vec<String>,
}

/// `final class ComponentDocScanner`.
#[derive(Clone)]
pub struct ComponentDocScanner {
    twig: Rc<Environment>,
}

impl fmt::Debug for ComponentDocScanner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentDocScanner")
            .finish_non_exhaustive()
    }
}

impl Default for ComponentDocScanner {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ComponentDocScanner {
    /// `new ComponentDocScanner($twig)`.
    pub fn new(twig: Option<Rc<Environment>>) -> Self {
        Self {
            twig: twig.unwrap_or_default(),
        }
    }

    /// `scanBlocks($source)`: every block rendered in the template, and
    /// the subset documented with a `{## <description> #}` doc comment,
    /// extracted from a single tokenization.
    pub fn scan_blocks(&self, source: &str) -> BlockScan {
        let Ok(mut stream) = self.twig.tokenize(Source::new(source, "component")) else {
            return BlockScan::default();
        };

        let mut tokens = Vec::new();
        while !stream.is_eof() {
            match stream.next() {
                Ok(token) => tokens.push(token),
                Err(_) => break,
            }
        }

        let mut scan = BlockScan::default();
        for (i, token) in tokens.iter().enumerate() {
            let Some(name) = Self::block_name_at(&tokens, i) else {
                continue;
            };
            if !scan.used.contains(&name) {
                scan.used.push(name.clone());
            }
            if let Some(documentation) = token.documentation() {
                scan.docs.push(BlockDoc {
                    name,
                    description: normalize_whitespace(&String::from_utf8_lossy(documentation)),
                });
            }
        }
        scan
    }

    /// `splitTypeAndDescription($doc)`: splits a `## <type>
    /// <description>` doc into its type (the first token) and
    /// description.
    pub fn split_type_and_description(doc: &str) -> (String, String) {
        let parts = regex::split("/\\s+/", php_trim(doc), 2);
        let r#type = parts.first().cloned().unwrap_or_default();
        let description = normalize_whitespace(parts.get(1).map_or("", String::as_str));
        (r#type, description)
    }

    /// `blockNameAt()`: the block rendered in the statement opened by the
    /// documented token, or `None` when it renders none. Covers the
    /// `{% block x %}` tag and any `block('x')` / `block(outerBlocks.x)`
    /// call in a `{{ ... }}` print or a `{% ... %}` tag (e.g. `{% set y =
    /// block('x') %}`).
    fn block_name_at(tokens: &[Token], i: usize) -> Option<String> {
        let value = |k: usize| {
            tokens.get(k).map_or_else(String::new, |token| {
                String::from_utf8_lossy(&token.value_bytes()).into_owned()
            })
        };
        let is_name = |k: usize| {
            tokens
                .get(k)
                .is_some_and(|token| token.test(TokenType::Name))
        };

        let token = tokens.get(i)?;
        let is_block_tag = token.test(TokenType::BlockStart);
        if !is_block_tag && !token.test(TokenType::VarStart) {
            return None;
        }

        // {% block x %}
        if is_block_tag && value(i + 1) == "block" && is_name(i + 2) {
            return Some(value(i + 2));
        }

        // The first `block('x')` / `block(outerBlocks.x)` call within this statement.
        let end_type = if is_block_tag {
            TokenType::BlockEnd
        } else {
            TokenType::VarEnd
        };
        let mut k = i + 1;
        while k < tokens.len() && !tokens[k].test(end_type) {
            if value(k) == "block" && value(k + 1) == "(" {
                if value(k + 2) == "outerBlocks" && value(k + 3) == "." && is_name(k + 4) {
                    return Some(value(k + 4));
                }
                if tokens
                    .get(k + 2)
                    .is_some_and(|token| token.test(TokenType::String))
                {
                    return Some(value(k + 2));
                }
            }
            k += 1;
        }

        None
    }
}

/// `trim()`'s default characters.
pub(crate) fn php_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// `normalizeWhitespace()`.
fn normalize_whitespace(value: &str) -> String {
    php_trim(&regex::replace("/\\s+/", " ", value)).to_owned()
}
