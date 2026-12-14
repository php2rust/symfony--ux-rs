//! Port of tests/NavigationTest.php.
//!
//! Upstream: symfony/ux-pagination tests/NavigationTest.php

use symfony_ux_pagination::exception::Error;
use symfony_ux_pagination::navigation::navigation::Navigation;
use symfony_ux_pagination::navigation::navigation_mode::NavigationMode;
use symfony_ux_pagination::navigation::page_link::PageLink;
use symfony_ux_pagination::navigation::pagination_url_generator::PaginationUrlGenerator;

/// `navigation($current, $total, $mode, $size)`.
fn navigation_with(current: i64, total: i64, mode: NavigationMode, size: i64) -> Navigation {
    let generator = PaginationUrlGenerator::with_base_path("/items");
    Navigation::new(current, Some(total), generator, mode, size).unwrap()
}

/// `navigation($current, $total)`.
fn navigation(current: i64, total: i64) -> Navigation {
    navigation_with(current, total, NavigationMode::Sliding, 5)
}

/// `toArray($nav)`.
fn to_array(nav: &Navigation) -> Vec<PageLink> {
    nav.links().unwrap()
}

/// The links as `'...'` (a gap) or the page number.
fn pages(links: &[PageLink]) -> Vec<String> {
    links
        .iter()
        .map(|l| {
            if l.is_gap {
                "...".to_owned()
            } else {
                l.page.to_string()
            }
        })
        .collect()
}

/// `assertContains($needle, $pages)`.
fn contains(pages: &[String], needle: &str) -> bool {
    pages.iter().any(|page| page == needle)
}

/// A navigation on `/items` with no total, or a total of 0.
fn empty(total: Option<i64>) -> Navigation {
    let generator = PaginationUrlGenerator::with_base_path("/items");
    Navigation::new(1, total, generator, NavigationMode::Sliding, 5).unwrap()
}

#[test]
fn testSlidingDefault() {
    let nav = navigation(5, 20);
    let pages = pages(&to_array(&nav));

    // Should contain: 1, ..., 3, 4, [5], 6, 7, ..., 20
    assert!(contains(&pages, "1"));
    assert!(contains(&pages, "5"));
    assert!(contains(&pages, "20"));
    assert!(contains(&pages, "..."));
}

#[test]
fn testSlidingFirstPage() {
    let links = to_array(&navigation(1, 20));

    // First page: no gap before, range starts at 1
    let first = &links[0];
    assert_eq!(1, first.page);
    assert!(first.is_current);
    assert!(!first.is_gap);
}

#[test]
fn testSlidingLastPage() {
    let links = to_array(&navigation(20, 20));

    let last = links.last().unwrap();
    assert_eq!(20, last.page);
    assert!(last.is_current);
}

#[test]
fn testSlidingSize() {
    let links = to_array(&navigation_with(10, 20, NavigationMode::Sliding, 7));

    assert_eq!(
        vec![
            "1", "...", "7", "8", "9", "10", "11", "12", "13", "...", "20"
        ],
        pages(&links)
    );
}

#[test]
fn testSlidingRejectsEmptySize() {
    let generator = PaginationUrlGenerator::with_base_path("/items");
    let error = Navigation::new(10, Some(20), generator, NavigationMode::Sliding, 0).unwrap_err();
    assert!(error.is_instance_of("InvalidArgumentException"));
}

#[test]
fn testFixedMode() {
    let links = to_array(&navigation_with(3, 20, NavigationMode::Fixed, 5));

    assert_ne!(0, links.len());
    // All links should have URLs or be gaps
    for link in &links {
        if !link.is_gap {
            assert_ne!(0, link.url.len());
        }
    }
}

#[test]
fn testFixedRejectsSizeBelowOne() {
    let generator = PaginationUrlGenerator::with_base_path("/items");
    let error = Navigation::new(3, Some(20), generator, NavigationMode::Fixed, 0).unwrap_err();
    assert!(error.is_instance_of("InvalidArgumentException"));
}

#[test]
fn testFullMode() {
    let links = to_array(&navigation_with(3, 10, NavigationMode::Full, 500));

    // Should have exactly 10 links, no gaps
    assert_eq!(10, links.len());
    for (i, link) in (1_i64..).zip(&links) {
        assert_eq!(i, link.page);
        assert!(!link.is_gap);
    }

    // Page 3 should be current
    assert!(links[2].is_current);
    assert!(!links[0].is_current);
}

#[test]
fn testFullModeRefusesAnUnboundedNumberOfLinks() {
    let nav = navigation_with(3, 501, NavigationMode::Full, 500);

    let error = nav.links().unwrap_err();
    assert!(matches!(error, Error::NavigationTooLarge { .. }));
    assert!(error.message().contains("limited to 500 pages"));
}

