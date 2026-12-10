//! Port of tests/Unit/Util/FingerprintCalculatorTest.php, and the
//! fingerprint upstream's integration test expects.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Util/FingerprintCalculatorTest.php

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs};
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;
use symfony_ux_live_component::util::fingerprint_calculator::FingerprintCalculator;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

#[rstest]
fn testConstructWithEmptySecret() {
    let error = FingerprintCalculator::new(b"").unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
    assert_eq!(
        "A non-empty secret is required.",
        error.message.to_string_lossy()
    );
}

/// tests/Integration/Util/FingerprintCalculatorTest.php's
/// testFingerprintOnlyUsesPropsThatAcceptUpdates, its fingerprint for the
/// test kernel's secret (`'S3CRET'`) without the kernel: only `foo`
/// accepts updates from the parent. The upstream test stays pending until
/// the kernel gives the `ux.live_component.fingerprint_calculator`
/// service.
#[rstest]
fn fingerprint_of_the_props_that_accept_updates() {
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
