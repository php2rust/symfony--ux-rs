//! tests/Integration/Command/WarmCacheCommandTest.php: `ux:icons:warm-cache`
//! on a booted `TestKernel`; its Iconify icons come from the live
//! api.iconify.design (the test is skipped without it).
//!
//! Upstream: symfony/ux-icons tests/Integration/Command/WarmCacheCommandTest.php

use crate::console::{execute_console_command, iconify_online};

const CLASS: &str = "Symfony\\UX\\Icons\\Tests\\Integration\\Command\\WarmCacheCommandTest";

#[test]
fn testCanWarmCache() {
    if !iconify_online() {
        return;
    }
    let (status, output) = execute_console_command(CLASS, "ux:icons:warm-cache -v");
    assert_eq!(0, status, "{output}");
    for expected in [
        "Warming the icon cache...",
        "Warmed icon user.",
        "Warmed icon sub:check.",
        "Warmed icon iconamoon:3d-duotone.",
        "Warmed icon flag:eu-4x3.",
        // provided by InMemoryIconFinder, not found in any template
        "Warmed icon lucide:mail.",
        "Icon cache warmed.",
    ] {
        assert!(output.contains(expected), "{expected}: {output}");
    }
}
