//! `PhpStanTypeValidator`: whether a prop's documented type is a valid
//! `PHPStan` type.
//!
//! Upstream: symfony/ux-toolkit src/Component/PhpStanTypeValidator.php

use phpdoc_parser::ParserConfig;
use phpdoc_parser::lexer::{Lexer, TokenKind};
use phpdoc_parser::parser::{ConstExprParser, TokenIterator, TypeParser};

/// `final class PhpStanTypeValidator`.
#[derive(Debug)]
pub struct PhpStanTypeValidator {
    lexer: Lexer,
    type_parser: TypeParser,
}

impl Default for PhpStanTypeValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl PhpStanTypeValidator {
    /// `new PhpStanTypeValidator()`.
    pub fn new() -> Self {
        let config = ParserConfig::default();
        Self {
            lexer: Lexer::new(config),
            type_parser: TypeParser::new(config, ConstExprParser::new(config)),
        }
    }

    /// `isValid($type)`.
    pub fn is_valid(&self, r#type: &str) -> bool {
        let mut tokens = TokenIterator::new(self.lexer.tokenize(r#type), 0);
        if self.type_parser.parse(&mut tokens).is_err() {
            return false;
        }
        // Ensure the whole token was a single, complete type with no leftover input.
        tokens.consume_token_type(TokenKind::End).is_ok()
    }
}
