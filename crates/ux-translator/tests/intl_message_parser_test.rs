//! Port of symfony/ux-translator tests/Intl/IntlMessageParserTest.php.
//!
//! The expected ASTs are what PHP's `IntlMessageParser::parse()` gives
//! (`tests/data/intl_message_parser.json`, `scripts/record.sh
//! translator-intl`): upstream's cases (where the recording also checks
//! that PHP's result equals upstream's expected array) and more messages
//! that take the other paths of the parser.
//!
//! Upstream: symfony/ux-translator tests/Intl/IntlMessageParserTest.php

use std::sync::LazyLock;

use rstest::{fixture, rstest};
use serde_json::{Map, Value, json};
use symfony_ux_translator::error::Error;
use symfony_ux_translator::intl::intl_message_parser::{
    Element, IntlMessageParser, ParseError, PluralOrSelectOption, Style,
};
use symfony_ux_translator::intl::location::Location;
use symfony_ux_translator::intl::position::Position;
use symfony_ux_translator::intl::{skeleton_type, types};

/// The recording, by case name.
static RECORDED: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("data/intl_message_parser.json")).expect("recording");
    cases
        .into_iter()
        .map(|case| (case["name"].as_str().expect("name").to_owned(), case))
        .collect()
});

/// The recorded case `name`.
#[fixture]
fn recorded(#[default("")] name: &str) -> &'static Value {
    RECORDED.get(name).expect("a recorded case")
}

/// `json_encode()` of a Location.
fn location(location: &Location) -> Value {
    let position = |p: &Position| json!({"offset": p.offset, "line": p.line, "column": p.column});
    json!({"start": position(&location.start), "end": position(&location.end)})
}

/// `json_encode()` of a style.
fn style(style: Option<&Style>) -> Value {
    match style {
        None => Value::Null,
        Some(Style::Text(text)) => json!(text),
        Some(Style::NumberSkeleton { location: at }) => json!({
            "type": skeleton_type::NUMBER, "tokens": [], "location": location(at), "parsedOptions": [],
        }),
        Some(Style::DateTimeSkeleton {
            pattern,
            location: at,
        }) => json!({
            "type": skeleton_type::DATE_TIME, "pattern": pattern, "location": location(at), "parsedOptions": [],
        }),
    }
}

/// `json_encode()` of the options of a plural or select argument.
fn options(options: &[(String, PluralOrSelectOption)]) -> Value {
    Value::Object(
        options
            .iter()
            .map(|(key, option)| {
                (
                    key.clone(),
                    json!({"value": elements(&option.value), "location": location(&option.location)}),
                )
            })
            .collect(),
    )
}

/// `json_encode()` of the parsed nodes.
fn elements(elements: &[Element]) -> Value {
    Value::Array(elements.iter().map(element).collect())
}

/// `json_encode()` of one node.
fn element(element: &Element) -> Value {
    match element {
        Element::Literal {
            value,
            location: at,
        } => {
            json!({"type": types::LITERAL, "value": value, "location": location(at)})
        }
        Element::Argument {
            value,
            location: at,
        } => {
            json!({"type": types::ARGUMENT, "value": value, "location": location(at)})
        }
        Element::Number {
            value,
            location: at,
            style: s,
        } => {
            json!({"type": types::NUMBER, "value": value, "location": location(at), "style": style(s.as_ref())})
        }
        Element::Date {
            value,
            location: at,
            style: s,
        } => {
            json!({"type": types::DATE, "value": value, "location": location(at), "style": style(s.as_ref())})
        }
        Element::Time {
            value,
            location: at,
            style: s,
        } => {
            json!({"type": types::TIME, "value": value, "location": location(at), "style": style(s.as_ref())})
        }
        Element::Select {
            value,
            options: o,
            location: at,
        } => {
            json!({"type": types::SELECT, "value": value, "options": options(o), "location": location(at)})
        }
        Element::Plural {
            value,
            offset,
            options: o,
            plural_type,
            location: at,
        } => json!({
            "type": types::PLURAL, "value": value, "offset": offset, "options": options(o),
            "pluralType": plural_type.as_str(), "location": location(at),
        }),
        Element::Pound { location: at } => json!({"type": types::POUND, "location": location(at)}),
    }
}

/// The recording's entry for what `parse()` gives or throws. PHP adds
/// to a `TypeError` where the call was (`, called in FILE on line N`),
/// which the port leaves out.
fn outcome(parsed: Result<Result<Vec<Element>, ParseError>, Error>) -> Value {
    match parsed {
        Ok(Ok(nodes)) => json!({"result": {"val": elements(&nodes), "err": null}}),
        Ok(Err(error)) => json!({"result": {"val": null, "err": {
            "kind": error.kind, "location": location(&error.location), "message": error.message,
        }}}),
        Err(thrown) => json!({"thrown": {"class": thrown.class, "message": thrown.message}}),
    }
}

