//! Port of tests/Exception/ExceptionInterfaceTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Exception/ExceptionInterfaceTest.php

use rstest::rstest;
use symfony_ux_pagination::exception::{EXCEPTION_INTERFACE, Error, INVALID_ARGUMENT_EXCEPTION};
use symfony_ux_pagination::navigation::navigation::Navigation;
use symfony_ux_pagination::navigation::navigation_mode::NavigationMode;
use symfony_ux_pagination::navigation::pagination_url_generator::PaginationUrlGenerator;

#[rstest]
#[case::InvalidArgumentException(Error::invalid_argument(""))]
#[case::InvalidCursorException(Error::invalid_cursor_value())]
#[case::NavigationTooLargeException(Error::NavigationTooLarge { requested_pages: 0, maximum_pages: 0 })]
#[case::OffsetLimitExceededException(Error::OffsetLimitExceeded { page: 0, per_page: 0, maximum_offset: 0 })]
#[case::OutOfRangePageException(Error::OutOfRangePage { requested_page: 0, last_page: 0 })]
#[case::RuntimeException(Error::runtime(""))]
#[case::UnsupportedDoctrineQueryException(Error::UnsupportedDoctrineQuery(String::new()))]
fn testPublicExceptionImplementsPackageMarker(#[case] exception: Error) {
    // is_subclass_of($exception, ExceptionInterface::class)
    assert!(exception.is_instance_of(EXCEPTION_INTERFACE));
    assert_ne!(EXCEPTION_INTERFACE, exception.class());
}

#[test]
fn testPackageErrorsCanBeCaughtByTheMarker() {
    let error = Navigation::new(
        1,
        Some(10),
        PaginationUrlGenerator::default(),
        NavigationMode::Sliding,
        -1,
    )
    .unwrap_err();

    assert!(error.is_instance_of(EXCEPTION_INTERFACE));
    assert!(error.is_instance_of(INVALID_ARGUMENT_EXCEPTION));
}
