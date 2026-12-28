//! Port of `Symfony\UX\TwigComponent\Twig\TwigPreLexer`.
//!
//! Rewrites the HTML-like component syntax (`<twig:Alert type="x">`,
//! `<twig:block name="footer">`, `</twig:Alert>`) into Twig tags
//! (`{% component 'Alert' with { type: 'x' } %}`, `{{ component(...) }}`)
//! before the Twig lexer runs. The template is bytes, as in PHP.
//!
//! Upstream: symfony/ux-twig-component src/Twig/TwigPreLexer.php

use std::{iter, mem};

use twig::Error;

const SLOT_OPENING_TAG: &[u8] = b"<twig:block";
const SLOT_CLOSING_TAG: &[u8] = b"</twig:block>";

/// The type of a [`Frame`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameType {
    Component,
    Slot,
    Block,
    Embed,
}

/// A construct the cursor is in: a component with its name and whether its
/// default block (`{% block content %}`) is open, a `<twig:block>`, a
/// `{% block %}` or an `{% embed %}`.
struct Frame {
    kind: FrameType,
    name: Vec<u8>,
    has_default_block: bool,
}

/// `TwigPreLexer`.
pub struct TwigPreLexer {
    starting_line: i64,
    input: Vec<u8>,
    position: usize,
    output: Vec<u8>,
    /// Innermost last.
    frames: Vec<Frame>,
}

/// The first byte of `NAME`.
const fn is_twig_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f
}

/// The other bytes of `NAME`.
const fn is_twig_name_char(b: u8) -> bool {
    is_twig_name_start(b) || b.is_ascii_digit()
}

/// `COMPONENT_NAME_CHAR`: `[A-Za-z0-9_:@\-.]`.
const fn is_component_name_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'@' | b'-' | b'.')
}

/// The bytes `trim()` and `strspn(..., " \t\n\r\0\x0B")` take.
const fn is_trim_char(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b)
}

/// PCRE's `\s` (without `/u`), and `strspn(..., " \t\n\v\f\r")`.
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

/// `quoteStaticText()`: the text is read as the body of a Twig string, so
/// its escape sequences are kept.
fn quote_static_text(text: &[u8]) -> Vec<u8> {
    let mut quoted = vec![b'\''];
    let mut bytes = text.iter();
    while let Some(&byte) = bytes.next() {
        match byte {
            b'\'' => quoted.extend_from_slice(b"\\'"),
            b'\\' => quoted.extend([b'\\', bytes.next().copied().unwrap_or(b'\\')]),
            _ => quoted.push(byte),
        }
    }
    quoted.push(b'\'');
    quoted
}

/// `preg_match('/[-:@]/', $key) ? "'$key'" : $key`.
fn attribute_key(key: &[u8]) -> Vec<u8> {
    if key.iter().any(|b| matches!(b, b'-' | b':' | b'@')) {
        [b"'".as_slice(), key, b"'"].concat()
    } else {
        key.to_vec()
    }
}

/// The number of bytes at the start of `text` that `matches` accepts.
fn span(text: &[u8], matches: impl Fn(u8) -> bool) -> usize {
    text.iter().take_while(|&&b| matches(b)).count()
}

/// `NAME` at the start of `text`: the length of the match.
fn twig_name(text: &[u8]) -> Option<usize> {
    text.first()
        .is_some_and(|&b| is_twig_name_start(b))
        .then(|| span(text, is_twig_name_char))
}

/// `TAG_NAME_REGEX`: the name of the tag at the start of `text`, and the
/// position after it.
fn tag_name(text: &[u8]) -> Option<(&[u8], usize)> {
    let mut start = text.strip_prefix(b"{%").map(|_| 2)?;
    if matches!(text.get(start), Some(b'-' | b'~')) {
        start += 1;
    }
    start += span(&text[start..], is_pcre_space);
    let end = start + twig_name(&text[start..])?;
    Some((&text[start..end], end))
}

/// `\s*[-~]?%\}` at the start of `text`: the length of the match.
fn tag_end(text: &[u8]) -> Option<usize> {
    let mut end = span(text, is_pcre_space);
    if matches!(text.get(end), Some(b'-' | b'~')) {
        end += 1;
    }
    text[end..].starts_with(b"%}").then_some(end + 2)
}

