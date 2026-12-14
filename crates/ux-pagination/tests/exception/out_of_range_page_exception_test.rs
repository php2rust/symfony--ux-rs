//! Port of tests/Exception/OutOfRangePageExceptionTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Exception/OutOfRangePageExceptionTest.php

use symfony_ux_pagination::exception::Error;

/// `new OutOfRangePageException($requestedPage, $lastPage)`.
const fn exception(requested_page: i64, last_page: i64) -> Error {
    Error::OutOfRangePage {
        requested_page,
        last_page,
    }
}

#[test]
fn testPagesAreExposed() {
    let Error::OutOfRangePage {
        requested_page,
        last_page,
    } = exception(12, 5)
    else {
        unreachable!()
    };

    assert_eq!(12, requested_page);
    assert_eq!(5, last_page);
}

#[test]
fn testMessageContainsPages() {
    let message = exception(12, 5).message();

    assert!(message.contains("12"));
    assert!(message.contains('5'));
}

#[test]
fn testIsANotFoundHttpException() {
    assert!(
        exception(2, 1)
            .is_instance_of("Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException")
    );
}
