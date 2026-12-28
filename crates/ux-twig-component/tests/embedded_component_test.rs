//! tests/Integration/EmbeddedComponentTest.php: names and assertions are
//! PHPUnit's. The templates are upstream's fixtures, rendered by the
//! test kernel (`kernel.rs`).
//!
//! Upstream: symfony/ux-twig-component tests/Integration/EmbeddedComponentTest.php

use crate::kernel;

/// `assertStringContainsStringIgnoringIndentation()`: the strings without
/// white space (`preg_replace('#(\s+)#u', '', ...)`).
fn assert_string_contains_string_ignoring_indentation(needle: &str, haystack: &str) {
    let needle: String = needle.chars().filter(|c| !c.is_whitespace()).collect();
    let haystack: String = haystack.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        haystack.contains(&needle),
        "{haystack:?} does not contain {needle:?}"
    );
}

/// `render($template)`.
fn render(template: &str) -> String {
    kernel::render(template).unwrap()
}

#[test]
fn testABlockIsNotPassedIntoAnEmbeddedComponent() {
    let output = render("embedded_component_blocks_basic.html.twig");

    // rule 1
    assert_string_contains_string_ignoring_indentation(
        "<div id=\"rendered-in-place\">This block is rendered in place, since there's no extend happening</div>",
        &output,
    );
    assert!(!output.contains("<div class=\"divComponent\">Hello Fabien!This block is rendered in place, since there's no extend happening</div>"));
}

#[test]
fn testAnEmbeddedComponentHasContextAccess() {
    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\">Hello Fabien!",
        &render("embedded_component_blocks_basic.html.twig"),
    );
}

#[test]
fn testABlockIsOnlyPassedOneLevelDown() {
    let output = render("embedded_component_blocks_no_pass.html.twig");

    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\">The Generic Element could have some default content, although it does not make sense in this example.<span class=\"foo\">The Generic Element default foo block</span></div>",
        &output,
    );
    assert!(!output.contains("Hello world!"));
    assert!(!output.contains("Foo content is not used"));
}

#[test]
fn testABlockIsNotPassedToNestedComponents() {
    assert_string_contains_string_ignoring_indentation(
        "Hello world!<div class=\"divComponent\"><span class=\"foo\">The Generic Element default foo block</span></div>",
        &render("embedded_component_blocks_example1.html.twig"),
    );
}

#[test]
fn testBlockCanBeUsedWithinNestedViaTheOuterBlocks() {
    assert_string_contains_string_ignoring_indentation(
        "Hello world!<div class=\"divComponent\">Hello world!<span class=\"foo\">Override foo & Override foo</span></div>",
        &render("embedded_component_blocks_outer_blocks.html.twig"),
    );
}

#[test]
fn testBlockCanBeUsedViaTheOuterBlocks() {
    let output = render("embedded_component_blocks_outer_blocks_extended_template.html.twig");

    assert_string_contains_string_ignoring_indentation("<div>Hello world!</div>", &output);
    assert!(!output.contains("Hello world!\n<div"));
}

#[test]
fn testBlockDefinitionsPassingDownOuterBlocksOverrideDefaultContent() {
    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\">Hello world!<span class=\"foo\">The Generic Element default foo block + Override foo</span></div>",
        &render("embedded_component_blocks_outer_blocks_parent.html.twig"),
    );
}

#[test]
fn testDeepNesting() {
    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\">Content 1<div class=\"divComponent\">Content 2<div class=\"divComponent\">Content 3<span class=\"foo\">Override foo3</span></div><span class=\"foo\">Override foo2</span></div><span class=\"foo\">Override foo1</span></div>",
        &render("embedded_component_blocks_complex_nesting.html.twig"),
    );
}

#[test]
fn testItCanHandleMissingOuterBlocks() {
    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\">Content 1<div class=\"divComponent\">Content 2<div class=\"divComponent\">Content 3<span class=\"foo\">Override foo3</span></div><span class=\"foo\"></span></div><span class=\"foo\">Override foo1</span></div>",
        &render("embedded_component_blocks_complex_nesting2.html.twig"),
    );
}

