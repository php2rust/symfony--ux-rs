//! Port of `MissingOptionalDependencyTest`: the kernel of
//! `Isolation/isolated_boot.php`, whose autoloader hides the packages.
//!
//! Upstream: symfony/ux-upload tests/Bundle/MissingOptionalDependencyTest.php

use rstest::rstest;

use super::{csrf_token, new_session};
use crate::test_kernel::{TestKernel, boot};

const CONSOLE: &str = "Symfony\\Component\\Console\\";
const COMMAND: &str = "ux_upload.command.cleanup";

#[rstest]
fn testBundleBootsWithoutConsole() {
    let kernel = boot(TestKernel::Isolated(&[CONSOLE])).unwrap();
    assert!(!kernel.has(COMMAND));
}

#[rstest]
fn testBundleBootsWithNoOptionalPackages() {
    let kernel = boot(TestKernel::Isolated(&[
        "League\\Flysystem\\",
        CONSOLE,
        "Symfony\\Component\\Security\\Csrf\\",
        "Symfony\\Component\\Messenger\\",
        "Symfony\\Component\\Validator\\",
        "Symfony\\Component\\Translation\\",
        "Symfony\\Component\\AssetMapper\\",
    ]))
    .unwrap();

    // `'action' => 'create_form'`; without a token manager there is no token.
    assert_eq!(csrf_token(&kernel, &new_session()), "");
    assert!(!kernel.has(COMMAND));
}
