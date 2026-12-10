//! `ux:icons:warm-cache` on a warmer of in-memory icons, with the
//! assertions of upstream's Integration `WarmCacheCommandTest` (which needs
//! a booted kernel with the `twig` service).
//!
//! Upstream: none

use php_value::PhpArray;
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_console::output::output::{VERBOSITY_NORMAL, VERBOSITY_VERBOSE};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_ux_icons::command::warm_cache_command::WarmCacheCommand;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_cache_warmer::IconCacheWarmer;
use symfony_ux_icons::registry::cache_icon_registry::CacheIconRegistry;

use crate::util::{InMemoryIconFinder, InMemoryIconRegistry};

fn execute(verbosity: i64) -> (i64, String) {
    let registry = InMemoryIconRegistry::new(vec![
        ("user", Icon::new("<path d=\"user\"/>", PhpArray::new())),
        (
            "lucide:mail",
            Icon::new("<path d=\"mail\"/>", PhpArray::new()),
        ),
    ]);
    let warmer = IconCacheWarmer::new(
        CacheIconRegistry::new(registry, ArrayAdapter::new()),
        InMemoryIconFinder::new(&["user", "lucide:mail", "not:found"]),
    );
    let mut tester = CommandTester::new(WarmCacheCommand::command(Box::new(warmer)).unwrap());
    let status = tester
        .execute(
            PhpArray::new(),
            ExecuteOptions {
                verbosity: Some(verbosity),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    (status, tester.get_display(false).unwrap())
}

#[rstest]
#[case::comment("Warming the icon cache...")]
#[case::warmed("Warmed icon user.")]
#[case::warmed_prefixed("Warmed icon lucide:mail.")]
#[case::failed("Failed to warm (potential) icon not:found.")]
#[case::success("Icon cache warmed.")]
fn verbose_output_contains(#[case] expected: &str) {
    let (status, display) = execute(VERBOSITY_VERBOSE);
    assert_eq!(0, status);
    assert!(display.contains(expected), "{display}");
}

#[rstest]
fn normal_output_has_no_icon_names() {
    let (status, display) = execute(VERBOSITY_NORMAL);
    assert_eq!(0, status);
    assert!(!display.contains("Warmed icon"), "{display}");
    assert!(display.contains("Icon cache warmed."), "{display}");
}
