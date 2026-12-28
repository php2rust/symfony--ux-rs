//! Port of symfony/ux-translator
//! tests/MessageParameters/Extractor/IntlMessageParametersExtractorTest.php,
//! tests/MessageParameters/Extractor/MessageParametersExtractorTest.php and
//! tests/MessageParameters/Printer/TypeScriptMessageParametersPrinterTest.php.
//!
//! The expected values are what PHP gives (`tests/data/message_parameters.json`,
//! `scripts/record.sh translator-message-parameters`): upstream's data sets
//! (the recording also checks upstream's assertion) and more inputs.
//!
//! Upstream: symfony/ux-translator tests/MessageParameters/Extractor/IntlMessageParametersExtractorTest.php tests/MessageParameters/Extractor/MessageParametersExtractorTest.php tests/MessageParameters/Printer/TypeScriptMessageParametersPrinterTest.php

use std::sync::LazyLock;

use php_value::Key;
use rstest::rstest;
use serde_json::{Value, json};
use symfony_ux_translator::message_parameters::extractor::ExtractorInterface;
use symfony_ux_translator::message_parameters::extractor::intl_message_parameters_extractor::IntlMessageParametersExtractor;
use symfony_ux_translator::message_parameters::extractor::message_parameters_extractor::MessageParametersExtractor;
use symfony_ux_translator::message_parameters::printer::type_script_message_parameters_printer::TypeScriptMessageParametersPrinter;
use symfony_ux_translator::message_parameters::{Parameter, Parameters};

/// The recording.
static RECORDED: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/message_parameters.json")).expect("recording")
});

/// The recorded case `name` of `kind` (`intl`, `message` or `printer`).
fn recorded(kind: &str, name: &str) -> &'static Value {
    RECORDED[kind]
        .as_array()
        .and_then(|cases| cases.iter().find(|case| case["name"] == name))
        .expect("a recorded case")
}

/// A PHP array key as JSON has it.
fn key_json(key: &Key) -> Value {
    match key {
        Key::Int(int) => json!(int),
        Key::Str(string) => json!(String::from_utf8_lossy(string.as_bytes())),
    }
}

/// A PHP array key from JSON.
fn key(value: &Value) -> Key {
    value.as_i64().map_or_else(
        || Key::from(value.as_str().expect("a string key")),
        Key::Int,
    )
}

/// The parameters as the recording lists them: `[key, parameter]` pairs.
fn parameters_json(parameters: &Parameters) -> Value {
    Value::Array(
        parameters
            .iter()
            .map(|(name, parameter)| {
                let parameter = match parameter {
                    Parameter::Number => json!({"type": "number"}),
                    Parameter::Date => json!({"type": "date"}),
                    Parameter::String { values: None } => json!({"type": "string"}),
                    Parameter::String { values: Some(values) } => {
                        json!({"type": "string", "values": values.iter().map(key_json).collect::<Vec<_>>()})
                    }
                };
                json!([key_json(name), parameter])
            })
            .collect(),
    )
}

/// Parameters from the recording's pairs.
fn parameters(pairs: &Value) -> Parameters {
    pairs
        .as_array()
        .expect("pairs")
        .iter()
        .map(|pair| {
            let parameter = match pair[1]["type"].as_str() {
                Some("number") => Parameter::Number,
                Some("date") => Parameter::Date,
                _ => Parameter::String {
                    values: pair[1]["values"]
                        .as_array()
                        .map(|values| values.iter().map(key).collect()),
                },
            };
            (key(&pair[0]), parameter)
        })
        .collect()
}

/// The message of a case (U+FFFD in the JSON stands for the invalid byte
/// of `invalid utf8`).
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

/// What the extractor gives or throws, as the recording has it.
fn extract(extractor: &dyn ExtractorInterface, case: &Value) -> Value {
    match extractor.extract(&message(case)) {
        Ok(parameters) => json!({"parameters": parameters_json(&parameters)}),
        Err(thrown) => json!({"thrown": {"class": thrown.class, "message": thrown.message}}),
    }
}

/// The recorded outcome of an extractor case.
fn recorded_outcome(case: &Value) -> Value {
    case.get("thrown").map_or_else(
        || json!({"parameters": case["parameters"]}),
        |thrown| json!({"thrown": thrown}),
    )
}

