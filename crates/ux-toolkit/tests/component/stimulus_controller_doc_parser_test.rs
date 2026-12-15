//! Upstream: symfony/ux-toolkit tests/Component/StimulusControllerDocParserTest.php

// Source scanning (tags, value types, targets) is covered by StimulusControllerSourceTest; these
// tests focus on what the parser itself does: assemble the DTOs (deriving each value's `data-*`
// attribute, wiring descriptions) and honor the opt-in gate.

use symfony_ux_toolkit::component::StimulusControllerDocParser;

#[test]
fn testParsesValueNameTypeAndDerivedAttribute() {
    let doc = StimulusControllerDocParser.parse(
        &[
            "/**",
            " * @value autoClose Delay in milliseconds before the element removes itself.",
            " */",
            "export default class extends Controller {",
            "    static values = { autoClose: Number }",
            "}",
        ]
        .join("\n"),
        "closeable",
    );

    assert_eq!(doc.values.len(), 1);
    assert_eq!(doc.values[0].name, "autoClose");
    assert_eq!(doc.values[0].attribute, "data-closeable-auto-close-value");
    assert_eq!(doc.values[0].r#type, "Number");
    assert_eq!(doc.values[0].default, None);
    assert_eq!(
        doc.values[0].description,
        "Delay in milliseconds before the element removes itself."
    );
}

#[test]
fn testParsesClassNameAndDerivedAttribute() {
    let doc = StimulusControllerDocParser.parse(
        &[
            "/**",
            " * @css-class success Applied to the element for a short window after a copy.",
            " */",
            "export default class extends Controller {",
            "    static classes = ['success']",
            "}",
        ]
        .join("\n"),
        "clipboard",
    );

    assert_eq!(doc.classes.len(), 1);
    assert_eq!(doc.classes[0].name, "success");
    assert_eq!(doc.classes[0].attribute, "data-clipboard-success-class");
    assert_eq!(
        doc.classes[0].description,
        "Applied to the element for a short window after a copy."
    );
}

#[test]
fn testParsesOutletNameAndDerivedAttribute() {
    let doc = StimulusControllerDocParser.parse(
        &[
            "/**",
            " * @outlet user-status Status controller reflecting the copy result.",
            " */",
            "export default class extends Controller {",
            "    static outlets = ['user-status']",
            "}",
        ]
        .join("\n"),
        "clipboard",
    );

    assert_eq!(doc.outlets.len(), 1);
    assert_eq!(doc.outlets[0].name, "user-status");
    assert_eq!(
        doc.outlets[0].attribute,
        "data-clipboard-user-status-outlet"
    );
    assert_eq!(
        doc.outlets[0].description,
        "Status controller reflecting the copy result."
    );
}

#[test]
fn testActionsAreOptInFromTags() {
    let doc = StimulusControllerDocParser.parse(
        &[
            "/**",
            " * @action close Removes the element.",
            " * @action cancel Cancels a pending close.",
            " */",
            "export default class extends Controller {",
            "    close() {}",
            "    cancel() {}",
            "    #remove() {}",
            "    internalHelper() {}",
            "}",
        ]
        .join("\n"),
        "closeable",
    );

    // Actions come only from `@action` tags, so undocumented methods are not exposed.
    assert_eq!(doc.actions.len(), 2);
    assert_eq!(doc.actions[0].name, "close");
    assert_eq!(doc.actions[0].description, "Removes the element.");
    assert_eq!(doc.actions[1].name, "cancel");
}

#[test]
fn testUndocumentedControllerYieldsEmptyDocEvenWithDeclaredValuesAndTargets() {
    let doc = StimulusControllerDocParser.parse(
        &[
            "export default class extends Controller {",
            "    static values = { open: Boolean }",
            "    static targets = ['panel']",
            "}",
        ]
        .join("\n"),
        "closeable",
    );

    // Documentation is opt-in: no docblock tag means no API reference, even though the
    // controller declares a value and a target in code.
    assert!(doc.is_empty());
}

#[test]
fn testReturnsEmptyDocWhenNothingDeclared() {
    let doc = StimulusControllerDocParser
        .parse("export default class extends Controller {}", "closeable");

    assert!(doc.is_empty());
}
