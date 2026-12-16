//! Upstream: symfony/ux-toolkit tests/Markdown/CodeOptionsTest.php

use symfony_ux_toolkit::markdown::CodeOptions;

#[test]
fn testFromInfoJsonReadsFilenameAndCollapseClass() {
    let options = CodeOptions::from_info_json(
        r#"{"filename": "templates/components/Alert.html.twig", "collapseClass": true}"#,
    )
    .unwrap();

    assert_eq!(
        options.filename.as_deref(),
        Some("templates/components/Alert.html.twig")
    );
    assert!(options.collapse_class);
}

#[test]
fn testFromInfoJsonDefaultsToEmptyOptions() {
    let options = CodeOptions::from_info_json("{}").unwrap();

    assert_eq!(options.filename, None);
    assert!(!options.collapse_class);
}

#[test]
fn testFromInfoJsonIgnoresANonStringFilename() {
    assert_eq!(
        CodeOptions::from_info_json(r#"{"filename": 42}"#).and_then(|options| options.filename),
        None
    );
}

#[test]
fn testFromInfoJsonReturnsNullOnMalformedJson() {
    assert_eq!(CodeOptions::from_info_json("not json"), None);
    assert_eq!(CodeOptions::from_info_json(r#""a string""#), None);
}

#[test]
fn testToInfoJsonCarriesTheFilenameWithUnescapedSlashes() {
    let json = CodeOptions::new(
        Some("templates/components/Alert.html.twig".to_owned()),
        false,
    )
    .to_info_json();

    assert_eq!(
        json.as_deref(),
        Some(r#"{"filename":"templates/components/Alert.html.twig"}"#)
    );
}

#[test]
fn testToInfoJsonCarriesCollapseClass() {
    assert_eq!(
        CodeOptions::new(None, true).to_info_json().as_deref(),
        Some(r#"{"collapseClass":true}"#)
    );
}

#[test]
fn testToInfoJsonIsNullWhenThereIsNothingToCarry() {
    assert_eq!(CodeOptions::default().to_info_json(), None);
}

#[test]
fn testInfoJsonRoundTrips() {
    let options = CodeOptions::new(
        Some("assets/controllers/alert_controller.js".to_owned()),
        true,
    );

    let decoded = CodeOptions::from_info_json(&options.to_info_json().unwrap()).unwrap();

    assert_eq!(options.filename, decoded.filename);
    assert_eq!(options.collapse_class, decoded.collapse_class);
}