/// `IntlMessageParametersExtractorTest::testExtract`.
#[rstest]
#[case::data_set_0("data set #0")]
#[case::data_set_1("data set #1")]
#[case::data_set_2("data set #2")]
#[case::data_set_3("data set #3")]
#[case::data_set_4("data set #4")]
#[case::data_set_5("data set #5")]
#[case::data_set_6("data set #6")]
#[case::data_set_7("data set #7")]
#[case::data_set_8("data set #8")]
#[case::data_set_9("data set #9")]
#[case::data_set_10("data set #10")]
#[case::data_set_11("data set #11")]
#[case::data_set_12("data set #12")]
#[case::data_set_13("data set #13")]
#[case::data_set_14("data set #14")]
fn intl_test_extract(#[case] name: &str) {
    let case = recorded("intl", name);
    assert_eq!(
        (true, extract(&IntlMessageParametersExtractor, case)),
        (case["equals_expected"] == true, recorded_outcome(case)),
    );
}

/// `testExtractTheSameMessageTwice`.
#[test]
fn intl_test_extract_the_same_message_twice() {
    let extractor = IntlMessageParametersExtractor;
    let string = || Parameter::String { values: None };
    let expected = Parameters::from_iter([
        (Key::from("count"), Parameter::Number),
        (Key::from("name"), string()),
    ]);

    for _ in 0..2 {
        assert_eq!(
            Ok(&expected),
            extractor
                .extract(b"{count, plural, other {# for {name}}}")
                .as_ref()
        );
    }
    assert_eq!(
        Ok(Parameters::from_iter([(Key::from("what"), string())])),
        extractor.extract(b"Symfony is {what}!")
    );
}

/// `testExtractAnInvalidMessageTwice`.
#[test]
fn intl_test_extract_an_invalid_message_twice() {
    for _ in 0..2 {
        let error = IntlMessageParametersExtractor
            .extract(b"{count, plural, one {#}")
            .unwrap_err();
        assert_eq!(
            (
                "InvalidArgumentException",
                "The message \"{count, plural, one {#}\" is not a valid Intl message."
            ),
            (error.class.as_str(), error.message.as_str())
        );
    }
}

/// More ICU messages: the port gives what PHP gives or throws.
#[rstest]
#[case::numeric_names("numeric names")]
#[case::same_name_twice("same name twice")]
#[case::time("time")]
#[case::nested_in_plural("nested in plural")]
#[case::no_brace("no brace")]
#[case::invalid("invalid")]
#[case::invalid_utf8("invalid utf8")]
fn intl_extract_is_the_one_php_gives(#[case] name: &str) {
    let case = recorded("intl", name);
    assert_eq!(
        extract(&IntlMessageParametersExtractor, case),
        recorded_outcome(case)
    );
}

/// `MessageParametersExtractorTest::testExtract`.
#[rstest]
#[case::data_set_0("data set #0")]
#[case::data_set_1("data set #1")]
#[case::data_set_2("data set #2")]
#[case::data_set_3("data set #3")]
#[case::data_set_4("data set #4")]
#[case::data_set_5("data set #5")]
#[case::data_set_6("data set #6")]
fn message_test_extract(#[case] name: &str) {
    let case = recorded("message", name);
    assert_eq!(
        (true, extract(&MessageParametersExtractor, case)),
        (case["equals_expected"] == true, recorded_outcome(case)),
    );
}

/// More messages: the port gives what PHP gives.
#[rstest]
#[case::twice("twice")]
#[case::not_a_word("not a word")]
#[case::count_in_braces("count in braces")]
fn message_extract_is_the_one_php_gives(#[case] name: &str) {
    let case = recorded("message", name);
    assert_eq!(
        extract(&MessageParametersExtractor, case),
        recorded_outcome(case)
    );
}

/// `TypeScriptMessageParametersPrinterTest::testPrint`.
#[rstest]
#[case::data_set_0("data set #0")]
#[case::data_set_1("data set #1")]
#[case::data_set_2("data set #2")]
#[case::data_set_3("data set #3")]
#[case::data_set_4("data set #4")]
#[case::data_set_5("data set #5")]
#[case::data_set_6("data set #6")]
#[case::data_set_7("data set #7")]
#[case::data_set_8("data set #8")]
#[case::data_set_9("data set #9")]
#[case::data_set_10("data set #10")]
#[case::data_set_11("data set #11")]
#[case::data_set_12("data set #12")]
#[case::data_set_13("data set #13")]
fn printer_test_print(#[case] name: &str) {
    let case = recorded("printer", name);
    assert_eq!(
        (
            true,
            json!(TypeScriptMessageParametersPrinter.print(&parameters(&case["parameters"])))
        ),
        (case["equals_expected"] == true, case["printed"].clone()),
    );
}

/// More parameters: the port prints what PHP prints.
#[rstest]
#[case::numeric_values("numeric values")]
#[case::only_other("only other")]
#[case::empty_values("empty values")]
fn print_is_the_one_php_gives(#[case] name: &str) {
    let case = recorded("printer", name);
    assert_eq!(
        json!(TypeScriptMessageParametersPrinter.print(&parameters(&case["parameters"]))),
        case["printed"],
    );
}