#[test]
fn testFullModeAcceptsAnExplicitHigherLimit() {
    let nav = navigation_with(3, 501, NavigationMode::Full, 501);

    assert_eq!(501, nav.count().unwrap());
}

#[test]
fn testNullTotalPagesYieldsNothing() {
    assert_eq!(0, empty(None).count().unwrap());
}

#[test]
fn testZeroTotalPagesYieldsNothing() {
    let nav = empty(Some(0));

    assert_eq!(0, nav.count().unwrap());
    assert_eq!(0, to_array(&nav).len());
}

/// The count of a sliding navigation equals its number of links.
fn count_sliding(current: i64, total: i64) {
    let nav = navigation(current, total);

    // Count should match the number of iterated links
    let links = to_array(&nav);
    assert_eq!(i64::try_from(links.len()).unwrap(), nav.count().unwrap());
}

#[test]
fn testCountSlidingMode() {
    count_sliding(5, 20);
}

#[test]
fn testCountSlidingModeFirstPage() {
    count_sliding(1, 20);
}

#[test]
fn testCountSlidingModeLastPage() {
    count_sliding(20, 20);
}

#[test]
fn testCountSlidingModeSmallRange() {
    count_sliding(2, 3);
}

/// The count of a fixed navigation equals its number of links.
fn count_fixed(current: i64) {
    let nav = navigation_with(current, 20, NavigationMode::Fixed, 5);
    let links = to_array(&nav);
    assert_eq!(i64::try_from(links.len()).unwrap(), nav.count().unwrap());
}

#[test]
fn testCountFixedMode() {
    count_fixed(7);
}

#[test]
fn testCountFixedModeFirstBlock() {
    count_fixed(1);
}

#[test]
fn testCountFixedModeLastBlock() {
    count_fixed(20);
}

#[test]
fn testCountFullMode() {
    let nav = navigation_with(5, 15, NavigationMode::Full, 500);
    assert_eq!(15, nav.count().unwrap());
}

#[test]
fn testCountNullTotalPages() {
    assert_eq!(0, empty(None).count().unwrap());
}

#[test]
fn testCountZeroTotalPages() {
    assert_eq!(0, empty(Some(0)).count().unwrap());
}

#[test]
fn testFixedModeMiddleBlock() {
    // Page 12 of 30 with block size 5: current block is [11-15]
    let links = to_array(&navigation_with(12, 30, NavigationMode::Fixed, 5));

    assert_ne!(0, links.len());
    // First block [1-5] + gap + current block [11-15] + gap + last block [26-30]
    let pages = pages(&links);
    assert!(contains(&pages, "1"));
    assert!(contains(&pages, "12"));
    assert!(contains(&pages, "30"));
    assert!(contains(&pages, "..."));
}

#[test]
fn testFixedModeAdjacentBlocks() {
    // Page 6 of 20 with block size 5: current block is [6-10], adjacent to first block [1-5]
    let links = to_array(&navigation_with(6, 20, NavigationMode::Fixed, 5));

    assert_ne!(0, links.len());
    let pages = pages(&links);
    assert!(contains(&pages, "1"));
    assert!(contains(&pages, "6"));
}

#[test]
fn testFixedModeLastBlock() {
    // Page 19 of 20 with block size 5: current block is [16-20] which IS the last block
    let links = to_array(&navigation_with(19, 20, NavigationMode::Fixed, 5));

    assert_ne!(0, links.len());
    assert_eq!(20, links.last().unwrap().page);
}

#[test]
fn testSlidingNearStartNoGapBefore() {
    // Page 2 of 20 with default proximity: range starts at 1, no gap before
    let links = to_array(&navigation(2, 20));

    assert_eq!(1, links[0].page);
    assert!(!links[0].is_gap);
}

#[test]
fn testSlidingNearEndNoGapAfter() {
    // Page 19 of 20: range ends at 20, no gap after
    let links = to_array(&navigation(19, 20));

    let last = links.last().unwrap();
    assert_eq!(20, last.page);
    assert!(!last.is_gap);
}

#[test]
fn testSlidingGapOnBothSides() {
    let links = to_array(&navigation(10, 20));

    // Should have gaps both before and after the range
    assert_eq!(2, links.iter().filter(|l| l.is_gap).count());
}

#[test]
fn testSlidingNoGapWhenRangeAdjacentToFirst() {
    // Page 3 of 20 with size 5: range [1..5], no gap before
    let links = to_array(&navigation_with(3, 20, NavigationMode::Sliding, 5));

    // First link should be page 1, not a gap
    assert!(!links[0].is_gap);
    assert_eq!(1, links[0].page);
}

#[test]
fn testSlidingNoGapWhenRangeAdjacentToLast() {
    // Page 18 of 20 with size 5: range [16..20], no gap after
    let links = to_array(&navigation_with(18, 20, NavigationMode::Sliding, 5));

    let last = links.last().unwrap();
    assert!(!last.is_gap);
    assert_eq!(20, last.page);
}
