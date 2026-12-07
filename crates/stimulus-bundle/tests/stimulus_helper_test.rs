//! tests/Helper/StimulusHelperTest.php. `testIsAutowirable` boots a
//! kernel and is pending (no dependency-injection container yet).
//!
//! Upstream: symfony/stimulus-bundle tests/Helper/StimulusHelperTest.php

use php_value::PhpObject;
use rstest::rstest;
use symfony_stimulus_bundle::dto::stimulus_attributes::CLASS;
use symfony_stimulus_bundle::helper::stimulus_helper::StimulusHelper;
use twig::Environment;

use crate::bare_twig;

#[rstest]
fn testCreateStimulusAttributes(bare_twig: Environment) {
    let helper = StimulusHelper::new(Some(&bare_twig));
    let attributes = helper.create_stimulus_attributes();

    // assertInstanceOf(StimulusAttributes::class, $attributes)
    assert_eq!(CLASS, attributes.class());
}

/// `new StimulusHelper(null)` escapes as a new `Environment` does.
#[rstest]
fn without_an_environment_the_helper_escapes_as_a_new_one() {
    let attributes = StimulusHelper::new(None).create_stimulus_attributes();
    attributes.add_attribute(b"a", b"<").unwrap();
    assert_eq!(b"a=\"&lt;\"", attributes.render().unwrap().as_bytes());
}
