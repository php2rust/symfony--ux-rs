//! Port of tests/Exception/ExceptionValueTest.php.
//!
//! Upstream: symfony/ux-pagination tests/Exception/ExceptionValueTest.php

use symfony_ux_pagination::exception::Error;

#[test]
fn testInvalidCursorPreservesMessageAndPreviousException() {
    let previous = Error::Thrown {
        class: "RuntimeException".to_owned(),
        message: "decoder failed".to_owned(),
    };
    let exception = Error::invalid_cursor("Bad cursor.", Some(previous.clone()));

    assert_eq!("Bad cursor.", exception.message());
    assert_eq!(Some(&previous), exception.previous());
    assert_eq!(Some(400), exception.status_code());
}

#[test]
fn testOffsetLimitPreservesContext() {
    let exception = Error::OffsetLimitExceeded {
        page: 51,
        per_page: 20,
        maximum_offset: 1000,
    };

    let Error::OffsetLimitExceeded {
        page,
        per_page,
        maximum_offset,
    } = &exception
    else {
        unreachable!()
    };
    assert_eq!(51, *page);
    assert_eq!(20, *per_page);
    assert_eq!(1000, *maximum_offset);
    assert!(exception.message().contains("cursor pagination"));
    assert_eq!(Some(400), exception.status_code());
}

#[test]
fn testNavigationTooLargeExplainsTheLimit() {
    let exception = Error::NavigationTooLarge {
        requested_pages: 500,
        maximum_pages: 100,
    };

    assert!(exception.message().contains("500 pagination links"));
    assert!(exception.message().contains("limited to 100 pages"));
}
