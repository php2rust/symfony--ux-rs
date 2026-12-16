//! Upstream: symfony/ux-toolkit tests/Component/StimulusControllerTest.php

use symfony_ux_toolkit::component::StimulusController;

#[test]
fn testIsFilename() {
    assert!(StimulusController::is_filename(
        "assets/controllers/alert_controller.js"
    ));
    assert!(StimulusController::is_filename("closeable_controller.js"));
    assert!(!StimulusController::is_filename(
        "assets/controllers/helper.js"
    ));
    assert!(!StimulusController::is_filename("alert.html.twig"));
}

#[test]
fn testIdentifierFromFilenameOrPath() {
    assert_eq!(
        StimulusController::identifier("closeable_controller.js"),
        "closeable"
    );
    assert_eq!(
        StimulusController::identifier("alert_dialog_controller.js"),
        "alert-dialog"
    );
    assert_eq!(
        StimulusController::identifier("assets/controllers/hover_card_controller.js"),
        "hover-card"
    );
}

#[test]
fn testFilenameFromIdentifier() {
    assert_eq!(
        StimulusController::filename("closeable"),
        "closeable_controller.js"
    );
    assert_eq!(
        StimulusController::filename("alert-dialog"),
        "alert_dialog_controller.js"
    );
}

#[test]
fn testValueAttributeDasherizesCamelCaseAndSnakeCase() {
    assert_eq!(
        StimulusController::value_attribute("widget", "autoClose"),
        "data-widget-auto-close-value"
    );
    assert_eq!(
        StimulusController::value_attribute("widget", "open"),
        "data-widget-open-value"
    );
    // Underscores are normalized to kebab-case too.
    assert_eq!(
        StimulusController::value_attribute("widget", "auto_close"),
        "data-widget-auto-close-value"
    );
}
