//! Upstream: symfony/ux-toolkit tests/Component/StimulusControllerSourceTest.php

use symfony_ux_toolkit::component::{StimulusControllerSource, StimulusTags, ValueEntry};

fn described(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, description)| ((*name).to_owned(), (*description).to_owned()))
        .collect()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn testTags() {
    let source = StimulusControllerSource::new(
        [
            "/**",
            " * @value     open    Whether it is open.",
            " * @target    panel   The panel.",
            " * @css-class loading Applied while loading.",
            " * @outlet    flash   Flashes it.",
            " * @action    toggle  Toggles it.",
            " */",
            "export default class extends Controller {}",
        ]
        .join("\n"),
    );

    let tags = source.tags();
    assert_eq!(tags.value, described(&[("open", "Whether it is open.")]));
    assert_eq!(tags.target, described(&[("panel", "The panel.")]));
    assert_eq!(
        tags.class,
        described(&[("loading", "Applied while loading.")])
    );
    assert_eq!(tags.outlet, described(&[("flash", "Flashes it.")]));
    assert_eq!(tags.action, described(&[("toggle", "Toggles it.")]));
}

#[test]
fn testValuesReadTypeAndDefaultFromCode() {
    let source = StimulusControllerSource::new(
        [
            "export default class extends Controller {",
            "    static values = { autoClose: Number, open: { type: Boolean, default: false } }",
            "}",
        ]
        .join("\n"),
    );

    assert_eq!(
        source.values(),
        vec![
            ValueEntry {
                name: "autoClose".to_owned(),
                r#type: "Number".to_owned(),
                default: None,
            },
            ValueEntry {
                name: "open".to_owned(),
                r#type: "Boolean".to_owned(),
                default: Some("false".to_owned()),
            },
        ]
    );
}

#[test]
fn testTargets() {
    let source = StimulusControllerSource::new(
        [
            "export default class extends Controller {",
            "    static targets = ['trigger', 'content']",
            "}",
        ]
        .join("\n"),
    );

    assert_eq!(source.targets(), strings(&["trigger", "content"]));
}

#[test]
fn testClasses() {
    let source = StimulusControllerSource::new(
        [
            "export default class extends Controller {",
            "    static classes = ['loading', 'success']",
            "}",
        ]
        .join("\n"),
    );

    assert_eq!(source.classes(), strings(&["loading", "success"]));
}

#[test]
fn testOutlets() {
    let source = StimulusControllerSource::new(
        [
            "export default class extends Controller {",
            "    static outlets = ['user-status', 'flash']",
            "}",
        ]
        .join("\n"),
    );

    assert_eq!(source.outlets(), strings(&["user-status", "flash"]));
}

#[test]
fn testEmptySourceYieldsNothing() {
    let source = StimulusControllerSource::new("export default class extends Controller {}");

    assert_eq!(source.tags(), StimulusTags::default());
    assert_eq!(source.values(), Vec::<ValueEntry>::new());
    assert_eq!(source.targets(), Vec::<String>::new());
    assert_eq!(source.classes(), Vec::<String>::new());
    assert_eq!(source.outlets(), Vec::<String>::new());
}

#[test]
fn testTagWithoutDescriptionIsRecognizedWithEmptyDescription() {
    let source = StimulusControllerSource::new(
        [
            "/**",
            " * @action save",
            " */",
            "export default class extends Controller {}",
        ]
        .join("\n"),
    );

    assert_eq!(source.tags().action, described(&[("save", "")]));
}

#[test]
fn testDescriptionStopsAtTheNextAnnotationLine() {
    let source = StimulusControllerSource::new(
        [
            "/**",
            " * @action close Closes the element.",
            " *",
            " * @param {Event} event The click event.",
            " * @return {void}",
            " */",
            "export default class extends Controller {}",
        ]
        .join("\n"),
    );

    // The description must not swallow `@param`/`@return`.
    assert_eq!(
        source.tags().action,
        described(&[("close", "Closes the element.")])
    );
}

#[test]
fn testDescriptionKeepsInlineAtMentions() {
    let source = StimulusControllerSource::new(
        [
            "/**",
            " * @value theme Theme forwarded to @hotwired/stimulus consumers.",
            " */",
            "export default class extends Controller {}",
        ]
        .join("\n"),
    );

    // An `@` mid-sentence must not truncate the description; only a new annotation line does.
    assert_eq!(
        source.tags().value,
        described(&[("theme", "Theme forwarded to @hotwired/stimulus consumers.")])
    );
}

#[test]
fn testEachDocblockIsParsedIndependently() {
    let source = StimulusControllerSource::new(
        [
            "/**",
            " * @action cancel Cancels a pending close.",
            " */",
            "export default class extends Controller {",
            "    /**",
            "     * @param delay in ms",
            "     */",
            "    close({ params }) {}",
            "}",
        ]
        .join("\n"),
    );

    // A tag's description is bounded by its own docblock and cannot swallow another's prose.
    assert_eq!(
        source.tags().action,
        described(&[("cancel", "Cancels a pending close.")])
    );
}
