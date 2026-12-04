//! The recorded vectors (`data/stimulus_bundle.json`,
//! `oracle/recorders/stimulus_bundle.php`): what PHP returned for the
//! inputs the upstream tests leave open. Each test compares every case
//! and lists the cases that differ.
//!
//! Upstream: none

use php_value::{PhpArray, PhpObject, PhpString, Value};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_stimulus_bundle::dto::stimulus_attributes::{
    StimulusAttributes, formatted_value, normalize_controller_name, normalize_event_name,
    normalize_key_name,
};
use twig::Environment;

use crate::generated::TEMPLATES;
use crate::{array_of, bare_twig, bytes, data, environment, error_text, text, value};

/// Each case of a section of `[input, output]` pairs whose output
/// `function` does not give.
fn differences(cases: &Json, function: fn(&[u8]) -> Vec<u8>) -> Vec<String> {
    cases
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|case| {
            let input = bytes(&case[0]);
            let expected = bytes(&case[1]);
            let got = function(&input);
            (got != expected).then(|| {
                format!(
                    "{:?}: expected {:?}, got {:?}",
                    String::from_utf8_lossy(&input),
                    String::from_utf8_lossy(&expected),
                    String::from_utf8_lossy(&got)
                )
            })
        })
        .collect()
}

#[rstest]
#[case::normalize_key("normalize_key", normalize_key_name)]
#[case::normalize_controller("normalize_controller", normalize_controller_name)]
#[case::normalize_event("normalize_event", normalize_event_name)]
fn normalizers_give_what_php_gives(
    data: &Json,
    #[case] section: &str,
    #[case] function: fn(&[u8]) -> Vec<u8>,
) {
    let failures = differences(&data[section], function);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[rstest]
fn formatted_values_are_what_php_gives(data: &Json) {
    let failures: Vec<String> = data["formatted"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|case| {
            let input = value(&case[0]);
            let expected = PhpString::from(bytes(&case[1]));
            let got = formatted_value(&input).unwrap();
            (got != expected).then(|| format!("{input:?}: expected {expected:?}, got {got:?}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What a scenario gives: the error, or the string, the arrays and the
/// iterated pairs.
fn scenario(twig: &Environment, case: &Json) -> String {
    let attributes = StimulusAttributes::new(twig);
    for call in case["calls"].as_array().unwrap() {
        let method = call[0].as_str().unwrap();
        let arguments: Vec<Value> = array_of(&call[1]).values().cloned().collect();
        if let Err(e) = attributes.call_method(method, &arguments).unwrap() {
            return format!(
                "{}: {}",
                e.class,
                String::from_utf8_lossy(e.message.as_bytes())
            );
        }
    }
    let outputs = || -> Result<String, twig::Error> {
        let iterated: Vec<(Value, Value)> = attributes.traverse().unwrap()?;
        Ok(format!(
            "{}\n{:?}\n{:?}\n{:?}",
            String::from_utf8_lossy(attributes.render()?.as_bytes()),
            attributes.to_array()?,
            attributes.to_escaped_array()?,
            iterated
        ))
    };
    outputs().unwrap_or_else(|e| error_text(&e))
}

/// What PHP recorded for a scenario, in the form of [`scenario`].
fn recorded_scenario(case: &Json) -> String {
    if let Some(error) = case.get("error") {
        return text(error);
    }
    let iterated: Vec<(Value, Value)> = array_of(&case["iterated"])
        .iter()
        .map(|(k, v)| (k.to_value(), v.clone()))
        .collect();
    format!(
        "{}\n{:?}\n{:?}\n{:?}",
        text(&case["string"]),
        array_of(&case["array"]),
        array_of(&case["escaped"]),
        iterated
    )
}

#[rstest]
fn scenarios_give_what_php_gives(data: &Json, bare_twig: Environment) {
    let failures: Vec<String> = data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|case| {
            let expected = recorded_scenario(case);
            let got = scenario(&bare_twig, case);
            (got != expected).then(|| {
                format!(
                    "{}\n  expected: {expected:?}\n  got:      {got:?}",
                    case["name"]
                )
            })
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[rstest]
fn templates_render_as_in_php(data: &Json) {
    let cases = data["templates"].as_array().unwrap();
    assert_eq!(cases.len(), TEMPLATES.len());
    let failures: Vec<String> = cases
        .iter()
        .zip(TEMPLATES)
        .filter_map(|(case, compiled)| {
            let expected = case
                .get("output")
                .map_or_else(|| text(&case["error"]), text);
            let got = match compiled {
                Err(e) => String::from_utf8_lossy(e).into_owned(),
                Ok(templates) => {
                    match environment(templates).render(b"index.twig", PhpArray::new()) {
                        Ok(out) => String::from_utf8_lossy(&out).into_owned(),
                        Err(e) => error_text(&e),
                    }
                }
            };
            (got != expected).then(|| {
                format!(
                    "{}\n  expected: {expected:?}\n  got:      {got:?}",
                    case["name"]
                )
            })
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