#[test]
fn testPassingDownBlocksMultipleLevelsNeedsToBeDoneManually() {
    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\">DIV CONTENT: WRAPPER CONTENT: Content from wrapper<span class=\"foo\">I'm fixing foo content</span></div><div class=\"divComponent\">DIV CONTENT: WRAPPER CONTENT: Content from wrapperI don't have a foo block, so it will be considered empty.<span class=\"foo\"></span></div>",
        &render("embedded_component_blocks_complex_nesting_deep.html.twig"),
    );
}

#[test]
fn testBlockDefinitionCanAccessTheContextOfTheDestinationBlocks() {
    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\">I can access my own properties: foo.I can access the id of the Generic Element: symfonyIsAwesome.This refers to the Generic Element: calling GenericElement.To access my own functions I can use outerScope.this: calling DivComponent.I have access to outer context variables like Fabien.I can access the id from Generic Element as well: symfonyIsAwesome.I can access the properties from DivComponent as well: foo.And of course the properties from DivComponentWrapper: bar.The less obvious thing is that at this level \"this\" refers to the component where the content block is used, i.e. the Generic Element.Therefore, functions through this will be calling GenericElement.Calls to outerScope.this will be calling DivComponent.Even I can access the id from Generic Element as well: symfonyIsAwesome.Even I can access the properties from DivComponent as well: foo.Even I can access the properties from DivComponentWrapper as well: bar.Even I can access the functions of DivComponent via outerScope.this: calling DivComponent.Since we are nesting two levels deep, calls to outerScope.outerScope.this will be calling DivComponentWrapper.<span class=\"foo\">The Generic Element default foo block</span></div>",
        &render("embedded_component_blocks_context.html.twig"),
    );
}

#[test]
fn testAccessingTheHierarchyTooHighThrowsAnException() {
    let error = kernel::render("embedded_component_hierarchy_exception.html.twig").unwrap_err();
    let message = String::from_utf8_lossy(error.message()).into_owned();

    // Twig renamed "array" into "sequence" in 3.11
    // (PHPUnit keeps the last expectExceptionMessage() only: 'Key "$this"
    // for ' is not checked)
    assert!(
        message.contains("with keys \"app, __embedded\" does not exist"),
        "{message}"
    );
}

#[test]
fn testANonEmbeddedComponentRendersOuterBlocksEmpty() {
    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\"><span class=\"foo\"></span></div>",
        &render("non_embedded_component_blocks.html.twig"),
    );
}

#[test]
fn testANonEmbeddedComponentCanRenderParentBlocksAsFallback() {
    assert_string_contains_string_ignoring_indentation(
        "<div class=\"divComponent\">The Generic Element could have some default content, although it does not make sense in this example.<span class=\"foo\">The Generic Element default foo block</span></div>",
        &render("non_embedded_component_blocks_with_fallback.html.twig"),
    );
}

#[test]
fn testBlockCanBeUsedViaTheOuterBlocksInsideATwigEmbed() {
    assert_string_contains_string_ignoring_indentation(
        "<div>Hello world!</div>",
        &render("embedded_component_blocks_outer_blocks_inside_twig_embed.html.twig"),
    );
}

#[test]
fn testOuterBlocksCanBePassedDownALongChainOfComponents() {
    assert_string_contains_string_ignoring_indentation(
        "<leaf>1[2[3[4[5[6[7[8[top]]]]]]]]</leaf>",
        &render("embedded_component_blocks_outer_blocks_long_chain.html.twig"),
    );
}

#[test]
fn testOuterBlocksCanBeReadThroughAnotherVariableInANestedComponent() {
    assert_string_contains_string_ignoring_indentation(
        "<wrap><box>[wrap foo override]</box>|wrap foo override</wrap>",
        &render("embedded_component_blocks_outer_blocks_alias.html.twig"),
    );
}

#[test]
fn testAnOuterBlockNameCanBeRenderedByTheTemplateOfANestedComponent() {
    assert_string_contains_string_ignoring_indentation(
        "<wrap><show>page foo|show content</show>|wrap foo</wrap>",
        &render("embedded_component_blocks_outer_blocks_name_as_prop.html.twig"),
    );
}

#[test]
fn testAnOuterBlockNameCanBeRenderedThroughComponentsThatDoNotReadOuterBlocks() {
    assert_string_contains_string_ignoring_indentation(
        "<wrap><box><show>page foo|show content</show></box>|wrap foo</wrap>",
        &render("embedded_component_blocks_outer_blocks_name_through_chain.html.twig"),
    );
}
