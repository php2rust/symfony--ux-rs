//! Port of `Functional\BuildConfigurationsCommandTest`: the command and
//! the dev server listener in the test kernel.
//!
//! Upstream: symfony/ux-native tests/Functional/BuildConfigurationsCommandTest.php

use std::fs;

use php_value::{PhpArray, Value};
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::console::Application;
use symfony_framework_bundle::test::web_test_assertions::assert_response_is_successful;
use symfony_framework_bundle::test::{KernelTestCase, SharedClient, TestKernel, WebTestCase};

use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\Native\\Tests\\Functional\\BuildConfigurationsCommandTest";

/// `self::$kernel->getCacheDir()`.
fn cache_dir(case: &KernelTestCase<Hooks>) -> String {
    case.kernel().expect("the booted kernel").get_cache_dir()
}

/// `cleanup()`: the `filesystem` service removes the output directory.
fn cleanup(case: &KernelTestCase<Hooks>) {
    let filesystem = case
        .with_test_container(|container| container.get("filesystem", InvalidBehavior::Exception))
        .expect("the filesystem service")
        .expect("the filesystem service");
    let output = format!("{}/output", cache_dir(case));
    let Value::Object(filesystem) = filesystem else {
        panic!("the filesystem service is an object");
    };
    filesystem
        .call_method("remove", &[Value::from(output)])
        .expect("Filesystem::remove()")
        .expect("remove");
}

/// `new CommandTester((new Application($kernel))->find('ux:native:build-configs'))`,
/// `execute([])`: the status code.
fn build_configs(kernel: TestKernel) -> i64 {
    let mut application = Application::new(kernel).expect("application");
    let command = application
        .find("ux:native:build-configs")
        .expect("command");
    let mut command_tester = CommandTester::new(command);
    let status = command_tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .expect("execute");
    let display = command_tester.get_display(false).expect("display");
    // $commandTester->assertCommandIsSuccessful()
    assert_eq!(0, status, "{display}");
    status
}

#[test]
fn testTheFilesAreCompiledWithTheCommand() {
    let _one = one_at_a_time();
    let case = kernel_test_case(CLASS);
    // Given
    let kernel = case.boot_kernel(&PhpArray::new()).expect("bootKernel");
    cleanup(&case);

    // When
    build_configs(kernel);

    // Then
    assert!(
        fs::metadata(format!("{}/output/config/ios_v1.json", cache_dir(&case)))
            .is_ok_and(|m| m.is_file())
    );
    cleanup(&case);
    case.tear_down().expect("tearDown()");
}

#[test]
fn testTheFilesAreCompiledFromAttribute() {
    let _one = one_at_a_time();
    let case = kernel_test_case(CLASS);
    // Given
    let kernel = case.boot_kernel(&PhpArray::new()).expect("bootKernel");
    cleanup(&case);

    // When
    build_configs(kernel);

    // Then
    let file = format!("{}/output/config/android_v1.json", cache_dir(&case));
    assert!(fs::metadata(&file).is_ok_and(|m| m.is_file()));
    let content = fs::read_to_string(&file).expect("android_v1.json");
    assert!(content.contains("\"use_local_db\": false"), "{content}");
    assert!(content.contains("/articles/.*"), "{content}");
    cleanup(&case);
    case.tear_down().expect("tearDown()");
}

/// `$client->request('GET', $uri)`: the response's `Content-Type` and
/// content, after `assertResponseIsSuccessful()`.
fn get(client: &SharedClient, uri: &str) -> (Option<String>, String) {
    client
        .with_mut(|browser| browser.request("GET", uri, RequestOptions::default()))
        .expect("GET");
    assert_response_is_successful("", None).expect("assertResponseIsSuccessful()");
    client.with(|browser| {
        let response = browser.get_internal_response().expect("response");
        (
            response.get_header("Content-Type"),
            response.get_content().to_string_lossy().into_owned(),
        )
    })
}

#[test]
fn testTheFilesAreServedInDev() {
    let _one = one_at_a_time();
    let case = WebTestCase::new(kernel_test_case(CLASS));
    // Given
    let client = case
        .create_client(&PhpArray::new(), &PhpArray::new())
        .expect("createClient()");
    cleanup(&case);
    build_configs(case.kernel().expect("the client's kernel"));

    // When
    let (content_type, content) = get(&client, "/config/ios_v1.json");

    // Then
    assert_eq!(Some("application/json"), content_type.as_deref());
    assert!(content.contains("\"use_local_db\":true"), "{content}");
    case.tear_down().expect("tearDown()");
}

#[test]
fn testTheAttributeConfigurationsAreServedInDev() {
    let _one = one_at_a_time();
    let case = WebTestCase::new(kernel_test_case(CLASS));
    // Given
    let client = case
        .create_client(&PhpArray::new(), &PhpArray::new())
        .expect("createClient()");
    cleanup(&case);

    // When
    let (content_type, content) = get(&client, "/config/android_v1.json");

    // Then
    assert_eq!(Some("application/json"), content_type.as_deref());
    assert!(content.contains("\"use_local_db\":false"), "{content}");
    assert!(content.contains("pull_to_refresh_enabled"), "{content}");
    case.tear_down().expect("tearDown()");
}
