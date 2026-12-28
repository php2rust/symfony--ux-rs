//! tests/Integration/Command/LiveComponentDebugCommandTest.php:
//! `debug:live-component` of the booted test kernel's application.
//!
//! Upstream: symfony/ux-live-component tests/Integration/Command/LiveComponentDebugCommandTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]

use std::sync::MutexGuard;

use php_value::{PhpArray, php_array};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_framework_bundle::console::Application;
use symfony_framework_bundle::test::KernelTestCase;

use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Integration\\Command\\LiveComponentDebugCommandTest";

/// The test case and the command tester; dropping it is the test's
/// `tearDown()`.
struct Case {
    kernel_test: KernelTestCase<Hooks>,
    tester: CommandTester,
    _one: MutexGuard<'static, ()>,
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = self.kernel_test.tear_down();
    }
}

/// `createCommandTester()`.
fn create_command_tester() -> Case {
    let one = one_at_a_time();
    let case = kernel_test_case(CLASS);
    let kernel = case.boot_kernel(&PhpArray::new()).expect("bootKernel");
    let mut application = Application::new(kernel).expect("application");
    let command = application.find("debug:live-component").expect("command");
    Case {
        kernel_test: case,
        tester: CommandTester::new(command),
        _one: one,
    }
}

impl Case {
    /// `$commandTester->execute($input)`: the status code and the display.
    fn execute(&mut self, input: PhpArray) -> (i64, String) {
        let status = self
            .tester
            .execute(input, ExecuteOptions::default())
            .expect("execute");
        (status, self.tester.get_display(false).expect("display"))
    }
}

/// `tableDisplayCheck($display)`.
fn table_display_check(display: &str) {
    assert!(display.contains("Component"));
    assert!(display.contains("Class"));
    assert!(display.contains("LiveProps"));
    assert!(display.contains("LiveListeners"));
}

#[test]
fn testList() {
    let mut command_tester = create_command_tester();
    let (status, display) = command_tester.execute(PhpArray::new());

    assert_eq!(0, status, "{display}");

    assert!(display.contains("Name"));
    assert!(display.contains("Class"));
    assert!(display.contains("component1"));
    assert!(display.contains("component2"));
}

#[test]
fn testListListeningToEvent() {
    let mut command_tester = create_command_tester();
    let (status, display) =
        command_tester.execute(php_array! { "--listening" => "the_event_name" });

    assert_eq!(0, status, "{display}");

    assert!(display.contains("Name"));
    assert!(display.contains("Class"));
    assert!(!display.contains("component1"));
    assert!(display.contains("component5"));
}

#[test]
fn testEmptyListListeningToEvent() {
    let mut command_tester = create_command_tester();
    let (status, display) =
        command_tester.execute(php_array! { "--listening" => "event_not_defined" });

    assert_eq!(0, status, "{display}");

    assert!(display.contains("Name"));
    assert!(display.contains("Class"));
    assert!(!display.contains("component1"));
    assert!(!display.contains("component5"));
}

#[test]
fn testWithNoMatchComponent() {
    let mut command_tester = create_command_tester();
    let (result, display) = command_tester.execute(php_array! { "name" => "NoMatchComponent" });

    assert_eq!(1, result);
    assert!(display.contains("Unknown component \"NoMatchComponent\"."));
}

#[test]
fn testNotLiveComponentsIsNotListed() {
    let mut command_tester = create_command_tester();
    let (result, display) = command_tester.execute(php_array! { "name" => "SimpleTwigComponent" });

    assert_eq!(1, result);
    assert!(display.contains("Unknown component \"SimpleTwigComponent\"."));
}

#[test]
fn testWithOnePartialMatchComponent() {
    let mut command_tester = create_command_tester();
    command_tester.tester.set_inputs(Vec::<String>::new());
    let (result, display) = command_tester.execute(php_array! { "name" => "todo_list_" });

    assert_eq!(0, result);
    // Choices
    assert!(!display.contains("] todo_list\\n"));
    assert!(display.contains("] todo_list_with_keys"));
    // Component table
    assert!(display.contains("Component\\TodoListWithKeysComponent"));
}

#[test]
fn testWithMultiplePartialMatchComponent() {
    let mut command_tester = create_command_tester();
    command_tester.tester.set_inputs(["todo_list"]);
    let (result, display) = command_tester.execute(php_array! { "name" => "todo_" });

    assert_eq!(0, result);
    // Choices
    assert!(display.contains("Select one of the following component to display its information"));
    assert!(display.contains("] todo_item"));
    assert!(display.contains("] todo_list"));
    assert!(display.contains("] todo_list_with_keys"));
    // Component table
    assert!(!display.contains("Component\\TodoItemComponent"));
    assert!(display.contains("Component\\TodoListComponent"));
    assert!(!display.contains("Component\\TodoListWithKeysComponent"));
}

#[test]
fn testComponent() {
    let mut command_tester = create_command_tester();
    let (status, display) = command_tester.execute(php_array! { "name" => "component1" });

    assert_eq!(0, status, "{display}");

    table_display_check(&display);
    assert!(display.contains("component1"));
    assert!(display.contains("Component\\Component1"));
}

#[test]
fn testLivePropsWithFieldName() {
    let mut command_tester = create_command_tester();
    let (status, display) = command_tester.execute(php_array! { "name" => "component3" });

    assert_eq!(0, status, "{display}");

    table_display_check(&display);
    assert!(display.contains("component3"));
    assert!(display.contains("LiveProps"));
    assert!(
        display.contains("$prop1 (fieldName: \"myProp1\")"),
        "{display}"
    );
    assert!(
        display.contains("$prop2 (fieldName: \"getProp2Name()\""),
        "{display}"
    );
}

#[test]
fn testLivePropsWithUrlMapping() {
    let mut command_tester = create_command_tester();
    let (status, display) =
        command_tester.execute(php_array! { "name" => "component_with_url_bound_props" });

    assert_eq!(0, status, "{display}");

    table_display_check(&display);
    assert!(display.contains("component_with_url_bound_props"));
    assert!(display.contains("LiveProps"));
    assert!(
        display.contains(
            "$pathPropWithAlias (writable: true, url: {\"as\":\"pathAlias\",\"mapPath\":true})"
        ),
        "{display}"
    );
}

#[test]
fn testLivePropsDeclaredInParentClass() {
    let mut command_tester = create_command_tester();
    let (status, display) =
        command_tester.execute(php_array! { "name" => "with_inherited_live_props" });

    assert_eq!(0, status, "{display}");

    table_display_check(&display);
    assert!(
        display.contains("string $query = \"shoes\" (writable: true)"),
        "{display}"
    );
    assert!(display.contains("int $page = 1"), "{display}");
}

#[test]
fn testWithLiveListeners() {
    let mut command_tester = create_command_tester();
    let (status, display) = command_tester.execute(php_array! { "name" => "component2" });

    assert_eq!(0, status, "{display}");

    table_display_check(&display);
    assert!(display.contains("component2"));
    assert!(display.contains("LiveListeners"));
    assert!(
        display.contains("triggerIncrease => increaseEvent1 (int $amount = 1)"),
        "{display}"
    );
    assert!(
        display.contains("triggerIncrease => increaseEvent2 (int $amount = 1)"),
        "{display}"
    );
}
