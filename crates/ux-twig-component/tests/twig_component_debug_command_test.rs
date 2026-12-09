//! Port of tests/Integration/Command/TwigComponentDebugCommandTest.php.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/Command/TwigComponentDebugCommandTest.php

use php_value::{PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::kernel;

/// `createCommandTester()`.
#[fixture]
fn command_tester() -> CommandTester {
    CommandTester::new(kernel::debug_command())
}

/// Runs the command with `input`: its status code and display.
fn execute(command_tester: &mut CommandTester, input: PhpArray) -> (i64, String) {
    let result = command_tester
        .execute(input, ExecuteOptions::default())
        .unwrap();
    (result, command_tester.get_display(false).unwrap())
}

/// `tableDisplayCheck($display)`.
fn table_display_check(display: &str) {
    assert!(display.contains("Component"));
    assert!(display.contains("Class"));
    assert!(display.contains("Template"));
    assert!(display.contains("Properties"));
}

#[rstest]
fn testWithNoComponent(mut command_tester: CommandTester) {
    let (result, display) = execute(&mut command_tester, PhpArray::new());

    assert_eq!(0, result);

    assert!(display.contains("Component"));
    assert!(display.contains("Class"));
    assert!(display.contains("Template"));
    assert!(display.contains("Type"));
}

#[rstest]
#[case::testWithNoMatchComponent("NoMatchComponent")]
#[case::testNotComponentsIsNotListed("NotAComponent")]
fn unknown_component(mut command_tester: CommandTester, #[case] name: &str) {
    let (result, display) = execute(&mut command_tester, php_array!["name" => name]);

    assert_eq!(1, result);
    assert!(display.contains(&format!("Unknown component \"{name}\".")));
}

#[rstest]
fn testComponentWithClass(mut command_tester: CommandTester) {
    let (result, display) = execute(&mut command_tester, php_array!["name" => "BasicComponent"]);

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("BasicComponent"));
    assert!(display.contains("Component\\BasicComponent"));
    assert!(display.contains("components/BasicComponent.html.twig"));
}

#[rstest]
fn testComponentWithClassPropertiesAndCustomName(mut command_tester: CommandTester) {
    let (result, display) = execute(&mut command_tester, php_array!["name" => "component_c"]);

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("component_c"));
    assert!(display.contains("Component\\ComponentC"));
    assert!(display.contains("components/component_c.html.twig"));
    assert!(display.contains("$propA"));
    assert!(display.contains("$propB"));
    assert!(display.contains("$propC"));
    assert!(display.contains("Mount"));
}

#[rstest]
fn testComponentWithClassPropertiesCustomNameAndCustomTemplate(mut command_tester: CommandTester) {
    let (result, display) = execute(&mut command_tester, php_array!["name" => "component_b"]);

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("component_b"));
    assert!(display.contains("Component\\ComponentB"));
    assert!(display.contains("components/custom1.html.twig"));
    assert!(display.contains("string $value"));
    assert!(display.contains("string $postValue"));
}

#[rstest]
fn testWithAnonymousComponent(mut command_tester: CommandTester) {
    let (result, display) = execute(&mut command_tester, php_array!["name" => "Button"]);

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("Button"));
    assert!(display.contains("Anonymous"));
    assert!(display.contains("components/Button.html.twig"));
    assert!(display.contains("label"));
    assert!(display.contains("primary = true"));
}

#[rstest]
fn testWithBundleAnonymousComponent(mut command_tester: CommandTester) {
    let (result, display) = execute(&mut command_tester, php_array!["name" => "Acme:Button"]);

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("Acme:Button"));
    assert!(display.contains("@Acme/components/Button.html.twig"));
    assert!(display.contains("Anonymous"));
}

#[rstest]
fn testWithBundleAnonymousComponentSubDir(mut command_tester: CommandTester) {
    let (result, display) = execute(
        &mut command_tester,
        php_array!["name" => "Acme:Table:Header"],
    );

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("Acme:Table:Header"));
    assert!(display.contains("@Acme/components/Table/Header.html.twig"));
    assert!(display.contains("Anonymous"));
}

#[rstest]
fn testWithoutPublicProps(mut command_tester: CommandTester) {
    let (result, display) = execute(&mut command_tester, php_array!["name" => "no_public_props"]);

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("NoPublicProps"));
    assert!(!display.contains("prop1"));
}

#[rstest]
fn testWithExposedVariables(mut command_tester: CommandTester) {
    let (result, display) = execute(
        &mut command_tester,
        php_array!["name" => "with_exposed_variables"],
    );

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("WithExposedVariables"));
    assert!(display.contains("prop1"));
    assert!(display.contains("customProp2"));
    assert!(!display.contains("prop2"));
    assert!(display.contains("customProp3"));
    assert!(!display.contains("prop3"));
}

#[rstest]
fn testWithUnionTypeProps(mut command_tester: CommandTester) {
    let (result, display) = execute(
        &mut command_tester,
        php_array!["name" => "union_type_props"],
    );

    assert_eq!(0, result);

    table_display_check(&display);
    assert!(display.contains("string|bool"));
    assert!(display.contains("prop1"));
}

#[rstest]
fn testWithMultiplePartialMatchComponent(mut command_tester: CommandTester) {
    command_tester.set_inputs(["DivComponent5"]);
    let (result, display) = execute(&mut command_tester, php_array!["name" => "DivCompon"]);

    assert_eq!(0, result);
    // Choices
    assert!(display.contains("Select one of the following component to display its information"));
    assert!(display.contains("] DivComponent4"));
    assert!(display.contains("] DivComponent5"));
    assert!(display.contains("] DivComponent6"));
    // Component table
    assert!(!display.contains("Component\\DivComponent4"));
    assert!(display.contains("Component\\DivComponent5"));
    assert!(!display.contains("Component\\DivComponent6"));
}

#[rstest]
fn testWithOnePartialMatchComponent(mut command_tester: CommandTester) {
    command_tester.set_inputs(Vec::<String>::new());
    let (result, display) = execute(
        &mut command_tester,
        php_array!["name" => "DivComponentNoPas"],
    );

    assert_eq!(0, result);
    // Choices
    assert!(!display.contains("] DivComponent\\n"));
    assert!(display.contains("] DivComponentNoPass"));
    // Component table
    assert!(display.contains("Component\\DivComponentNoPass"));
}
