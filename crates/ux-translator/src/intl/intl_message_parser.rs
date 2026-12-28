//! Port of `Symfony\UX\Translator\Intl\IntlMessageParser`: the ICU
//! `MessageFormat` parser upstream adapted from `FormatJS`'s
//! `icu-messageformat-parser`.
//!
//! The parser walks the message's grapheme clusters (`s($message)`, a
//! `UnicodeString`): offsets count clusters, and a cluster reads as its
//! first code point (`codePointsAt($offset)[0]`). Tags are never parsed
//! (`$ignoreTag` is always true), so `<` is literal text.
//!
//! PHP's result is `['val' => ..., 'err' => null]` or `['val' => null,
//! 'err' => [...]]`: here [`IntlMessageParser::parse`] gives the nodes or
//! a [`ParseError`]. What PHP throws (an out-of-bound read, a message
//! that is not UTF-8) is an [`Error`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/Intl/IntlMessageParser.php

use symfony_string::UnicodeString;
use symfony_string::abstract_string::AbstractString;
use unicode_segmentation::UnicodeSegmentation as _;

use crate::error::Error;
use crate::intl::location::Location;
use crate::intl::position::Position;
use crate::intl::{error_kind, utils};

/// `IntlMessageParser::class`.
pub const CLASS: &str = "Symfony\\UX\\Translator\\Intl\\IntlMessageParser";

/// A node of a parsed message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Element {
    /// `['type' => Type::LITERAL, 'value' => ..., 'location' => ...]`.
    Literal {
        /// `'value'`.
        value: String,
        /// `'location'`.
        location: Location,
    },
    /// `['type' => Type::ARGUMENT, ...]`: `{name}`.
    Argument {
        /// `'value'`.
        value: String,
        /// `'location'`.
        location: Location,
    },
    /// `['type' => Type::NUMBER, ..., 'style' => ...]`: `{name, number}`.
    Number {
        /// `'value'`.
        value: String,
        /// `'location'`.
        location: Location,
        /// `'style'` (`null` when none).
        style: Option<Style>,
    },
    /// `['type' => Type::DATE, ...]`: `{name, date}`.
    Date {
        /// `'value'`.
        value: String,
        /// `'location'`.
        location: Location,
        /// `'style'` (`null` when none).
        style: Option<Style>,
    },
    /// `['type' => Type::TIME, ...]`: `{name, time}`.
    Time {
        /// `'value'`.
        value: String,
        /// `'location'`.
        location: Location,
        /// `'style'` (`null` when none).
        style: Option<Style>,
    },
    /// `['type' => Type::SELECT, 'value', 'options', 'location']`.
    Select {
        /// `'value'`.
        value: String,
        /// `'options'`, in source order.
        options: Vec<(String, PluralOrSelectOption)>,
        /// `'location'`.
        location: Location,
    },
    /// `['type' => Type::PLURAL, 'value', 'offset', 'options',
    /// 'pluralType', 'location']`.
    Plural {
        /// `'value'`.
        value: String,
        /// `'offset'`.
        offset: i64,
        /// `'options'`, in source order.
        options: Vec<(String, PluralOrSelectOption)>,
        /// `'pluralType'`.
        plural_type: PluralType,
        /// `'location'`.
        location: Location,
    },
    /// `['type' => Type::POUND, 'location' => ...]`: `#` in a plural.
    Pound {
        /// `'location'`.
        location: Location,
    },
}

/// The `style` of a number, date or time argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Style {
    /// A regular style (`{n, number, percent}`): the string.
    Text(String),
    /// `['type' => Type::NUMBER, 'tokens' => [], 'location' => ...,
    /// 'parsedOptions' => []]`: a number skeleton (`::...`), not parsed.
    NumberSkeleton {
        /// `'location'`.
        location: Location,
    },
    /// `['type' => SkeletonType::DATE_TIME, 'pattern' => ..., 'location'
    /// => ..., 'parsedOptions' => []]`: a date or time skeleton.
    DateTimeSkeleton {
        /// `'pattern'`.
        pattern: String,
        /// `'location'`.
        location: Location,
    },
}

/// `'pluralType'`: `cardinal` (`plural`) or `ordinal` (`selectordinal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluralType {
    /// `plural`.
    Cardinal,
    /// `selectordinal`.
    Ordinal,
}

