//! Port of tests/DropzoneBundleTest.php.
//!
//! Upstream: symfony/ux-dropzone tests/DropzoneBundleTest.php

use php_value::compare::loose_equals;
use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_dependency_injection::kernel::KernelInterface as _;

use crate::test_kernel::{Use, Which, kernel};

#[rstest]
#[case::empty(Which::Empty)]
#[case::framework(Which::Framework)]
#[case::twig(Which::Twig)]
fn testBootKernel(#[case] which: Which) {
    let kernel = kernel(which, Use::Boot);
    kernel.boot().unwrap();
    assert!(
        kernel
            .get_bundles()
            .iter()
            .any(|(name, _)| name == "DropzoneBundle")
    );
}

#[test]
fn testFormThemeMerging() {
    let kernel = kernel(Which::Twig, Use::Boot);
    kernel.boot().unwrap();

    // assertEquals()
    assert!(loose_equals(
        &Value::Array(PhpArray::list(
            [
                "form_div_layout.html.twig",
                "@Dropzone/form_theme.html.twig",
                "form_theme.html.twig",
            ]
            .map(Value::from)
        )),
        &kernel
            .get_container()
            .unwrap()
            .get_parameter("twig.form.resources")
            .unwrap()
    ));
}
