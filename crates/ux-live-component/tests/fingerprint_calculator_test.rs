//! Port of tests/Unit/Util/FingerprintCalculatorTest.php and
//! tests/Integration/Util/FingerprintCalculatorTest.php: the calculator
//! is built as the container builds `ux.live_component.fingerprint_calculator`
//! (the test kernel's secret). The metadata mocks return the input props:
//! the props are live props that accept updates from the parent.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Util/FingerprintCalculatorTest.php tests/Integration/Util/FingerprintCalculatorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc, as PHPUnit shares the test case"
)]

use std::rc::Rc;

use foundry::persistence::functions::persist;
use foundry::persistence::persistent_object_factory::Attributes;
use php_value::value::same_object;
use php_value::{PhpArray, Value, php_array};
use php2rust_doctrine_orm::object::clone_object;
use rstest::rstest;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs};
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;
use symfony_ux_live_component::util::fingerprint_calculator::FingerprintCalculator;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

use crate::foundry::FoundryTest;
use crate::test_kernel::{kernel_test_case, one_at_a_time};

const INTEGRATION: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Integration\\Util\\FingerprintCalculatorTest";
const ENTITY1: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\Entity1";

/// The mock's `getOnlyPropsThatAcceptUpdatesFromParent([$entity])`
/// returning `[$entity]`: prop `0` accepts updates from the parent.
fn metadata_keeping_prop_0() -> LiveComponentMetadata {
    LiveComponentMetadata::new(
        ComponentMetadata::new(PhpArray::new()),
        vec![LivePropMetadata::new(
            "0",
            LiveProp::new(LivePropArgs {
                update_from_parent: true,
                ..LivePropArgs::default()
            })
            .unwrap(),
            None,
        )],
    )
}

#[test]
fn testFingerprintEqual() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(INTEGRATION));
    let _foundry = FoundryTest::kernel(INTEGRATION, &case);

    let fingerprint_calculator = FingerprintCalculator::new(b"S3CRET").unwrap();
    let entity_one = persist(ENTITY1, Attributes::default()).unwrap();

    let entity_two = clone_object(&entity_one).unwrap();

    assert!(!same_object(&entity_one, &entity_two));

    let metadata1 = metadata_keeping_prop_0();
    let metadata2 = metadata_keeping_prop_0();

    assert_eq!(
        fingerprint_calculator
            .calculate_fingerprint(&PhpArray::list([Value::Object(entity_one)]), &metadata1),
        fingerprint_calculator
            .calculate_fingerprint(&PhpArray::list([Value::Object(entity_two)]), &metadata2)
    );

    case.tear_down().unwrap();
}

#[test]
fn testFingerprintNotEqual() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(INTEGRATION));
    let _foundry = FoundryTest::kernel(INTEGRATION, &case);

    let fingerprint_calculator = FingerprintCalculator::new(b"S3CRET").unwrap();

    let entity_one = persist(ENTITY1, Attributes::default()).unwrap();

    let entity_two = persist(ENTITY1, Attributes::default()).unwrap();

    let metadata1 = metadata_keeping_prop_0();
    let metadata2 = metadata_keeping_prop_0();

    assert_ne!(
        fingerprint_calculator
            .calculate_fingerprint(&PhpArray::list([Value::Object(entity_one)]), &metadata1),
        fingerprint_calculator
            .calculate_fingerprint(&PhpArray::list([Value::Object(entity_two)]), &metadata2)
    );

    case.tear_down().unwrap();
}

#[rstest]
fn testConstructWithEmptySecret() {
    let error = FingerprintCalculator::new(b"").unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
    assert_eq!(
        "A non-empty secret is required.",
        error.message.to_string_lossy()
    );
}

/// The integration test, its metadata mock returning `foo` only: with
/// `foo` the one prop that accepts updates from the parent.
#[rstest]
fn testFingerprintOnlyUsesPropsThatAcceptUpdates() {
    let calculator = FingerprintCalculator::new(b"S3CRET").unwrap();
    let metadata = LiveComponentMetadata::new(
        ComponentMetadata::new(PhpArray::new()),
        vec![
            LivePropMetadata::new(
                "foo",
                LiveProp::new(LivePropArgs {
                    update_from_parent: true,
                    ..LivePropArgs::default()
                })
                .unwrap(),
                None,
            ),
            LivePropMetadata::new("bar", LiveProp::default(), None),
        ],
    );
    let input_props = php_array!["foo" => "fooValue", "bar" => "barValue"];

    assert_eq!(
        "SRfLHaj7eA9qpiz5/qR32jTsdsmbDit4ejkMigdisGY=",
        calculator.calculate_fingerprint(&input_props, &metadata)
    );
}

/// No prop accepts updates from the parent: an empty fingerprint.
#[rstest]
fn empty_fingerprint_without_props_from_the_parent() {
    let calculator = FingerprintCalculator::new(b"S3CRET").unwrap();
    let metadata = LiveComponentMetadata::new(ComponentMetadata::new(PhpArray::new()), Vec::new());

    assert_eq!(
        "",
        calculator.calculate_fingerprint(&php_array!["foo" => "fooValue"], &metadata)
    );
}