impl PluralType {
    /// The PHP string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cardinal => "cardinal",
            Self::Ordinal => "ordinal",
        }
    }
}

/// `['value' => $nodes, 'location' => ...]`: an option of a plural or
/// select argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralOrSelectOption {
    /// `'value'`.
    pub value: Vec<Element>,
    /// `'location'`.
    pub location: Location,
}

/// `['kind' => ErrorKind::*, 'location' => ..., 'message' => ...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// `'kind'`: an `ErrorKind` constant.
    pub kind: &'static str,
    /// `'location'`.
    pub location: Location,
    /// `'message'`: the part of the message at the error.
    pub message: String,
}

/// What a parse step gives: its value, an error result, or a throw.
type Step<T> = Result<Result<T, ParseError>, Error>;

/// `final class IntlMessageParser`.
#[derive(Debug, Clone)]
pub struct IntlMessageParser {
    /// `s($message)`; `None` when the message is not UTF-8 (a
    /// `ByteString`, which has no `codePointsAt()`).
    message: Option<UnicodeString>,
    /// The message, as `$this->message->toString()` gives it.
    text: Vec<u8>,
    message_length: i64,
    /// `$codePoints`: the first code point of each grapheme cluster, by
    /// the offsets the parser walks on (none for a `ByteString`).
    code_points: Vec<u32>,
    position: Position,
    requires_other_clause: bool,
}

/// `\Exception` with `message`.
fn exception(message: String) -> Error {
    Error::new("Exception", message)
}

impl IntlMessageParser {
    /// `new IntlMessageParser($message)`.
    #[must_use]
    pub fn new(message: &[u8]) -> Self {
        let unicode = UnicodeString::from_bytes(message).ok();
        let text = unicode
            .as_ref()
            .map_or_else(|| message.to_vec(), |s| s.as_bytes().to_vec());
        // ByteString::length() is strlen()
        let message_length = unicode
            .as_ref()
            .map_or(message.len(), AbstractString::length);
        // A UnicodeString normalizes its content, and every offset below refers to that form.
        let code_points = unicode
            .as_ref()
            .and_then(|_| str::from_utf8(&text).ok())
            .map_or_default(|text| {
                text.graphemes(true)
                    .filter_map(|cluster| cluster.chars().next())
                    .map(u32::from)
                    .collect()
            });
        Self {
            message: unicode,
            code_points,
            text,
            message_length: i64::try_from(message_length).unwrap_or(i64::MAX),
            position: Position::new(0, 1, 1),
            requires_other_clause: true,
        }
    }

    /// `parse()`.
    ///
    /// # Errors
    ///
    /// What PHP throws while it parses: `Error` for a message that is not
    /// UTF-8, `TypeError` for an unclosed quote in an argument style.
    pub fn parse(&mut self) -> Result<Result<Vec<Element>, ParseError>, Error> {
        self.parse_message(0, "", false)
    }

    /// `parseMessage($nestingLevel, $parentArgType, $expectingCloseTag)`.
    fn parse_message(
        &mut self,
        nesting_level: i64,
        parent_arg_type: &str,
        expecting_close_tag: bool,
    ) -> Step<Vec<Element>> {
        let mut elements = Vec::new();

        while !self.is_eof() {
            let char = self.char()?;
            if 123 == char
            /* `{` */
            {
                match self.parse_argument(nesting_level, expecting_close_tag)? {
                    Ok(element) => elements.push(element),
                    Err(error) => return Ok(Err(error)),
                }
            } else if 125 == char /* `}` */ && nesting_level > 0 {
                break;
            } else if 35 == char /* `#` */
                && ("plural" == parent_arg_type || "selectordinal" == parent_arg_type)
            {
                let position = self.position;
                self.bump()?;
                elements.push(Element::Pound {
                    location: Location::new(position, self.position),
                });
            } else {
                // `$this->ignoreTag` is always true: a `<` is text.
                elements.push(self.parse_literal(nesting_level, parent_arg_type)?);
            }
        }

        Ok(Ok(elements))
    }

