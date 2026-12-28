//! tests/Integration/ProvideInjectTest.php: names and assertions are
//! PHPUnit's. The templates are upstream's fixtures, rendered by the
//! test kernel (`kernel.rs`).
//!
//! Upstream: symfony/ux-twig-component tests/Integration/ProvideInjectTest.php

use php_value::PhpArray;

use crate::kernel::{component_runtime, render, twig};

#[test]
fn testSlotInjectsMaxLengthFromInputOtpRoot() {
    let output = render("provide_inject_direct_parent.html.twig").unwrap();

    assert!(output.contains(r#"name="otp[0]" maxlength="1" data-index="1" data-max-length="6""#));
}

#[test]
fn testSlotInjectsAcrossNonProvidingGroup() {
    let output = render("provide_inject_across_group.html.twig").unwrap();

    assert!(output.contains(r#"name="code[0]" maxlength="1" data-index="1" data-max-length="6""#));
    assert!(output.contains(r#"name="code[1]" maxlength="1" data-index="2" data-max-length="6""#));
    assert!(output.contains(r#"name="code[2]" maxlength="1" data-index="3" data-max-length="6""#));
}

#[test]
fn testNearestAncestorWins() {
    let output = render("provide_inject_nearest_wins.html.twig").unwrap();

    assert!(output.contains(r#"aria-selected="true""#));
    assert!(!output.contains(r#"aria-selected="false""#));
}

#[test]
fn testInjectReturnsDefaultWhenMissing() {
    let output = render("provide_inject_default.html.twig").unwrap();

    assert!(output.contains(r#"name="otp[0]" maxlength="1" data-index="1" data-max-length="4""#));
}

#[test]
fn testProvideOutsideComponentThrows() {
    let e = render("provide_inject_outside_component.html.twig").unwrap_err();

    assert_eq!(e.class(), "Twig\\Error\\RuntimeError");
    assert!(String::from_utf8_lossy(e.message()).contains(
        r#"The "provide()" Twig function cannot be called outside of a component template, "foo" key was being provided."#
    ));
    assert_eq!(e.previous().map(twig::Error::class), Some("LogicException"));
}

#[test]
fn testInjectOutsideComponentReturnsDefault() {
    let output = render("provide_inject_inject_outside_component.html.twig").unwrap();

    assert!(output.contains("fallback=fallback-value"));
}

#[test]
fn testProvideNullIsDistinctFromMissing() {
    let output = render("provide_inject_null_distinct.html.twig").unwrap();

    // provide('inputOtp.name', null) shadows the default 'otp', so the slot renders name="[0]".
    assert!(output.contains(r#"name="[0]" maxlength="1" data-index="1" data-max-length="4""#));
}

#[test]
fn testProvideOverwritesPreviousValueInSameComponent() {
    let output = render("provide_inject_overwrite.html.twig").unwrap();

    // OverwritingTabs calls provide('tabs.active', 'first') then provide('tabs.active', 'second').
    // Last call wins, so only the trigger with value="second" is selected.
    assert_eq!(
        output
            .matches(r#"data-value="second" aria-selected="true""#)
            .count(),
        1
    );
    assert_eq!(
        output
            .matches(r#"data-value="first" aria-selected="false""#)
            .count(),
        1
    );
}

#[test]
fn testGrandchildInjectsThroughIntermediateComponent() {
    let output = render("provide_inject_deep_nesting.html.twig").unwrap();

    assert!(output.contains(r#"name="deep[0]" maxlength="1" data-index="1" data-max-length="9""#));
}

#[test]
fn testProvideAcceptsComplexValues() {
    let output = render("provide_inject_complex_values.html.twig").unwrap();

    assert!(output.contains("list:a+b+c;config:value/42"));
}

#[test]
fn testInjectInsidePassedContentSkipsWrappingComponent() {
    let output = render("provide_inject_passed_content_skips_self.html.twig").unwrap();

    // Tabs is on the stack but considered "self" while its content block renders,
    // so inject() skips it and falls back to the default.
    assert!(output.contains("inline:NONE"));
    assert!(!output.contains("inline:A"));
}

#[test]
fn testSameComponentRenderedTwiceDoesNotLeakProvidedValues() {
    let first = render("provide_inject_render_first.html.twig").unwrap();
    let second = render("provide_inject_render_second.html.twig").unwrap();

    assert!(
        first
            .contains(r#"name="first-render[0]" maxlength="1" data-index="1" data-max-length="6""#)
    );
    assert!(
        second.contains(
            r#"name="second-render[0]" maxlength="1" data-index="1" data-max-length="2""#
        )
    );
    assert!(!second.contains("first-render"));
    assert!(!second.contains(r#"data-max-length="6""#));
}

#[test]
fn testDeepDescendantCannotReachSiblingTreeContext() {
    let output = render("provide_inject_cross_tree.html.twig").unwrap();

    // Branch 1's slot reaches its own ancestor InputOtp.
    assert!(
        output.contains(r#"name="branch1[0]" maxlength="1" data-index="1" data-max-length="6""#)
    );
    // Branch 2's deep slot has no InputOtp ancestor, so it falls back to defaults
    // even though branch 1 (already finished and popped) provided those keys.
    assert!(output.contains(r#"name="otp[0]" maxlength="1" data-index="1" data-max-length="4""#));
}

#[test]
fn testSiblingComponentsDoNotLeakContext() {
    let output = render("provide_inject_siblings.html.twig").unwrap();

    // First sibling: maxLength=6, name=first.
    assert!(output.contains(r#"name="first[0]" maxlength="1" data-index="1" data-max-length="6""#));
    // Second sibling: maxLength=4, name=second.
    assert!(
        output.contains(r#"name="second[0]" maxlength="1" data-index="1" data-max-length="4""#)
    );
    // Standalone slot: falls back to defaults (maxLength=4, name=otp).
    assert!(output.contains(r#"name="otp[0]" maxlength="1" data-index="1" data-max-length="4""#));
}

#[test]
fn testFailedRenderDoesNotLeakProvidedValuesIntoTheNextRequest() {
    let twig = twig();
    let e = twig
        .render(b"provide_inject_failing_content.html.twig", PhpArray::new())
        .unwrap_err();
    assert_eq!("Twig\\Error\\LoaderError", e.class());
    // the "kernel.reset" method of the renderer service
    component_runtime(&twig).renderer().reset().unwrap();

    let output = twig
        .render(b"provide_inject_default.html.twig", PhpArray::new())
        .unwrap();

    assert!(
        String::from_utf8_lossy(&output)
            .contains(r#"name="otp[0]" maxlength="1" data-index="1" data-max-length="4""#)
    );
}
