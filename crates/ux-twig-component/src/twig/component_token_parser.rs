//! Port of `Symfony\UX\TwigComponent\Twig\ComponentTokenParser`
//! (internal): `{% component name with props only %}...{% endcomponent %}`,
//! an embedded template that extends `__parent__`.
//!
//! A build script can include this file, so it only uses `twig`.
//!
//! Upstream: symfony/ux-twig-component src/Twig/ComponentTokenParser.php

use std::cell::RefCell;
use std::collections::HashMap;

use twig::node::Node;
use twig::parser::{EndTest, Parser};
use twig::token::{Token, TokenType};
use twig::token_parser::{TokenParser, line_of};
use twig::{Attr, Error, NodeClass};

use crate::twig::component_node;

/// `BlockStack::OUTER_BLOCK_FALLBACK_NAME`.
pub const OUTER_BLOCK_FALLBACK_NAME: &str = "outer__block_fallback";

/// `ComponentTokenParser`.
#[derive(Debug, Default)]
pub struct ComponentTokenParser {
    /// `$lineAndFileCounts`.
    line_and_file_counts: RefCell<HashMap<Vec<u8>, i64>>,
}

impl TokenParser for ComponentTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let expression = parser.parse_expression(0)?;
        let Some(component_name_expression) = component_name_expression(parser, expression)? else {
            let line = line_of(parser.stream().current());
            return Err(Error::syntax(
                "Could not parse component name.",
                line,
                Some(parser.stream().source_context().clone()),
            ));
        };

        let (props_expression, only) = parse_arguments(parser)?;

        // Write a fake: "extends __parent__" into the "embedded" template.
        // The `__parent__` will be passed in as a context variable.
        let line = token.line();
        parser.stream_mut().inject_tokens(vec![
            Token::new(TokenType::BlockStart, "", line),
            Token::new(TokenType::Name, "extends", line),
            Token::new(TokenType::Name, "__parent__", line),
            Token::new(TokenType::BlockEnd, "", line),
            // Add an empty block which can act as a fallback for when an outer
            // block is referenced that is not passed in from the embedded component.
            // See BlockStack::__call()
            Token::new(TokenType::BlockStart, "", line),
            Token::new(TokenType::Name, "block", line),
            Token::new(TokenType::Name, OUTER_BLOCK_FALLBACK_NAME, line),
            Token::new(TokenType::BlockEnd, "", line),
            Token::new(TokenType::BlockStart, "", line),
            Token::new(TokenType::Name, "endblock", line),
            Token::new(TokenType::BlockEnd, "", line),
        ]);

        // create the "fake" ModuleNode template then add it to the parser
        let module = parser.parse_embedded(
            EndTest::new("component", |t| t.test_name(b"endcomponent")),
            true,
        )?;
        parser.embed_template(module.clone());

        // override the embedded index with a deterministic value, so it can be loaded in a controlled manner
        let index = self.generate_embedded_template_index(
            parser.stream().source_context().name().as_bytes(),
            line_of(token),
        );
        module.set_attr("index", index);

        parser.stream_mut().expect(TokenType::BlockEnd)?;

        Ok(component_node::new(
            component_name_expression,
            module.template_name().unwrap_or_default().as_bytes(),
            index,
            props_expression,
            only,
            line_of(token),
            reads_outer_blocks(&module),
        ))
    }

    fn tag(&self) -> &'static str {
        "component"
    }
}

/// `componentNameExpression($expression)`.
fn component_name_expression(parser: &Parser<'_>, expression: Node) -> Result<Option<Node>, Error> {
    if expression.is(NodeClass::ArrayExpression) {
        return Ok(None);
    }

    if expression.is(NodeClass::ConstantExpression) {
        // using {% component 'name' %}
        return Ok(Some(expression));
    }

    // using {% component Alert %} (NameExpression on Twig 3, ContextVariable on Twig 4)
    if component_node::is_name(&expression) {
        return Ok(Some(expression));
    }

    if expression.has_explicit_parentheses() {
        return Ok(Some(expression));
    }

    Err(Error::syntax(
        "When passing a dynamic component expression to \"{% component %}\", wrap the expression in parentheses, e.g. {% component (componentNameVariable) %}.",
        expression.line(),
        Some(parser.stream().source_context().clone()),
    ))
}

/// `parseArguments()`: the props expression and `only`.
fn parse_arguments(parser: &mut Parser<'_>) -> Result<(Option<Node>, bool), Error> {
    let variables = if parser
        .stream_mut()
        .next_if_value(TokenType::Name, b"with")?
        .is_some()
    {
        Some(parser.parse_expression(0)?)
    } else {
        None
    };

    let only = parser
        .stream_mut()
        .next_if_value(TokenType::Name, b"only")?
        .is_some();

    parser.stream_mut().expect(TokenType::BlockEnd)?;

    Ok((variables, only))
}

/// `readsOuterBlocks($node)`: whether the content may read `outerBlocks`.
///
/// Reading `_context`, a `block()` name only known at runtime (an alias
/// may hold `outerBlocks`), or calling a function, a filter or a test that
/// receives the context, counts too.
fn reads_outer_blocks(node: &Node) -> bool {
    if (node.is(NodeClass::NameExpression) || node.is(NodeClass::ContextVariable))
        && node
            .attr_bytes("name")
            .is_some_and(|name| name == b"outerBlocks" || name == b"_context")
    {
        return true;
    }
    if node.is(NodeClass::BlockReferenceExpression)
        && node
            .node("name")
            .is_some_and(|name| !name.is(NodeClass::ConstantExpression))
    {
        return true;
    }
    if node.is(NodeClass::CallExpression)
        && let Some(Attr::Callable(callable)) = node.attr("twig_callable")
        && callable.get_needs_context()
    {
        return true;
    }
    node.child_nodes().iter().any(reads_outer_blocks)
}

impl ComponentTokenParser {
    /// `generateEmbeddedTemplateIndex($file, $line)`: `crc32("$file-$line")`
    /// followed by how many components of that line were parsed.
    fn generate_embedded_template_index(&self, file: &[u8], line: i64) -> i64 {
        let mut file_and_line = file.to_vec();
        file_and_line.extend_from_slice(format!("-{line}").as_bytes());
        let count = {
            let mut counts = self.line_and_file_counts.borrow_mut();
            let count = counts.entry(file_and_line.clone()).or_default();
            *count += 1;
            *count
        };

        // (int) of the concatenated digits: PHP_INT_MAX when it overflows
        format!("{}{count}", crc32(&file_and_line))
            .parse()
            .unwrap_or(i64::MAX)
    }
}

/// PHP's `crc32()` (CRC-32/ISO-HDLC).
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