    /// `parseLiteral($nestingLevel, $parentArgType)`.
    fn parse_literal(
        &mut self,
        nesting_level: i64,
        parent_arg_type: &str,
    ) -> Result<Element, Error> {
        let start = self.position;

        let mut value = String::new();
        loop {
            if let Some(quoted) = self.try_parse_quote(parent_arg_type)?
                && !quoted.is_empty()
            {
                value.push_str(&quoted);
                continue;
            }

            if let Some(unquoted) = self.try_parse_unquoted(nesting_level, parent_arg_type) {
                value.push_str(&unquoted);
                continue;
            }

            if let Some(left_angle) = self.try_parse_left_angle_bracket()? {
                value.push_str(&left_angle);
                continue;
            }

            break;
        }

        Ok(Element::Literal {
            value,
            location: Location::new(start, self.position),
        })
    }

    /// `tryParseLeftAngleBracket()`: with `$ignoreTag`, a `<` is text.
    fn try_parse_left_angle_bracket(&mut self) -> Result<Option<String>, Error> {
        if !self.is_eof() && 60 == self.char()? {
            self.bump()?; // `<`

            return Ok(Some("<".to_owned()));
        }

        Ok(None)
    }

    /// `tryParseQuote($parentArgType)`: an apostrophe quotes the text after
    /// it only before a character that needs quoting.
    fn try_parse_quote(&mut self, parent_arg_type: &str) -> Result<Option<String>, Error> {
        if self.is_eof() || 39 != self.char()?
        /* `'` */
        {
            return Ok(None);
        }

        // Parse escaped char following the apostrophe, or early return if there is no escaped char.
        // Check if is valid escaped character
        match self.peek()? {
            Some(39 /* `'` */) => {
                // double quote, should return as a single quote.
                self.bump()?;

                self.bump()?;

                return Ok(Some("'".to_owned()));
            }
            // '{', '<', '>', '}'
            Some(123 | 60 | 62 | 125) => {}
            // '#'
            Some(35) if "plural" == parent_arg_type || "selectordinal" == parent_arg_type => {}
            _ => return Ok(None),
        }

        self.bump()?; // apostrophe
        let mut code_points = vec![self.char()?]; // escaped char
        self.bump()?;

        // read chars until the optional closing apostrophe is found
        while !self.is_eof() {
            let ch = self.char()?;
            if 39 == ch
            /* `'` */
            {
                if Some(39) == self.peek()?
                /* `'` */
                {
                    code_points.push(39);
                    // Bump one more time because we need to skip 2 characters.
                    self.bump()?;
                } else {
                    // Optional closing apostrophe.
                    self.bump()?;
                    break;
                }
            } else {
                code_points.push(ch);
            }
            self.bump()?;
        }

        Ok(Some(utils::from_code_point(&code_points)))
    }

    /// `tryParseUnquoted($nestingLevel, $parentArgType)`: the text up to
    /// the next character that the parser reads on its own.
    fn try_parse_unquoted(&mut self, nesting_level: i64, parent_arg_type: &str) -> Option<String> {
        let start = usize::try_from(self.position.offset).unwrap_or(usize::MAX);
        let stops_at_pound = matches!(parent_arg_type, "plural" | "selectordinal");
        let rest = self.code_points.get(start..).unwrap_or_default();
        let length = rest
            .iter()
            .enumerate()
            .position(|(index, &ch)| {
                60 == ch /* `<` */
                    || 123 == ch /* `{` */
                    || (stops_at_pound && 35 == ch/* `#` */)
                    || (125 == ch /* `}` */ && nesting_level > 0)
                    // The caller already declined to parse a quote at the first character.
                    || (39 == ch /* `'` */ && index > 0)
            })
            .unwrap_or(rest.len());
        if length == 0 {
            return None;
        }

        let unquoted = &rest[..length];
        for &ch in unquoted {
            self.position.advance(ch);
        }

        Some(utils::from_code_point(unquoted))
    }

