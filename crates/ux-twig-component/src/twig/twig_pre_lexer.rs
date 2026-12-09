//! Port of `Symfony\UX\TwigComponent\Twig\TwigPreLexer`.
//!
//! Rewrites the HTML-like component syntax (`<twig:Alert type="x">`,
//! `<twig:block name="footer">`, `</twig:Alert>`) into Twig tags
//! (`{% component 'Alert' with { type: 'x' } %}`, `{{ component(...) }}`)
//! before the Twig lexer runs. The template is bytes, as in PHP.
//!
//! Upstream: symfony/ux-twig-component src/Twig/TwigPreLexer.php

use std::iter;

use twig::Error;

/// A component being parsed: its name, and whether its default block
/// (`{% block content %}`) is open.
struct OpenComponent {
    name: Vec<u8>,
    has_default_block: bool,
}

/// `TwigPreLexer`.
pub struct TwigPreLexer {
    input: Vec<u8>,
    position: usize,
    line: i64,
    current_components: Vec<OpenComponent>,
}

/// `Lexer::REGEX_NAME`'s first byte.
const fn is_twig_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f
}

/// `Lexer::REGEX_NAME`'s other bytes.
const fn is_twig_name_char(b: u8) -> bool {
    is_twig_name_start(b) || b.is_ascii_digit()
}

/// `[A-Za-z0-9_:@\-.]`.
const fn is_component_name_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'@' | b'-' | b'.')
}

/// `ctype_space()`.
const fn is_ctype_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// The bytes `trim()` and `strspn(..., " \t\n\r\0\x0B")` take.
const fn is_trim_char(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b)
}

/// PCRE's `\s` (without `/u`).
const fn is_pcre_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn trim(text: &[u8]) -> &[u8] {
    let start = text
        .iter()
        .position(|&b| !is_trim_char(b))
        .unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|&b| !is_trim_char(b))
        .map_or(0, |i| i + 1);
    if start >= end { &[] } else { &text[start..end] }
}

fn count_newlines(text: &[u8]) -> i64 {
    text.iter()
        .fold(0, |lines, &b| lines + i64::from(b == b'\n'))
}

/// `strpos($haystack, $needle, $offset)`.
fn find(haystack: &[u8], needle: &[u8], offset: usize) -> Option<usize> {
    if offset > haystack.len() {
        return None;
    }
    haystack[offset..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + offset)
}

/// `str_contains($haystack, $needle)`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    find(haystack, needle, 0).is_some()
}