/// `BARE_TAG_REGEX`: the name of a whole tag that carries at most one name
/// after its own, such as `{% block foo %}` or `{% endblock %}`.
fn bare_tag_name(tag: &[u8]) -> Option<&[u8]> {
    let (name, end) = tag_name(tag)?;
    let mut rest = &tag[end..];
    let spaces = span(rest, is_pcre_space);
    if spaces > 0
        && let Some(length) = twig_name(&rest[spaces..])
    {
        rest = &rest[spaces + length..];
    }
    (tag_end(rest) == Some(rest.len())).then_some(name)
}

/// `VERBATIM_REGEX` and `ENDVERBATIM_REGEX`, at the start of `text`: the
/// length of the match.
fn tag_without_arguments(text: &[u8], word: &[u8]) -> Option<usize> {
    let (name, end) = tag_name(text)?;
    (name == word).then_some(end + tag_end(&text[end..])?)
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
            starting_line,
            input: Vec::new(),
            position: 0,
            output: Vec::new(),
            frames: Vec::new(),
        }
    }

    /// `preLexComponents()`.
    ///
    /// # Errors
    ///
    /// A `SyntaxError` for a component tag that is not closed or not well
    /// formed.
    pub fn pre_lex_components(&mut self, input: &[u8]) -> Result<Vec<u8>, Error> {
        if !contains(input, b"<twig:") {
            return Ok(input.to_vec());
        }
        self.input = normalize_newlines(input);
        self.position = 0;
        self.output = Vec::with_capacity(self.input.len());
        self.frames.clear();

        while let Some(char) = self.input.get(self.position) {
            match char {
                b'{' => self.lex_curly_brace(),
                b'<' => self.lex_angle_bracket()?,
                _ => self.lex_text(),
            }
        }

        if let Some(component) = self
            .frames
            .iter()
            .rfind(|frame| frame.kind == FrameType::Component)
        {
            return Err(self.error(&[
                b"Expected closing tag \"</twig:",
                &component.name,
                b">\" not found.",
            ]));
        }

        let open_slots = self
            .frames
            .iter()
            .filter(|frame| frame.kind == FrameType::Slot)
            .count();
        self.output
            .extend_from_slice(&b"{% endblock %}".repeat(open_slots));

        Ok(mem::take(&mut self.output))
    }

    /// `new SyntaxError(..., $this->currentLine())`, its message in parts.
    fn error(&self, message: &[&[u8]]) -> Error {
        let line = self.input[..self.position]
            .iter()
            .fold(self.starting_line, |line, &b| line + i64::from(b == b'\n'));
        syntax_error(message.concat(), line)
    }

    fn write(&mut self, parts: &[&[u8]]) {
        for part in parts {
            self.output.extend_from_slice(part);
        }
    }

    /// The input from the cursor on.
    fn rest(&self) -> &[u8] {
        &self.input[self.position..]
    }

    const fn at_end(&self) -> bool {
        self.position >= self.input.len()
    }

    /// `lexCurlyBrace()`.
    fn lex_curly_brace(&mut self) {
        if self.check(b"{#") {
            let comment = self.read_comment();
            self.write(&[&comment]);
        } else if self.check(b"{{") {
            self.open_default_block();
            let code = self.read_twig_code(b"{{", b"}}");
            self.write(&[&code]);
        } else if self.check(b"{%") {
            self.lex_tag();
        } else {
            self.lex_text();
        }
    }

    /// `lexAngleBracket()`.
    fn lex_angle_bracket(&mut self) -> Result<(), Error> {
        if self.consume(b"<twig:") {
            return self.lex_component_opening();
        }

        match self.enclosing_frame_type() {
            Some(FrameType::Component) if self.consume(b"</twig:") => self.lex_component_closing(),
            Some(FrameType::Slot) if self.consume(SLOT_CLOSING_TAG) => {
                self.pop_enclosing_frame();
                self.write(&[b"{% endblock %}"]);
                Ok(())
            }
            _ => {
                self.lex_text();
                Ok(())
            }
        }
    }

    /// `lexText()`.
    fn lex_text(&mut self) {
        let length = 1 + span(&self.rest()[1..], |b| b != b'{' && b != b'<');
        let mut text = self.rest()[..length].to_vec();
        self.position += length;

        if self.needs_default_block() {
            let whitespace = span(&text, is_pcre_space);
            if whitespace < length {
                let content = text.split_off(whitespace);
                self.write(&[&text]);
                self.open_default_block();
                text = content;
            }
        }

        self.write(&[&text]);
    }

    /// `lexTag()`.
    fn lex_tag(&mut self) {
        if let Some(verbatim) = self.read_verbatim() {
            self.open_default_block();
            self.write(&[&verbatim]);
            return;
        }

        let tag = self.read_twig_code(b"{%", b"%}");
        let name = tag_name(&tag).map_or(b"".as_slice(), |(name, _)| name);
        let is_bare = bare_tag_name(&tag).is_some();

        // a block written in a component overrides a block of that component, its body is kept as is
        if name == b"block" && self.enclosing_frame_type() == Some(FrameType::Component) {
            self.close_default_block();
            self.write(&[&tag]);
            if is_bare {
                let body = self.read_block_body();
                self.write(&[&body]);
            }
            return;
        }

        self.open_default_block();
        self.write(&[&tag]);

        match name {
            b"block" if is_bare => self.push_frame(FrameType::Block, Vec::new()),
            b"embed" => self.push_frame(FrameType::Embed, Vec::new()),
            b"endblock" if is_bare => self.pop_frame_of(FrameType::Block),
            b"endembed" if is_bare => self.pop_frame_of(FrameType::Embed),
            _ => {}
        }
    }

    /// `lexComponentOpening()`.
    fn lex_component_opening(&mut self) -> Result<(), Error> {
        let component_name = self.consume_component_name(None)?;

        if component_name == b"block" {
            self.close_default_block();
            return self.lex_slot_opening();
        }

        self.open_default_block();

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
            self.push_frame(FrameType::Component, component_name);
        }

        // use the simpler component() format for a self-closing component, so that the system doesn't think
        // this is an "embedded" component with blocks
        // see https://github.com/symfony/ux/issues/810
        let (opening, separator, closing): (&[u8], &[u8], &[u8]) =
            match (is_dynamic_component, is_self_closing) {
                (true, true) => (b"{{ component(", b", { ", b") }}"),
                (true, false) => (b"{% component (", b" with { ", b" %}"),
                (false, true) => (b"{{ component('", b", { ", b") }}"),
                (false, false) => (b"{% component '", b" with { ", b" %}"),
            };
        self.write(&[opening, &component_expression]);
        if !is_dynamic_component {
            self.write(&[b"'"]);
        } else if !is_self_closing {
            self.write(&[b")"]);
        }
        if !attributes.is_empty() {
            self.write(&[separator, &attributes, b" }"]);
        }
        self.write(&[closing]);
        Ok(())
    }

    /// `lexComponentClosing()`.
    fn lex_component_closing(&mut self) -> Result<(), Error> {
        let closing_component_name = self.consume_component_name(None)?;
        self.consume(b">");

        let Some(component) = self.pop_enclosing_frame() else {
            unreachable!("a component is open")
        };

        if closing_component_name != component.name {
            return Err(self.error(&[
                b"Expected closing tag '</twig:",
                &component.name,
                b">' but found '</twig:",
                &closing_component_name,
                b">'.",
            ]));
        }

        if component.has_default_block {
            self.write(&[b"{% endblock %}"]);
        }
        self.write(&[b"{% endcomponent %}"]);
        Ok(())
    }

    /// `lexSlotOpening()`: `<twig:block name="...">`.
    fn lex_slot_opening(&mut self) -> Result<(), Error> {
        let attributes = self.consume_attributes(b"block")?;
        self.consume(b">");

        let mut block_name: &[u8] = b"";
        for attribute in attributes.split_str(b", ") {
            let mut parts = attribute.split_str(b": ");
            if parts.next() == Some(b"name")
                && let Some(value) = parts.next()
            {
                block_name = trim_quotes(value);
                break;
            }
        }

        // empty(): '' and '0'
        if block_name.is_empty() || block_name == b"0" {
            return Err(self.error(&[b"Expected block name."]));
        }

        if !contains(self.rest(), SLOT_CLOSING_TAG) {
            return Err(self.error(&[
                b"Expected closing tag '",
                SLOT_CLOSING_TAG,
                b"' for block '",
                block_name,
                b"'.",
            ]));
        }

        self.write(&[b"{% block ", block_name, b" %}"]);
        self.push_frame(FrameType::Slot, Vec::new());
        Ok(())
    }

    /// `pushFrame()`.
    fn push_frame(&mut self, kind: FrameType, name: Vec<u8>) {
        self.frames.push(Frame {
            kind,
            name,
            has_default_block: false,
        });
    }

    /// Pops the innermost frame when it is of the type `kind`.
    fn pop_frame_of(&mut self, kind: FrameType) {
        self.frames.pop_if(|frame| frame.kind == kind);
    }

    /// `enclosingFrameType()`: the type of the innermost frame that is not
    /// an embed.
    fn enclosing_frame_type(&self) -> Option<FrameType> {
        self.frames
            .iter()
            .map(|frame| frame.kind)
            .rfind(|&kind| kind != FrameType::Embed)
    }

    /// `popEnclosingFrame()`: pops the innermost frame that is not an
    /// embed, along with the unclosed embeds above it.
    fn pop_enclosing_frame(&mut self) -> Option<Frame> {
        loop {
            let frame = self.frames.pop()?;
            if frame.kind != FrameType::Embed {
                return Some(frame);
            }
        }
    }

    /// The innermost frame, when it is a component.
    fn current_component(&mut self) -> Option<&mut Frame> {
        self.frames
            .last_mut()
            .filter(|frame| frame.kind == FrameType::Component)
    }

    /// `needsDefaultBlock()`.
    fn needs_default_block(&self) -> bool {
        self.frames
            .last()
            .is_some_and(|frame| frame.kind == FrameType::Component && !frame.has_default_block)
    }

    /// `openDefaultBlock()`.
    fn open_default_block(&mut self) {
        if let Some(component) = self.current_component()
            && !component.has_default_block
        {
            component.has_default_block = true;
            self.write(&[b"{% block content %}"]);
        }
    }

    /// `closeDefaultBlock()`.
    fn close_default_block(&mut self) {
        if let Some(component) = self.current_component()
            && component.has_default_block
        {
            component.has_default_block = false;
            self.write(&[b"{% endblock %}"]);
        }
    }

    /// `readBlockBody()`: the body of a block up to its endblock included,
    /// or up to the closing tag of the slot it sits in.
    fn read_block_body(&mut self) -> Vec<u8> {
        let start = self.position;
        let mut depth = 1;

        loop {
            self.position += span(self.rest(), |b| b != b'{' && b != b'<');
            if self.at_end() {
                break;
            }
            if self.check(b"{#") {
                self.read_comment();
            } else if self.check(b"{{") {
                self.read_twig_code(b"{{", b"}}");
            } else if self.check(b"{%") {
                if self.read_verbatim().is_some() {
                    continue;
                }
                match bare_tag_name(&self.read_twig_code(b"{%", b"%}")) {
                    Some(b"block") => depth += 1,
                    Some(b"endblock") => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            } else if self.check(SLOT_CLOSING_TAG) {
                if depth == 1 {
                    break;
                }
                depth -= 1;
                self.consume(SLOT_CLOSING_TAG);
            } else {
                // SLOT_OPENING_REGEX
                if self
                    .rest()
                    .strip_prefix(SLOT_OPENING_TAG)
                    .is_some_and(|rest| !rest.first().is_some_and(|&b| is_component_name_char(b)))
                {
                    depth += 1;
                }
                self.position += 1;
            }
        }

        self.input[start..self.position].to_vec()
    }

    /// `readComment()`.
    fn read_comment(&mut self) -> Vec<u8> {
        let start = self.position;
        if let Some(end) = find(&self.input, b"#}", start + 2) {
            self.position = end + 2;
            self.input[start..self.position].to_vec()
        } else {
            self.position = self.input.len();
            [&self.input[start..], b"#}"].concat()
        }
    }

    /// `readVerbatim()`: a whole verbatim block, opening tag included, or
    /// `None` if there is none at the cursor.
    fn read_verbatim(&mut self) -> Option<Vec<u8>> {
        let start = self.position;
        let body = start + tag_without_arguments(self.rest(), b"verbatim")?;
        self.position = (body..self.input.len())
            .find_map(|at| {
                tag_without_arguments(&self.input[at..], b"endverbatim").map(|length| at + length)
            })
            .unwrap_or(self.input.len());
        Some(self.input[start..self.position].to_vec())
    }

    /// `readTwigCode()`: a Twig output expression or tag, from its opening
    /// delimiter to its closing one.
    fn read_twig_code(&mut self, opening_delimiter: &[u8], closing_delimiter: &[u8]) -> Vec<u8> {
        self.position += opening_delimiter.len();
        let mut code = opening_delimiter.to_vec();
        code.extend(self.consume_twig_expression_content(closing_delimiter));
        if self.consume(closing_delimiter) {
            code.extend_from_slice(closing_delimiter);
        }
        code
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
        Err(self.error(&[custom_message
            .unwrap_or(b"Expected component name when resolving the \"<twig:\" syntax.")]))
    }

    /// `consumeDynamicComponentName()`: the expression and whether it is
    /// dynamic.
    fn consume_dynamic_component_name(&mut self) -> Result<Option<(Vec<u8>, bool)>, Error> {
        let saved_position = self.position;

        self.consume_whitespace();

        let mut is_dynamic = if self.consume(b":is=") {
            true
        } else if self.consume(b"is=") {
            false
        } else {
            self.position = saved_position;
            return Ok(None);
        };

        let quote = self.consume_char(Some(b"'\""))?;
        let mut expression = self.consume_until(&[quote]);
        self.expect_and_consume_char(quote)?;

        if expression.is_empty() {
            return Err(self.error(&[
                b"The \"",
                if is_dynamic { b":is" } else { b"is" },
                b"\" attribute of \"<twig:component>\" must not be empty",
            ]));
        }

        if !is_dynamic && expression.starts_with(b"{{") && expression.ends_with(b"}}") {
            // substr($expr, 2, -2): empty when the braces overlap
            let inner = expression
                .get(2..expression.len().saturating_sub(2))
                .unwrap_or_default();
            expression = trim(inner).to_vec();
            if expression.is_empty() {
                return Err(self
                    .error(&[b"The \"is\" attribute of \"<twig:component>\" must not be empty."]));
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
                let spread = self.consume_twig_expression_content(b"}}");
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
            // <twig:component :someProp> -> someProp: someProp
            if !self.check(b"=") {
                self.consume_whitespace();
                if is_attribute_dynamic {
                    // `/^[A-Za-z_][A-Za-z0-9_]*$/`
                    if key[0].is_ascii_digit()
                        || !key.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    {
                        return Err(self.error(&[
                            b"Expected \"=\" after \":",
                            &key,
                            b"\" when parsing the \"<twig:",
                            component_name,
                            b"\" syntax.",
                        ]));
                    }
                    attributes.push([key.as_slice(), b": ", &key].concat());
                    continue;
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
            return Err(self.error(&[b"Unexpected end of input."]));
        };
        if let Some(valid) = valid_chars
            && !valid.contains(&char)
        {
            return Err(self.error(&[
                b"Expected one of [.",
                valid,
                b"] but found '",
                &[char],
                b"'.",
            ]));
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
            None => Err(self.error(&[
                b"Expected '",
                &[char],
                b"' but reached the end of the file.",
            ])),
            Some(&found) if found != char => {
                Err(self.error(&[b"Expected '", &[char], b"' but found '", &[found], b"'."]))
            }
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

    /// `consumeTwigExpressionContent()`: the body of `{{ }}` or `{% %}`.
    ///
    /// Strings and `#` comments are skipped, and the closing delimiter only
    /// counts outside of hashes, so that the `}}` of `{a: {b: 1}}` does not
    /// end the expression early.
    fn consume_twig_expression_content(&mut self, closing_delimiter: &[u8]) -> Vec<u8> {
        let start = self.position;
        let stop = [b'"', b'\'', b'#', b'{', b'}', closing_delimiter[0]];
        let mut open_hashes = 0_usize;
        loop {
            self.position += span(self.rest(), |b| !stop.contains(&b));
            let Some(&char) = self.input.get(self.position) else {
                break;
            };
            if open_hashes == 0 && self.check(closing_delimiter) {
                break;
            }
            match char {
                b'\'' | b'"' => {
                    self.skip_string_literal(char);
                    continue;
                }
                b'#' => {
                    self.consume_until(b"\n");
                    continue;
                }
                b'{' => open_hashes += 1,
                b'}' => open_hashes = open_hashes.saturating_sub(1),
                _ => {}
            }
            self.position += 1;
        }
        self.input[start..self.position].to_vec()
    }

    /// `skipStringLiteral()`.
    fn skip_string_literal(&mut self, quote: u8) {
        self.position += 1; // opening quote
        while let Some(&char) = self.input.get(self.position) {
            if char == b'\\' && self.position + 1 < self.input.len() {
                self.position += 2;
                continue;
            }
            self.position += 1;
            if char == quote {
                return;
            }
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
            if self.consume(b"{{") {
                // mark any previous static text as complete: push into parts
                if !current_part.is_empty() {
                    parts.push(quote_static_text(&current_part));
                    current_part.clear();
                }
                // consume the entire {{ }} block
                self.consume_whitespace();
                let expression = self.consume_twig_expression_content(b"}}");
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
            parts.push(quote_static_text(&current_part));
        }
        Ok(parts.join(b"~".as_slice()))
    }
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