    /// `parseArgument($nestingLevel, $expectingCloseTag)`.
    fn parse_argument(&mut self, nesting_level: i64, expecting_close_tag: bool) -> Step<Element> {
        let opening_brace_position = self.position;
        self.bump()?; // `{`

        self.bump_space()?;

        if self.is_eof() {
            return Ok(Err(self.error(
                error_kind::EXPECT_ARGUMENT_CLOSING_BRACE,
                Location::new(opening_brace_position, self.position),
            )));
        }

        if 125 == self.char()?
        /* `}` */
        {
            self.bump()?;

            return Ok(Err(self.error(
                error_kind::EMPTY_ARGUMENT,
                Location::new(opening_brace_position, self.position),
            )));
        }

        // argument name
        let value = self.parse_identifier_if_possible()?.0;
        if value.is_empty() {
            return Ok(Err(self.error(
                error_kind::MALFORMED_ARGUMENT,
                Location::new(opening_brace_position, self.position),
            )));
        }

        self.bump_space()?;

        if self.is_eof() {
            return Ok(Err(self.error(
                error_kind::EXPECT_ARGUMENT_CLOSING_BRACE,
                Location::new(opening_brace_position, self.position),
            )));
        }

        match self.char()? {
            // Simple argument: `{name}`
            125 /* `}` */ => {
                self.bump()?; // `}`

                Ok(Ok(Element::Argument {
                    value,
                    location: Location::new(opening_brace_position, self.position),
                }))
            }

            // Argument with options: `{name, format, ...}`
            44 /* `,` */ => {
                self.bump()?; // `,`
                self.bump_space()?;

                if self.is_eof() {
                    return Ok(Err(self.error(
                        error_kind::EXPECT_ARGUMENT_CLOSING_BRACE,
                        Location::new(opening_brace_position, self.position),
                    )));
                }

                self.parse_argument_options(
                    nesting_level,
                    expecting_close_tag,
                    value,
                    opening_brace_position,
                )
            }

            _ => Ok(Err(self.error(
                error_kind::MALFORMED_ARGUMENT,
                Location::new(opening_brace_position, self.position),
            ))),
        }
    }

    /// `parseIdentifierIfPossible()`: advances to the end of the
    /// identifier at the current position, if any; `['value' => ...,
    /// 'location' => ...]`.
    fn parse_identifier_if_possible(&mut self) -> Result<(String, Location), Error> {
        let starting_position = self.position;

        let start_offset = self.position.offset;
        if self.message.is_none() {
            return Err(undefined_code_points_at());
        }
        let mut offset = start_offset;
        let mut code_points = Vec::new();
        while let Some(code) = self.code_point(offset) {
            if utils::is_white_space(code) || utils::is_pattern_syntax(code) {
                break;
            }

            code_points.push(code);
            offset += if code >= 0x10000 { 2 } else { 1 };
        }

        let value = utils::from_code_point(&code_points);
        let end_offset =
            start_offset + i64::try_from(UnicodeString::new(&value).length()).unwrap_or(i64::MAX);

        self.bump_to(end_offset)?;

        let location = Location::new(starting_position, self.position);

        Ok((value, location))
    }