/// `str_replace("'", "\'", $text)`.
fn escape_quotes(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        if b == b'\'' {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// `preg_match('/[-:@]/', $key) ? "'$key'" : $key`.
fn attribute_key(key: &[u8]) -> Vec<u8> {
    if key.iter().any(|b| matches!(b, b'-' | b':' | b'@')) {
        [b"'".as_slice(), key, b"'"].concat()
    } else {
        key.to_vec()
    }
}

/// `VERBATIM_REGEX`: `\G\{%[-~]?\s*verbatim\s*[-~]?%\}`; the length of the
/// match at `at`.
fn verbatim_at(input: &[u8], at: usize) -> Option<usize> {
    tag_at(input, at, b"verbatim")
}

/// `\{%[-~]?\s*<word>\s*[-~]?%\}` at `at`: the length of the match.
fn tag_at(input: &[u8], at: usize, word: &[u8]) -> Option<usize> {
    let rest = input.get(at..)?;
    let mut i = 2;
    if !rest.starts_with(b"{%") {
        return None;
    }
    if matches!(rest.get(i), Some(b'-' | b'~')) {
        i += 1;
    }
    while rest.get(i).is_some_and(|&b| is_pcre_space(b)) {
        i += 1;
    }
    if !rest[i..].starts_with(word) {
        return None;
    }
    i += word.len();
    while rest.get(i).is_some_and(|&b| is_pcre_space(b)) {
        i += 1;
    }
    // `[-~]?%\}`: the optional modifier gives way when `%}` follows
    if rest[i..].starts_with(b"%}") {
        return Some(i + 2);
    }
    if matches!(rest.get(i), Some(b'-' | b'~')) && rest[i + 1..].starts_with(b"%}") {
        return Some(i + 3);
    }
    None
}

/// `ENDVERBATIM_REGEX`: the first match from `from`, its start and length.
fn find_endverbatim(input: &[u8], from: usize) -> Option<(usize, usize)> {
    (from..input.len()).find_map(|at| {
        if input[at] == b'{' {
            tag_at(input, at, b"endverbatim").map(|len| (at, len))
        } else {
            None
        }
    })
}

fn syntax_error(message: impl Into<Vec<u8>>, line: i64) -> Error {
    Error::syntax(message, line, None)
}

impl Default for TwigPreLexer {
    fn default() -> Self {
        Self::new(1)
    }
}

impl TwigPreLexer {
    /// `new TwigPreLexer($startingLine)`.
    #[must_use]
    pub const fn new(starting_line: i64) -> Self {
        Self {
            input: Vec::new(),
            position: 0,
            line: starting_line,
            current_components: Vec::new(),
        }
    }

    /// Whether the innermost component's default block is not open yet.
    fn needs_default_block(&self) -> bool {
        self.current_components
            .last()
            .is_some_and(|c| !c.has_default_block)
    }

    /// Opens the innermost component's default block.
    fn open_default_block(&mut self, output: &mut Vec<u8>) {
        output.extend_from_slice(b"{% block content %}");
        if let Some(component) = self.current_components.last_mut() {
            component.has_default_block = true;
        }
    }

    const fn at_end(&self) -> bool {
        self.position >= self.input.len()
    }

    /// `preLexComponents()`.
    ///
    /// # Errors
    ///
    /// A `SyntaxError` for a component tag that is not closed or not well
    /// formed.
    #[expect(
        clippy::too_many_lines,
        reason = "one PHP method, kept as one function"
    )]
    pub fn pre_lex_components(&mut self, input: &[u8]) -> Result<Vec<u8>, Error> {
        if !contains(input, b"<twig:") {
            return Ok(input.to_vec());
        }
        self.input = normalize_newlines(input);
        let mut output = Vec::new();
        let mut in_twig_embed = false;

        while !self.at_end() {
            // copy text up to the next character that can start a tag or a component,
            // unless a component still has to open its default block before its content
            let char = self.input[self.position];
            if char != b'{'
                && char != b'<'
                && self
                    .current_components
                    .last()
                    .is_none_or(|c| c.has_default_block)
            {
                let len = self.input[self.position..]
                    .iter()
                    .position(|&b| b == b'{' || b == b'<')
                    .unwrap_or(self.input.len() - self.position);
                let text = &self.input[self.position..self.position + len];
                self.line += count_newlines(text);
                output.extend_from_slice(text);
                self.position += len;
                continue;
            }

            // ignore content inside verbatim block #947
            if self.input[self.position] == b'{'
                && let Some(len) = verbatim_at(&self.input, self.position)
            {
                if self.needs_default_block() {
                    self.open_default_block(&mut output);
                }
                let opening = self.input[self.position..self.position + len].to_vec();
                let verbatim = self.consume_verbatim(&opening);
                output.extend_from_slice(&verbatim);
                if self.at_end() {
                    break;
                }
            }

            // ignore content inside twig comments, see #838
            if self.consume(b"{#") {
                output.extend_from_slice(b"{#");
                let comment = self.consume_until(b"#}");
                output.extend_from_slice(&comment);
                self.consume(b"#}");
                output.extend_from_slice(b"#}");
                if self.at_end() {
                    break;
                }
            }

            // ignore content inside twig output expressions, see #3514
            if self.check(b"{{") {
                // a Twig expression is content: open the default block if we're inside a component
                if self.needs_default_block() {
                    self.open_default_block(&mut output);
                }
                self.consume(b"{{");
                output.extend_from_slice(b"{{");
                let content = self.consume_twig_expression_content(b"}}");
                output.extend_from_slice(&content);
                if self.consume(b"}}") {
                    output.extend_from_slice(b"}}");
                }
                if self.at_end() {
                    break;
                }
                continue;
            }

            if self.consume(b"{% embed") {
                in_twig_embed = true;
                output.extend_from_slice(b"{% embed");
                let rest = self.consume_until(b"%}");
                output.extend_from_slice(&rest);
                continue;
            }

            if self.consume(b"{% endembed %}") {
                in_twig_embed = false;
                output.extend_from_slice(b"{% endembed %}");
                continue;
            }

            let is_twig_html_opening = self.consume(b"<twig:");
            let mut is_traditional_block_opening = false;

            if is_twig_html_opening
                || (!self.current_components.is_empty() && {
                    is_traditional_block_opening = self.consume(b"{% block");
                    is_traditional_block_opening
                })
            {
                let component_name = if is_traditional_block_opening {
                    b"block".to_vec()
                } else {
                    self.consume_component_name(None)?
                };

                if component_name == b"block" {
                    // if we're already inside the "default" block, let's close it
                    if let Some(component) = self.current_components.last_mut()
                        && component.has_default_block
                        && !in_twig_embed
                    {
                        output.extend_from_slice(b"{% endblock %}");
                        component.has_default_block = false;
                    }

                    if is_traditional_block_opening {
                        // add what we've consumed so far
                        output.extend_from_slice(b"{% block");
                        let until_closing_tag = self.consume_until(b"%}");
                        output.extend_from_slice(&until_closing_tag);

                        // If the last-consumed string does not match the Twig's block name regex, we assume the block is self-closing
                        let trimmed = trim(&until_closing_tag);
                        let name_len = match trimmed.first() {
                            Some(&b) if is_twig_name_start(b) => {
                                1 + trimmed[1..]
                                    .iter()
                                    .take_while(|&&b| is_twig_name_char(b))
                                    .count()
                            }
                            _ => 0,
                        };
                        let is_block_self_closing = name_len < trimmed.len();

                        if is_block_self_closing && self.consume(b"%}") {
                            output.extend_from_slice(b"%}");
                        } else {
                            let block = self.consume_until_end_block();
                            output.extend_from_slice(&block);
                        }
                        continue;
                    }

                    let block = self.consume_block(&component_name)?;
                    output.extend_from_slice(&block);
                    continue;
                }

                // if we're already inside a component,
                // *and* we've just found a new component, then we should try to
                // open the default block
                if self.needs_default_block() {
                    self.open_default_block(&mut output);
                }

                // Handle <twig:component is="..." /> and <twig:component is="{{ ... }}" />
                let mut is_dynamic_component = false;
                let mut component_expression = component_name.clone();
                if component_name.eq_ignore_ascii_case(b"component")
                    && let Some((expression, is_dynamic)) = self.consume_dynamic_component_name()?
                {
                    component_expression = expression;
                    is_dynamic_component = is_dynamic;
                }

                let attributes = self.consume_attributes(&component_name)?;
                let is_self_closing = self.consume(b"/>");
                if !is_self_closing {
                    self.consume(b">");
                    self.current_components.push(OpenComponent {
                        name: component_name,
                        has_default_block: false,
                    });
                }

                let has_attributes = !attributes.is_empty();
                if is_dynamic_component {
                    if is_self_closing {
                        output.extend_from_slice(b"{{ component(");
                        output.extend_from_slice(&component_expression);
                        if has_attributes {
                            output.extend_from_slice(b", { ");
                            output.extend_from_slice(&attributes);
                            output.extend_from_slice(b" }");
                        }
                        output.extend_from_slice(b") }}");
                    } else {
                        output.extend_from_slice(b"{% component (");
                        output.extend_from_slice(&component_expression);
                        output.push(b')');
                        if has_attributes {
                            output.extend_from_slice(b" with { ");
                            output.extend_from_slice(&attributes);
                            output.extend_from_slice(b" }");
                        }
                        output.extend_from_slice(b" %}");
                    }
                } else if is_self_closing {
                    // use the simpler component() format, so that the system doesn't think
                    // this is an "embedded" component with blocks
                    // see https://github.com/symfony/ux/issues/810
                    output.extend_from_slice(b"{{ component('");
                    output.extend_from_slice(&component_expression);
                    output.push(b'\'');
                    if has_attributes {
                        output.extend_from_slice(b", { ");
                        output.extend_from_slice(&attributes);
                        output.extend_from_slice(b" }");
                    }
                    output.extend_from_slice(b") }}");
                } else {
                    output.extend_from_slice(b"{% component '");
                    output.extend_from_slice(&component_expression);
                    output.push(b'\'');
                    if has_attributes {
                        output.extend_from_slice(b" with { ");
                        output.extend_from_slice(&attributes);
                        output.extend_from_slice(b" }");
                    }
                    output.extend_from_slice(b" %}");
                }
                continue;
            }

            if !self.current_components.is_empty() && self.check(b"</twig:") {
                self.consume(b"</twig:");
                let closing_component_name = self.consume_component_name(None)?;
                self.consume(b">");

                let Some(last_component) = self.current_components.pop() else {
                    unreachable!("a component is open")
                };
                if closing_component_name != last_component.name {
                    return Err(syntax_error(
                        [
                            b"Expected closing tag '</twig:".as_slice(),
                            &last_component.name,
                            b">' but found '</twig:",
                            &closing_component_name,
                            b">'.",
                        ]
                        .concat(),
                        self.line,
                    ));
                }

                // we've reached the end of this component. If we're inside the
                // default block, let's close it
                if last_component.has_default_block {
                    output.extend_from_slice(b"{% endblock %}");
                }
                output.extend_from_slice(b"{% endcomponent %}");
                continue;
            }

            // copy any other Twig tag as is, so that a `<twig:` inside one of its strings or `#` comments
            // (e.g. the `## ...` documentation of a prop) is not mistaken for a component
            if self.check(b"{%") {
                // a Twig tag is content: open the default block if we're inside a component
                if self.needs_default_block() {
                    self.open_default_block(&mut output);
                }
                self.consume(b"{%");
                output.extend_from_slice(b"{%");
                let content = self.consume_twig_expression_content(b"%}");
                output.extend_from_slice(&content);
                if self.consume(b"%}") {
                    output.extend_from_slice(b"%}");
                }
                continue;
            }

            let char = self.input[self.position];
            if char == b'\n' {
                self.line += 1;
            }

            // handle adding a default block if we find non-whitespace outside of a block
            if self.needs_default_block() && !is_ctype_space(char) && !self.check(b"{% block") {
                self.open_default_block(&mut output);
            }

            output.push(char);
            self.position += 1;
        }

        if let Some(last_component) = self.current_components.pop() {
            return Err(syntax_error(
                [
                    b"Expected closing tag \"</twig:".as_slice(),
                    &last_component.name,
                    b">\" not found.",
                ]
                .concat(),
                self.line,
            ));
        }

        Ok(output)
    }

    /// `consumeVerbatim()`: a whole verbatim block, opening tag included,
    /// unchanged.
    fn consume_verbatim(&mut self, opening_tag: &[u8]) -> Vec<u8> {
        self.line += count_newlines(opening_tag);
        self.position += opening_tag.len();
        let end = find_endverbatim(&self.input, self.position)
            .map_or(self.input.len(), |(start, len)| start + len);
        let consumed = self.input[self.position..end].to_vec();
        self.line += count_newlines(&consumed);
        self.position = end;
        [opening_tag, &consumed].concat()
    }

    /// `consumeComponentName()`.
    fn consume_component_name(&mut self, custom_message: Option<&[u8]>) -> Result<Vec<u8>, Error> {
        let len = self.input[self.position..]
            .iter()
            .take_while(|&&b| is_component_name_char(b))
            .count();
        if len > 0 {
            let name = self.input[self.position..self.position + len].to_vec();
            self.position += len;
            return Ok(name);
        }
        Err(syntax_error(
            custom_message.map_or_else(
                || b"Expected component name when resolving the \"<twig:\" syntax.".to_vec(),
                <[u8]>::to_vec,
            ),
            self.line,
        ))
    }

    /// `consumeDynamicComponentName()`: the expression and whether it is
    /// dynamic.
    fn consume_dynamic_component_name(&mut self) -> Result<Option<(Vec<u8>, bool)>, Error> {
        let saved_position = self.position;
        let saved_line = self.line;

        self.consume_whitespace();

        let mut is_dynamic = if self.consume(b":is=") {
            true
        } else if self.consume(b"is=") {
            false
        } else {
            self.position = saved_position;
            self.line = saved_line;
            return Ok(None);
        };

        let quote = self.consume_char(Some(b"'\""))?;
        let mut expression = self.consume_until(&[quote]);
        self.expect_and_consume_char(quote)?;

        if expression.is_empty() {
            return Err(syntax_error(
                format!(
                    "The \"{}\" attribute of \"<twig:component>\" must not be empty",
                    if is_dynamic { ":is" } else { "is" }
                ),
                self.line,
            ));
        }

        if !is_dynamic && expression.starts_with(b"{{") && expression.ends_with(b"}}") {
            // substr($expr, 2, -2): empty when the braces overlap
            let inner = expression
                .get(2..expression.len().saturating_sub(2))
                .unwrap_or_default();
            expression = trim(inner).to_vec();
            if expression.is_empty() {
                return Err(syntax_error(
                    "The \"is\" attribute of \"<twig:component>\" must not be empty.",
                    self.line,
                ));
            }
            is_dynamic = true;
        }

        Ok(Some((expression, is_dynamic)))
    }

    /// `consumeAttributes()`: the attributes as the entries of a Twig hash.
    fn consume_attributes(&mut self, component_name: &[u8]) -> Result<Vec<u8>, Error> {
        let mut attributes: Vec<Vec<u8>> = Vec::new();

        while !self.at_end() && !self.check(b">") && !self.check(b"/>") {
            self.consume_whitespace();
            if self.check(b">") || self.check(b"/>") {
                break;
            }

            if self.check(b"{{...") || self.check(b"{{ ...") {
                self.consume(b"{{...");
                self.consume(b"{{ ...");
                let spread = self.consume_until(b"}}");
                attributes.push([b"...".as_slice(), trim(&spread)].concat());
                self.consume(b"}}");
                continue;
            }

            let mut is_attribute_dynamic = false;

            // :someProp="dynamicVar"
            self.consume_whitespace();
            if self.check(b":") {
                self.consume(b":");
                is_attribute_dynamic = true;
            }

            let message = [
                b"Expected attribute name when parsing the \"<twig:".as_slice(),
                component_name,
                b"\" syntax.",
            ]
            .concat();
            // was called 'consumeAttributeName'
            let key = self.consume_component_name(Some(&message))?;

            // <twig:component someProp> -> someProp: true
            if !self.check(b"=") {
                self.consume_whitespace();
                // don't allow "<twig:component :someProp>"
                if is_attribute_dynamic {
                    return Err(syntax_error(
                        [
                            b"Expected \"=\" after \":".as_slice(),
                            &key,
                            b"\" when parsing the \"<twig:",
                            component_name,
                            b"\" syntax.",
                        ]
                        .concat(),
                        self.line,
                    ));
                }
                attributes.push([attribute_key(&key).as_slice(), b": true"].concat());
                self.consume_whitespace();
                continue;
            }

            self.expect_and_consume_char(b'=')?;
            let quote = self.consume_char(Some(b"'\""))?;

            let value = if is_attribute_dynamic {
                // :someProp="dynamicVar"
                self.consume_until(&[quote])
            } else {
                self.consume_attribute_value(quote)?
            };

            attributes.push(
                [
                    attribute_key(&key).as_slice(),
                    b": ",
                    if value.is_empty() { b"''" } else { &value },
                ]
                .concat(),
            );

            self.expect_and_consume_char(quote)?;
            self.consume_whitespace();
        }

        Ok(attributes.join(b", ".as_slice()))
    }

    /// `consume()`: if the next bytes are `string`, moves past them.
    fn consume(&mut self, string: &[u8]) -> bool {
        if self.check(string) {
            self.position += string.len();
            true
        } else {
            false
        }
    }

    /// `consumeChar()`: the next byte, one of `valid_chars` when given.
    fn consume_char(&mut self, valid_chars: Option<&[u8]>) -> Result<u8, Error> {
        let Some(&char) = self.input.get(self.position) else {
            return Err(syntax_error("Unexpected end of input.", self.line));
        };
        if let Some(valid) = valid_chars
            && !valid.contains(&char)
        {
            return Err(syntax_error(
                [
                    b"Expected one of [.".as_slice(),
                    valid,
                    b"] but found '",
                    &[char],
                    b"'.",
                ]
                .concat(),
                self.line,
            ));
        }
        self.position += 1;
        Ok(char)
    }

    /// `consumeUntil()`: the bytes before `end`, or the rest of the input.
    fn consume_until(&mut self, end: &[u8]) -> Vec<u8> {
        let Some(end_position) = find(&self.input, end, self.position) else {
            let rest = self.input[self.position..].to_vec();
            self.position = self.input.len();
            return rest;
        };
        let content = self.input[self.position..end_position].to_vec();
        self.line += count_newlines(&content);
        self.position = end_position;
        content
    }

    /// `consumeWhitespace()`: whitespace, and `#` comments to the end of
    /// their line.
    fn consume_whitespace(&mut self) {
        loop {
            let len = self.input[self.position..]
                .iter()
                .take_while(|&&b| is_trim_char(b))
                .count();
            self.line += count_newlines(&self.input[self.position..self.position + len]);
            self.position += len;
            if !self.consume(b"#") {
                return;
            }
            self.consume_until(b"\n");
        }
    }

    /// `expectAndConsumeChar()`.
    fn expect_and_consume_char(&mut self, char: u8) -> Result<(), Error> {
        match self.input.get(self.position) {
            None => Err(syntax_error(
                [
                    b"Expected '".as_slice(),
                    &[char],
                    b"' but reached the end of the file.",
                ]
                .concat(),
                self.line,
            )),
            Some(&found) if found != char => Err(syntax_error(
                [
                    b"Expected '".as_slice(),
                    &[char],
                    b"' but found '",
                    &[found],
                    b"'.",
                ]
                .concat(),
                self.line,
            )),
            Some(_) => {
                self.position += 1;
                Ok(())
            }
        }
    }

    /// `check()`: whether the next bytes are `chars`.
    fn check(&self, chars: &[u8]) -> bool {
        self.input[self.position.min(self.input.len())..].starts_with(chars)
    }

    /// `consumeBlock()`: `<twig:block name="...">...</twig:block>`.
    fn consume_block(&mut self, component_name: &[u8]) -> Result<Vec<u8>, Error> {
        let attributes = self.consume_attributes(component_name)?;
        self.consume(b">");

        let mut block_name: &[u8] = b"";
        for attribute in attributes.split_str(b", ") {
            // [$key, $value] = explode(': ', $attr): a missing value is null
            let mut parts = attribute.split_str(b": ");
            let key = parts.next().unwrap_or_default();
            let value = parts.next().unwrap_or_default();
            if key == b"name" {
                block_name = trim_quotes(value);
                break;
            }
        }

        // empty(): '' and '0'
        if block_name.is_empty() || block_name == b"0" {
            return Err(syntax_error("Expected block name.", self.line));
        }
        let block_name = block_name.to_vec();

        let mut output = [b"{% block ".as_slice(), &block_name, b" %}"].concat();

        let closing_tag: &[u8] = b"</twig:block>";
        if find(&self.input, closing_tag, self.position).is_none() {
            return Err(syntax_error(
                [
                    b"Expected closing tag '".as_slice(),
                    closing_tag,
                    b"' for block '",
                    &block_name,
                    b"'.",
                ]
                .concat(),
                self.line,
            ));
        }
        let block_contents = self.consume_until_end_block();

        let mut sub_lexer = Self::new(self.line);
        output.extend_from_slice(&sub_lexer.pre_lex_components(&block_contents)?);

        self.consume(closing_tag);
        output.extend_from_slice(b"{% endblock %}");
        Ok(output)
    }

    /// `consumeUntilEndBlock()`.
    fn consume_until_end_block(&mut self) -> Vec<u8> {
        let start = self.position;
        let mut depth = 1;
        let mut in_comment = false;
        while let Some(&char) = self.input.get(self.position) {
            let rest = &self.input[self.position..];
            match char {
                b'#' => {
                    if in_comment && rest.starts_with(b"#}") {
                        in_comment = false;
                    }
                }
                b'{' => {
                    if rest.starts_with(b"{#") {
                        in_comment = true;
                    } else if !in_comment {
                        if rest.starts_with(b"{% endblock %}") {
                            if depth == 1 {
                                // in this case, we want to advance ALL the way beyond the endblock
                                self.position += 14;
                                break;
                            }
                            depth -= 1;
                        } else if rest.starts_with(b"{% block") {
                            depth += 1;
                        }
                    }
                }
                b'<' if !in_comment => {
                    if rest.starts_with(b"</twig:block>") {
                        if depth == 1 {
                            break;
                        }
                        depth -= 1;
                    } else if rest.starts_with(b"<twig:block")
                        && !rest.get(11).is_some_and(|&b| is_name_char(b))
                    {
                        depth += 1;
                    }
                }
                b'\n' => self.line += 1,
                _ => {}
            }
            self.position += 1;
        }
        self.input[start..self.position].to_vec()
    }

    /// `consumeTwigExpressionContent()`: the body of `{{ }}` or `{% %}`;
    /// strings and `#` comments do not end it.
    fn consume_twig_expression_content(&mut self, closing_delimiter: &[u8]) -> Vec<u8> {
        let start = self.position;
        let stop = [b'"', b'\'', b'#', b'\n', closing_delimiter[0]];
        loop {
            self.position += self.input[self.position..]
                .iter()
                .take_while(|b| !stop.contains(b))
                .count();
            if self.at_end() {
                return self.input[start..].to_vec();
            }
            if self.check(closing_delimiter) {
                return self.input[start..self.position].to_vec();
            }
            let char = self.input[self.position];
            if char == b'\'' || char == b'"' {
                self.skip_string_literal(char);
                continue;
            }
            if char == b'#' {
                self.consume_until(b"\n");
                continue;
            }
            if char == b'\n' {
                self.line += 1;
            }
            self.position += 1;
        }
    }

    /// `skipStringLiteral()`.
    fn skip_string_literal(&mut self, quote: u8) {
        self.position += 1; // opening quote
        while let Some(&char) = self.input.get(self.position) {
            if char == b'\\' && self.position + 1 < self.input.len() {
                if self.input[self.position + 1] == b'\n' {
                    self.line += 1;
                }
                self.position += 2;
                continue;
            }
            if char == quote {
                self.position += 1;
                return;
            }
            if char == b'\n' {
                self.line += 1;
            }
            self.position += 1;
        }
    }

    /// `consumeAttributeValue()`: static text and `{{ }}` parts, joined
    /// with `~`.
    fn consume_attribute_value(&mut self, quote: u8) -> Result<Vec<u8>, Error> {
        let mut parts: Vec<Vec<u8>> = Vec::new();
        let mut current_part = Vec::new();
        while let Some(&char) = self.input.get(self.position) {
            if char == quote {
                break;
            }
            if char == b'\n' {
                self.line += 1;
            }
            if self.check(b"{{") {
                // mark any previous static text as complete: push into parts
                if !current_part.is_empty() {
                    parts.push([b"'".as_slice(), &escape_quotes(&current_part), b"'"].concat());
                    current_part.clear();
                }
                // consume the entire {{ }} block
                self.consume(b"{{");
                self.consume_whitespace();
                let expression = self.consume_until(b"}}");
                let end = expression
                    .iter()
                    .rposition(|&b| !is_trim_char(b))
                    .map_or(0, |i| i + 1);
                parts.push([b"(".as_slice(), &expression[..end], b")"].concat());
                self.expect_and_consume_char(b'}')?;
                self.expect_and_consume_char(b'}')?;
                continue;
            }
            current_part.push(char);
            self.position += 1;
        }
        if !current_part.is_empty() {
            parts.push([b"'".as_slice(), &escape_quotes(&current_part), b"'"].concat());
        }
        Ok(parts.join(b"~".as_slice()))
    }
}

