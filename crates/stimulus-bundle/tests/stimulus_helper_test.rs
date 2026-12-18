//! tests/Helper/StimulusHelperTest.php. `testIsAutowirable` boots
//! upstream's `StimulusIntegrationTestKernel` (`test_kernel`).
//!
//! Upstream: symfony/stimulus-bundle tests/Helper/StimulusHelperTest.php

use php_value::{PhpArray, PhpObject, php_array};
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_stimulus_bundle::dto::stimulus_attributes::CLASS;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::Environment;

use crate::test_kernel::{
    AUTOWIRED_STIMULUS_HELPER_CONSUMER, AutowiredStimulusHelperConsumer, integration_kernel,
    one_at_a_time,
};
use crate::{bare_twig, pairs, strings};

#[rstest]
fn testCreateStimulusAttributes(bare_twig: Environment) {
    let helper = StimulusHelper::new(Some(&bare_twig));
    let attributes = helper.create_stimulus_attributes();

    // assertInstanceOf(StimulusAttributes::class, $attributes)
    assert_eq!(CLASS, attributes.class());
}

#[rstest]
fn testIsAutowirable() {
    let _one = one_at_a_time();
    let kernel = integration_kernel().unwrap();
    kernel.boot().unwrap();

    let consumer = kernel
        .get_container()
        .unwrap()
        .get(
            AUTOWIRED_STIMULUS_HELPER_CONSUMER,
            InvalidBehavior::Exception,
        )
        .unwrap()
        .unwrap();
    let consumer = consumer
        .as_object()
        .and_then(|object| object.downcast_ref::<AutowiredStimulusHelperConsumer>())
        .expect("the consumer");
    let attributes = consumer.stimulus_helper().create_stimulus_attributes();
    attributes
        .add_controller(
            b"country-picker",
            &php_array!["locale" => "fr"],
            &PhpArray::new(),
            &PhpArray::new(),
        )
        .unwrap();
    attributes
        .add_target(b"country-picker", Some(b"select"))
        .unwrap();
    attributes
        .add_action(
            b"country-picker",
            b"refresh",
            Some(b"change"),
            &PhpArray::new(),
        )
        .unwrap();

    // the exact attributes the documented form type example claims to produce
    assert_eq!(
        pairs(&strings(&[
            ("data-controller", "country-picker"),
            ("data-action", "change->country-picker#refresh"),
            ("data-country-picker-target", "select"),
            ("data-country-picker-locale-value", "fr"),
        ])),
        pairs(&attributes.to_array().unwrap())
    );
    let _ = kernel.shutdown();
}

/// `new StimulusHelper(null)` escapes as a new `Environment` does.
#[rstest]
fn without_an_environment_the_helper_escapes_as_a_new_one() {
    let attributes = StimulusHelper::new(None).create_stimulus_attributes();
    attributes.add_attribute(b"a", b"<").unwrap();
    assert_eq!(b"a=\"&lt;\"", attributes.render().unwrap().as_bytes());
}
