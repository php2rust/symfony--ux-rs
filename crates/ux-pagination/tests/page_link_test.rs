//! Port of tests/PageLinkTest.php.
//!
//! Upstream: symfony/ux-pagination tests/PageLinkTest.php

use symfony_ux_pagination::navigation::page_link::PageLink;

#[test]
fn testConstructorSetsProperties() {
    let link = PageLink::new(5, "/items?page=5", true, false);

    assert_eq!(5, link.page);
    assert_eq!("/items?page=5", link.url);
    assert!(link.is_current);
    assert!(!link.is_gap);
    assert_eq!(5, link.get_page());
    assert_eq!("/items?page=5", link.get_url());
    assert!(link.is_current());
    assert!(!link.is_gap());
}

#[test]
fn testGapLink() {
    let link = PageLink::new(0, "", false, true);

    assert!(link.is_gap);
    assert!(!link.is_current);
}

#[test]
fn testRegularLink() {
    let link = PageLink::new(3, "/items?page=3", false, false);

    assert_eq!(3, link.page);
    assert!(!link.is_current);
    assert!(!link.is_gap);
}
