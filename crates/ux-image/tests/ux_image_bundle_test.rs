//! Upstream: symfony/ux-image tests/UXImageBundleTest.php

use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_ux_image::ux_image_bundle::UxImageBundle;

#[test]
fn testBundleHasTheExpectedExtensionAlias() {
    let extension = UxImageBundle::bundle()
        .get_container_extension()
        .unwrap()
        .expect("an extension");

    assert_eq!(extension.get_alias(), "ux_image");
}