    /// `parseArgumentOptions($nestingLevel, $expectingCloseTag, $value,
    /// $openingBracePosition)`.
    #[expect(
        clippy::too_many_lines,
        reason = "upstream's method, one branch per argument type"
    )]
    fn parse_argument_options(
        &mut self,
        nesting_level: i64,
        expecting_close_tag: bool,
        value: String,
        opening_brace_position: Position,
    ) -> Step<Element> {
        // Parse this range:
        // {name, type, style}
        //        ^---^
        let type_start_position = self.position;
        let arg_type = self.parse_identifier_if_possible()?.0;
        let type_end_position = self.position;

        match arg_type.as_str() {
            "" => {
                // Expecting a style string number, date, time, plural, selectordinal, or select.
                Ok(Err(self.error(
                    error_kind::EXPECT_ARGUMENT_TYPE,
                    Location::new(type_start_position, type_end_position),
                )))
            }
            "number" | "date" | "time" => {
                // Parse this range:
                // {name, number, style}
                //              ^-------^
                self.bump_space()?;
                let style_and_location: Option<(String, Location)> = if self.bump_if(',')? {
                    self.bump_space()?;

                    let style_start_position = self.position;
                    let result = match self.parse_simple_arg_style_if_possible()? {
                        Ok(result) => result,
                        Err(error) => return Ok(Err(error)),
                    };
                    let style = UnicodeString::new(&result)
                        .trim_end(None)
                        .map_err(|e| Error::new("InvalidArgumentException", e.to_string()))?;

                    if 0 == style.length() {
                        return Ok(Err(self.error(
                            error_kind::EXPECT_ARGUMENT_STYLE,
                            Location::new(self.position, self.position),
                        )));
                    }

                    let style_location = Location::new(style_start_position, self.position);
                    Some((style.as_str().to_owned(), style_location))
                } else {
                    None
                };

                if let Err(error) = self.try_parse_argument_close(opening_brace_position)? {
                    return Ok(Err(error));
                }

                let location = Location::new(opening_brace_position, self.position);

                // Extract style or skeleton
                if let Some((style, style_location)) = &style_and_location
                    && UnicodeString::new(style).starts_with_str(b"::")
                {
                    // Skeleton starts with `::`.
                    let skeleton = UnicodeString::new(style)
                        .slice(2, None)
                        .trim_start(None)
                        .map_err(|e| Error::new("InvalidArgumentException", e.to_string()))?
                        .as_str()
                        .to_owned();

                    if "number" == arg_type {
                        return Ok(Ok(Element::Number {
                            value,
                            location,
                            style: Some(Self::parse_number_skeleton_from_string(
                                &skeleton,
                                *style_location,
                            )),
                        }));
                    }

                    if 0 == UnicodeString::new(&skeleton).length() {
                        return Ok(Err(
                            self.error(error_kind::EXPECT_DATE_TIME_SKELETON, location)
                        ));
                    }

                    let style = Some(Style::DateTimeSkeleton {
                        pattern: skeleton,
                        location: *style_location,
                    });

                    return Ok(Ok(if "date" == arg_type {
                        Element::Date {
                            value,
                            location,
                            style,
                        }
                    } else {
                        Element::Time {
                            value,
                            location,
                            style,
                        }
                    }));
                }

                // Regular style or no style.
                let style = style_and_location.map(|(style, _)| Style::Text(style));
                Ok(Ok(match arg_type.as_str() {
                    "number" => Element::Number {
                        value,
                        location,
                        style,
                    },
                    "date" => Element::Date {
                        value,
                        location,
                        style,
                    },
                    _ => Element::Time {
                        value,
                        location,
                        style,
                    },
                }))
            }
            "plural" | "selectordinal" | "select" => {
                // Parse this range:
                // {name, plural, options}
                //              ^---------^
                let type_end_position = self.position;
                self.bump_space()?;

                if !self.bump_if(',')? {
                    return Ok(Err(self.error(
                        error_kind::EXPECT_SELECT_ARGUMENT_OPTIONS,
                        Location::new(type_end_position, type_end_position),
                    )));
                }
                self.bump_space()?;

                // Parse offset:
                // {name, plural, offset:1, options}
                //                ^-----^
                //
                // or the first option:
                //
                // {name, plural, one {...} other {...}}
                //                ^--^
                let mut identifier_and_location = self.parse_identifier_if_possible()?;

                let plural_offset = if "select" != arg_type && "offset" == identifier_and_location.0
                {
                    if !self.bump_if(':')? {
                        return Ok(Err(self.error(
                            error_kind::EXPECT_PLURAL_ARGUMENT_OFFSET_VALUE,
                            Location::new(self.position, self.position),
                        )));
                    }
                    self.bump_space()?;
                    let result = match self.try_parse_decimal_integer(
                        error_kind::EXPECT_PLURAL_ARGUMENT_OFFSET_VALUE,
                        error_kind::INVALID_PLURAL_ARGUMENT_OFFSET_VALUE,
                    )? {
                        Ok(result) => result,
                        Err(error) => return Ok(Err(error)),
                    };

                    // Parse another identifier for option parsing
                    self.bump_space()?;
                    identifier_and_location = self.parse_identifier_if_possible()?;

                    result
                } else {
                    0
                };

                let options = match self.try_parse_plural_or_select_options(
                    nesting_level,
                    &arg_type,
                    expecting_close_tag,
                    identifier_and_location,
                )? {
                    Ok(options) => options,
                    Err(error) => return Ok(Err(error)),
                };

                if let Err(error) = self.try_parse_argument_close(opening_brace_position)? {
                    return Ok(Err(error));
                }

                let location = Location::new(opening_brace_position, self.position);

                if "select" == arg_type {
                    return Ok(Ok(Element::Select {
                        value,
                        options,
                        location,
                    }));
                }

                Ok(Ok(Element::Plural {
                    value,
                    offset: plural_offset,
                    options,
                    plural_type: if "plural" == arg_type {
                        PluralType::Cardinal
                    } else {
                        PluralType::Ordinal
                    },
                    location,
                }))
            }
            _ => Ok(Err(self.error(
                error_kind::INVALID_ARGUMENT_TYPE,
                Location::new(type_start_position, type_end_position),
            ))),
        }
    }

    /// `tryParseArgumentClose($openingBracePosition)`.
    fn try_parse_argument_close(&mut self, opening_brace_position: Position) -> Step<()> {
        // Parse: {value, number, ::currency/GBP }
        //
        if self.is_eof() || 125 != self.char()?
        /* `}` */
        {
            return Ok(Err(self.error(
                error_kind::EXPECT_ARGUMENT_CLOSING_BRACE,
                Location::new(opening_brace_position, self.position),
            )));
        }
        self.bump()?; // `}`

        Ok(Ok(()))
    }

    /// `parseSimpleArgStyleIfPossible()`.
    fn parse_simple_arg_style_if_possible(&mut self) -> Step<String> {
        let mut nested_braces = 0;

        let start_position = self.position;
        while !self.is_eof() {
            let ch = self.char()?;
            match ch {
                39 /* `'` */ => {
                    // Treat apostrophe as quoting but include it in the style part.
                    // Find the end of the quoted literal text.
                    self.bump()?;

                    // `if (!$this->bumpUntil("'"))`: bumpUntil() never
                    // returns false (a missing quote throws), so
                    // UNCLOSED_QUOTE_IN_ARGUMENT_STYLE is never returned.
                    self.bump_until("'")?;
                    self.bump()?;
                }

                123 /* `{` */ => {
                    nested_braces += 1;
                    self.bump()?;
                }

                125 /* `}` */ => {
                    if nested_braces > 0 {
                        nested_braces -= 1;
                    } else {
                        return Ok(Ok(self.slice_from(start_position)));
                    }
                }

                _ => {
                    self.bump()?;
                }
            }
        }

        Ok(Ok(self.slice_from(start_position)))
    }

    /// `$this->message->slice($start->offset, $this->position->offset -
    /// $start->offset)->toString()`.
    fn slice_from(&self, start: Position) -> String {
        self.message.as_ref().map_or_else(String::new, |message| {
            message
                .slice(start.offset, Some(self.position.offset - start.offset))
                .as_str()
                .to_owned()
        })
    }

    /// `parseNumberSkeletonFromString($skeleton, $location)`: the tokens
    /// are not parsed.
    const fn parse_number_skeleton_from_string(_skeleton: &str, location: Location) -> Style {
        Style::NumberSkeleton { location }
    }

    /// `tryParsePluralOrSelectOptions($nestingLevel, $parentArgType,
    /// $expectCloseTag, $parsedFirstIdentifier)`.
    fn try_parse_plural_or_select_options(
        &mut self,
        nesting_level: i64,
        parent_arg_type: &str,
        expect_close_tag: bool,
        parsed_first_identifier: (String, Location),
    ) -> Step<Vec<(String, PluralOrSelectOption)>> {
        let mut has_other_clause = false;
        let mut options: Vec<(String, PluralOrSelectOption)> = Vec::new();
        let mut parsed_selectors: Vec<String> = Vec::new();
        let (mut selector, mut selector_location) = parsed_first_identifier;

        // Parse:
        // one {one apple}
        // ^--^
        loop {
            if selector.is_empty() {
                let start_position = self.position;
                if "select" != parent_arg_type && self.bump_if('=')? {
                    // Try parse `={number}` selector
                    if let Err(error) = self.try_parse_decimal_integer(
                        error_kind::EXPECT_PLURAL_ARGUMENT_SELECTOR,
                        error_kind::INVALID_PLURAL_ARGUMENT_SELECTOR,
                    )? {
                        return Ok(Err(error));
                    }
                    selector_location = Location::new(start_position, self.position);
                    selector = self.slice_from(start_position);
                } else {
                    break;
                }
            }

            // Duplicate selector clauses
            if parsed_selectors.contains(&selector) {
                return Ok(Err(self.error(
                    if "select" == parent_arg_type {
                        error_kind::DUPLICATE_SELECT_ARGUMENT_SELECTOR
                    } else {
                        error_kind::DUPLICATE_PLURAL_ARGUMENT_SELECTOR
                    },
                    selector_location,
                )));
            }

            if "other" == selector {
                has_other_clause = true;
            }

            // Parse:
            // one {one apple}
            //     ^----------^
            self.bump_space()?;
            let opening_brace_position = self.position;
            if !self.bump_if('{')? {
                return Ok(Err(self.error(
                    if "select" == parent_arg_type {
                        error_kind::EXPECT_SELECT_ARGUMENT_SELECTOR_FRAGMENT
                    } else {
                        error_kind::EXPECT_PLURAL_ARGUMENT_SELECTOR_FRAGMENT
                    },
                    Location::new(self.position, self.position),
                )));
            }

            let fragment =
                match self.parse_message(nesting_level + 1, parent_arg_type, expect_close_tag)? {
                    Ok(fragment) => fragment,
                    Err(error) => return Ok(Err(error)),
                };
            if let Err(error) = self.try_parse_argument_close(opening_brace_position)? {
                return Ok(Err(error));
            }

            // `$options[$selector] = ...`
            let option = PluralOrSelectOption {
                value: fragment,
                location: Location::new(opening_brace_position, self.position),
            };
            match options
                .iter_mut()
                .find(|(key, _)| array_key(key) == array_key(&selector))
            {
                Some(entry) => entry.1 = option,
                None => options.push((selector.clone(), option)),
            }

            // Keep track of the existing selectors
            parsed_selectors.push(selector);

            // Prep next selector clause.
            self.bump_space()?;
            (selector, selector_location) = self.parse_identifier_if_possible()?;
        }

        if options.is_empty() {
            return Ok(Err(self.error(
                if "select" == parent_arg_type {
                    error_kind::EXPECT_SELECT_ARGUMENT_SELECTOR
                } else {
                    error_kind::EXPECT_PLURAL_ARGUMENT_SELECTOR
                },
                Location::new(self.position, self.position),
            )));
        }

        if self.requires_other_clause && !has_other_clause {
            return Ok(Err(self.error(
                error_kind::MISSING_OTHER_CLAUSE,
                Location::new(self.position, self.position),
            )));
        }

        Ok(Ok(options))
    }

    /// `tryParseDecimalInteger($expectNumberError, $invalidNumberError)`.
    fn try_parse_decimal_integer(
        &mut self,
        expect_number_error: &'static str,
        invalid_number_error: &'static str,
    ) -> Step<i64> {
        let mut sign = 1;
        let starting_position = self.position;

        if self.bump_if('+')? {
            // no-op
        } else if self.bump_if('-')? {
            sign = -1;
        }

        let mut has_digits = false;
        // PHP's int, which becomes a float past PHP_INT_MAX.
        let mut decimal: Option<i64> = Some(0);
        while !self.is_eof() {
            let ch = self.char()?;
            if (48..=57).contains(&ch)
            /* `0`..`9` */
            {
                has_digits = true;
                decimal = decimal
                    .and_then(|d| d.checked_mul(10))
                    .and_then(|d| d.checked_add(i64::from(ch - 48)));
                self.bump()?;
            } else {
                break;
            }
        }

        let location = Location::new(starting_position, self.position);

        if !has_digits {
            return Ok(Err(self.error(expect_number_error, location)));
        }

        // Utils::isSafeInteger(): an int (a float past PHP_INT_MAX is not)
        let Some(decimal) = decimal.map(|d| d * sign) else {
            return Ok(Err(self.error(invalid_number_error, location)));
        };

        Ok(Ok(decimal))
    }

    /// `isEOF()`.
    const fn is_eof(&self) -> bool {
        self.position.offset == self.message_length
    }

    /// `char()`: the first code point of the cluster at the current
    /// position.
    fn char(&self) -> Result<u32, Error> {
        let offset = self.position.offset;
        if offset >= self.message_length {
            return Err(Error::new("OutOfBoundsException", String::new()));
        }

        if self.message.is_none() {
            return Err(undefined_code_points_at());
        }
        self.code_point(offset).ok_or_else(|| {
            exception(format!(
                "Offset {offset} is at invalid UTF-16 code unit boundary."
            ))
        })
    }

    /// `$this->codePoints[$offset] ?? null`.
    fn code_point(&self, offset: i64) -> Option<u32> {
        self.code_points.get(usize::try_from(offset).ok()?).copied()
    }

    /// `error($kind, $location)`.
    fn error(&self, kind: &'static str, location: Location) -> ParseError {
        ParseError {
            kind,
            location,
            message: String::from_utf8_lossy(&self.text).into_owned(),
        }
    }

    /// `bump()`: the next cluster.
    fn bump(&mut self) -> Result<(), Error> {
        if self.is_eof() {
            return Ok(());
        }
        let code = self.char()?;
        self.position.advance(code);
        Ok(())
    }

    /// `bumpIf($prefix)`: past `prefix` (one ASCII character) if the
    /// message continues with it.
    fn bump_if(&mut self, prefix: char) -> Result<bool, Error> {
        if self.code_point(self.position.offset) != Some(u32::from(prefix)) {
            return Ok(false);
        }

        self.bump()?;

        Ok(true)
    }

    /// `bumpUntil($pattern)`. `indexOf()` gives `null` when the pattern
    /// is missing, and `null >= 0` is true in PHP: `bumpTo(null)` throws.
    fn bump_until(&mut self, pattern: &str) -> Result<bool, Error> {
        let index = self
            .message
            .as_ref()
            .and_then(|message| message.index_of_str(pattern.as_bytes(), self.position.offset));
        let Some(index) = index else {
            return Err(Error::new(
                "TypeError",
                format!(
                    "{CLASS}::bumpTo(): Argument #1 ($targetOffset) must be of type int, null given"
                ),
            ));
        };
        self.bump_to(i64::try_from(index).unwrap_or(i64::MAX))?;

        Ok(true)
    }

    /// `bumpTo($targetOffset)`: to the offset, or to the end.
    fn bump_to(&mut self, target_offset: i64) -> Result<(), Error> {
        if self.position.offset > target_offset {
            return Err(exception(format!(
                "targetOffset \"{target_offset}\" must be greater than or equal to the current offset {}",
                self.position.offset
            )));
        }

        let target_offset = target_offset.min(self.message_length);
        loop {
            let offset = self.position.offset;
            if offset == target_offset {
                break;
            }
            if offset > target_offset {
                return Err(exception(format!(
                    "targetOffset {target_offset} is at invalid UTF-16 code unit boundary."
                )));
            }

            self.bump()?;
            if self.is_eof() {
                break;
            }
        }
        Ok(())
    }

    /// `bumpSpace()`: past the white space.
    fn bump_space(&mut self) -> Result<(), Error> {
        while !self.is_eof() && utils::is_white_space(self.char()?) {
            self.bump()?;
        }
        Ok(())
    }

    /// `peek()`: the first code point of the next cluster (2 clusters on
    /// after a code point above U+FFFF), without moving.
    fn peek(&self) -> Result<Option<u32>, Error> {
        if self.is_eof() {
            return Ok(None);
        }

        let code = self.char()?;
        Ok(self.code_point(self.position.offset + if code >= 0x10000 { 2 } else { 1 }))
    }
}

/// `Error`: a `ByteString` (a message that is not UTF-8) has no
/// `codePointsAt()`.
fn undefined_code_points_at() -> Error {
    Error::new(
        "Error",
        "Call to undefined method Symfony\\Component\\String\\ByteString::codePointsAt()"
            .to_owned(),
    )
}

/// The PHP array key a string becomes: a decimal integer string is the
/// int.
fn array_key(key: &str) -> Result<i64, &str> {
    let canonical = key
        .strip_prefix('-')
        .unwrap_or(key)
        .bytes()
        .all(|b| b.is_ascii_digit())
        && !key.is_empty()
        && key != "-"
        && !(key.starts_with('0') && key.len() > 1)
        && !key.starts_with("-0");
    if canonical {
        key.parse::<i64>().map_err(|_| key)
    } else {
        Err(key)
    }
}
