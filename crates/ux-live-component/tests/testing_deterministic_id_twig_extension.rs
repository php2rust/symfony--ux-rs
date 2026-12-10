//! tests/Fixtures/TestingDeterministicIdTwigExtension.php: the
//! `get_id_for_test` function, which calls the test kernel's
//! `DeterministicTwigIdCalculator` (the runtime function is
//! `deterministic_twig_id_calculator_test::get_id_for_test`).
//!
//! The build script includes this file, so it only uses `twig`.
//!
//! Upstream: none

use std::any::Any;

use twig::TwigCallable;
use twig::extension::Extension;

/// `TestingDeterministicIdTwigExtension`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TestingDeterministicIdTwigExtension;

impl Extension for TestingDeterministicIdTwigExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\TestingDeterministicIdTwigExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function(
                "get_id_for_test",
                Some("[Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\TestingDeterministicIdTwigExtension, getIdForTest]"),
            )
            .rust(
                "crate::deterministic_twig_id_calculator_test::get_id_for_test",
                Vec::new(),
            ),
        ]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