/// The recorded outcome, without the `called in` part of a `TypeError`.
fn recorded_outcome(case: &Value) -> Value {
    let mut case = case.clone();
    let map = case.as_object_mut().expect("an object");
    map.remove("name");
    map.remove("message");
    map.remove("equals_expected");
    if let Some(message) = map
        .get_mut("thrown")
        .and_then(|thrown| thrown.get_mut("message"))
        && let Some((head, _)) = message.as_str().and_then(|m| m.split_once(", called in "))
    {
        *message = json!(head);
    }
    case
}

/// The message of a recorded case (JSON has it as UTF-8, with U+FFFD for
/// the invalid bytes of `invalid utf8`).
fn message(case: &Value) -> Vec<u8> {
    if case["name"] == "invalid utf8" {
        return b"a\xff{b}".to_vec();
    }
    case["message"]
        .as_str()
        .expect("message")
        .as_bytes()
        .to_vec()
}

/// `testIntlMessageParser` (with `provideParse`) and
/// `testParseWithUnclosedBracket`: PHP's AST equals upstream's
/// expected one, and the port gives PHP's AST.
#[rstest]
#[case::no_parameters("no parameters")]
#[case::with_emoji("with emoji")]
#[case::with_an_emoji_before_a_parameter("with an emoji before a parameter")]
#[case::with_a_zero_in_a_literal("with a zero in a literal")]
#[case::with_an_accented_parameter_name("with an accented parameter name")]
#[case::with_html("with HTML")]
#[case::one_parameter("one parameter")]
#[case::multiples_parameters("multiples parameters")]
#[case::plural("plural")]
#[case::many_parameters_plural_select_with_html("many parameters, plural, select, with HTML")]
#[case::unclosed_bracket("unclosed bracket")]
fn test_intl_message_parser(#[case] name: &str) {
    let case = recorded(name);
    assert_eq!(
        (
            true,
            outcome(IntlMessageParser::new(&message(case)).parse())
        ),
        (case["equals_expected"] == true, recorded_outcome(case)),
    );
}

/// More messages: the port gives what PHP gives or throws.
#[rstest]
#[case::number("number")]
#[case::number_style("number style")]
#[case::number_skeleton("number skeleton")]
#[case::date("date")]
#[case::date_style("date style")]
#[case::date_skeleton("date skeleton")]
#[case::time_skeleton("time skeleton")]
#[case::empty_style("empty style")]
#[case::select("select")]
#[case::select_numeric_keys("select numeric keys")]
#[case::plural_offset("plural offset")]
#[case::selectordinal("selectordinal")]
#[case::nested("nested")]
#[case::escaped_braces("escaped braces")]
#[case::quote_in_plural("quote in plural")]
#[case::apostrophe_alone("apostrophe alone")]
#[case::tags("tags")]
#[case::left_angle("left angle")]
#[case::multi_line("multi line")]
#[case::emoji_argument("emoji argument")]
#[case::combining_marks("combining marks")]
#[case::zero_identifier("zero identifier")]
#[case::numeric_identifier("numeric identifier")]
#[case::empty_argument("empty argument")]
#[case::space_argument("space argument")]
#[case::unclosed_argument("unclosed argument")]
#[case::unclosed_argument_space("unclosed argument space")]
#[case::bad_type("bad type")]
#[case::missing_type("missing type")]
#[case::missing_other("missing other")]
#[case::missing_other_select("missing other select")]
#[case::duplicate_selector("duplicate selector")]
#[case::bad_offset("bad offset")]
#[case::offset_no_colon("offset no colon")]
#[case::offset_overflow("offset overflow")]
#[case::plural_no_options("plural no options")]
#[case::plural_option_no_brace("plural option no brace")]
#[case::plural_unclosed_option("plural unclosed option")]
#[case::unclosed_style_quote("unclosed style quote")]
#[case::unmatched_closing_brace("unmatched closing brace")]
#[case::pound_outside_plural("pound outside plural")]
#[case::invalid_utf8("invalid utf8")]
#[case::empty("empty")]
#[case::only_spaces("only spaces")]
fn the_parse_is_the_one_php_gives(#[case] name: &str) {
    let case = recorded(name);
    assert_eq!(
        outcome(IntlMessageParser::new(&message(case)).parse()),
        recorded_outcome(case),
    );
}
