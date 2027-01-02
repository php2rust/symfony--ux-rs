//! Port of `ChecksumCalculatorTest`.
//!
//! Upstream: symfony/ux-autocomplete tests/Unit/Calculator/ChecksumCalculatorTest.php

use php_value::{PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::definition::Definition;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior};
use symfony_ux_autocomplete::checksum::checksum_calculator::{self, ChecksumCalculator};
use symfony_ux_autocomplete::dependency_injection::service_objects;

#[fixture]
fn subject() -> ChecksumCalculator {
    ChecksumCalculator::new("s3cr3t")
}

fn calculate(subject: &ChecksumCalculator, data: &PhpArray, path: &str) -> String {
    subject.calculate_for_array(data, path.as_bytes()).unwrap()
}

#[test]
fn testCalculateChecksumWithAnEmptySecret() {
    let error = ChecksumCalculator::new("")
        .calculate_for_array(&php_array!["test" => "test"], b"/autocomplete/foo")
        .unwrap_err();

    assert_eq!("LogicException", error.class);
}

#[rstest]
fn testCalculateChecksumForArray(subject: ChecksumCalculator) {
    assert_eq!(
        "ExYweT4L8VQqISWjwKmJZ6+i0LZQaza2BAJ0whbN8Ck=",
        calculate(&subject, &php_array!["test" => "test"], "/autocomplete/foo"),
    );
}

#[rstest]
fn testCalculateTheSameChecksumForTheSameArrayButInDifferentOrder(subject: ChecksumCalculator) {
    assert_eq!(
        calculate(
            &subject,
            &php_array!["test" => "test", "test2" => "test2"],
            "/autocomplete/foo"
        ),
        calculate(
            &subject,
            &php_array!["test2" => "test2", "test" => "test"],
            "/autocomplete/foo"
        ),
    );
}

#[rstest]
fn testCalculateAnotherChecksumForAnotherPath(subject: ChecksumCalculator) {
    assert_ne!(
        calculate(&subject, &php_array!["test" => "test"], "/autocomplete/foo"),
        calculate(&subject, &php_array!["test" => "test"], "/autocomplete/bar"),
    );
}

#[rstest]
fn testCalculateAnotherChecksumForAFloatThanForAnInteger(subject: ChecksumCalculator) {
    assert_ne!(
        calculate(&subject, &php_array!["test" => 1], "/autocomplete/foo"),
        calculate(&subject, &php_array!["test" => 1.0], "/autocomplete/foo"),
    );
}

/// A form extension of an application calls the service by name.
#[rstest]
fn the_service_gives_the_checksum_by_name(subject: ChecksumCalculator) {
    let mut registry = ClassRegistry::new();
    service_objects::register_classes(&mut registry);
    let mut container = ContainerBuilder::default();
    container.set_class_registry(registry.into());
    let definition = Definition::new(Some(checksum_calculator::CLASS), php_array!["s3cr3t"]);
    container
        .set_definition("calculator", definition.set_public(true).clone())
        .unwrap();
    let data = php_array!["test" => "test"];

    let service = container
        .get("calculator", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let service = service.as_object().unwrap();
    let arguments = [data.clone().into(), "/autocomplete/foo".into()];
    let checksum = service.call_method("calculateForArray", &arguments);

    let expected = calculate(&subject, &data, "/autocomplete/foo");
    assert_eq!(checksum.unwrap().unwrap(), expected.into());
}
