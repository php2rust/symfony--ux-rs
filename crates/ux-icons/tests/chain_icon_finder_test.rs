//! tests/Unit/Finder/ChainIconFinderTest.php: names and assertions are
//! PHPUnit's.
//!
//! Upstream: symfony/ux-icons tests/Unit/Finder/ChainIconFinderTest.php

use rstest::rstest;
use symfony_ux_icons::finder::chain_icon_finder::ChainIconFinder;
use symfony_ux_icons::icon_finder_interface::IconFinderInterface;

use crate::util::InMemoryIconFinder;

/// `iterator_to_array($finder->icons(), false)`.
fn icons(finder: &ChainIconFinder) -> Vec<String> {
    finder.icons().map(Result::unwrap).collect()
}

#[rstest]
fn testMergesIconsFromAllFinders() {
    let finder = ChainIconFinder::new(vec![
        Box::new(InMemoryIconFinder::new(&["lucide:circle", "flag:eu-4x3"])),
        Box::new(InMemoryIconFinder::new(&["tabler:mail"])),
    ]);

    assert_eq!(
        icons(&finder),
        ["lucide:circle", "flag:eu-4x3", "tabler:mail"]
    );
}

#[rstest]
fn testDuplicateIconsAreReturnedOnce() {
    let finder = ChainIconFinder::new(vec![
        Box::new(InMemoryIconFinder::new(&["lucide:circle", "tabler:mail"])),
        Box::new(InMemoryIconFinder::new(&["tabler:mail"])),
    ]);

    assert_eq!(icons(&finder), ["lucide:circle", "tabler:mail"]);
}

#[rstest]
fn testNoFinders() {
    assert_eq!(
        icons(&ChainIconFinder::new(Vec::new())),
        Vec::<String>::new()
    );
}
