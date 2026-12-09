//! Port of `Symfony\UX\TwigComponent\Twig\PropsTokenParser` (internal):
//! `{% props name, other = default %}`.
//!
//! A build script can include this file, so it only uses `twig`.
//!
//! Upstream: symfony/ux-twig-component src/Twig/PropsTokenParser.php

use twig::node::Node;
use twig::parser::Parser;
use twig::token::{Token, TokenType};
use twig::token_parser::{TokenParser, line_of};
use twig::{Attr, Error, Key};

use crate::twig::props_node;

/// `PropsTokenParser`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PropsTokenParser;

impl TokenParser for PropsTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let mut names = Vec::new();
        let mut values = Vec::new();
        let mut documentations = Vec::new();
        while parser.stream_mut().next_if(TokenType::BlockEnd)?.is_none() {
            let name_token = parser.stream_mut().expect(TokenType::Name)?;
            let name = name_token.value_bytes();

            // Since Twig 3.29, a `## ...` comment above a prop is attached to its name token.
            if let Some(documentation) = name_token.documentation() {
                documentations.push((Key::Str(name.clone()), Attr::Str(documentation.to_vec())));
            }

            if parser
                .stream_mut()
                .next_if_value(TokenType::Operator, b"=")?
                .is_some()
            {
                values.push((name.clone(), parser.parse_expression(0)?));
            }

            names.push(name);

            if parser
                .stream_mut()
                .next_if(TokenType::Punctuation)?
                .is_none()
            {
                parser.stream_mut().expect(TokenType::BlockEnd)?;
                break;
            }
        }

        props_node::new(names, values, documentations, line_of(token))
    }

    fn tag(&self) -> &'static str {
        "props"
    }
}