/// `isNameChar()`: `ctype_alnum()` or one of `_:@-.`.
const fn is_name_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'@' | b'-' | b'.')
}

/// `trim($value, "'")`.
fn trim_quotes(value: &[u8]) -> &[u8] {
    let start = value
        .iter()
        .position(|&b| b != b'\'')
        .unwrap_or(value.len());
    let end = value.iter().rposition(|&b| b != b'\'').map_or(0, |i| i + 1);
    if start >= end {
        &[]
    } else {
        &value[start..end]
    }
}

/// `str_replace(["\r\n", "\r"], "\n", $input)`.
fn normalize_newlines(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'\r' {
            out.push(b'\n');
            if input.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
        } else {
            out.push(input[i]);
        }
        i += 1;
    }
    out
}

/// `explode()` on a byte string.
trait SplitStr {
    fn split_str<'a>(&'a self, separator: &'a [u8]) -> impl Iterator<Item = &'a [u8]>;
}

impl SplitStr for [u8] {
    fn split_str<'a>(&'a self, separator: &'a [u8]) -> impl Iterator<Item = &'a [u8]> {
        let mut rest = Some(self);
        iter::from_fn(move || {
            let text = rest?;
            if let Some(at) = find(text, separator, 0) {
                rest = Some(&text[at + separator.len()..]);
                Some(&text[..at])
            } else {
                rest = None;
                Some(text)
            }
        })
    }
}
