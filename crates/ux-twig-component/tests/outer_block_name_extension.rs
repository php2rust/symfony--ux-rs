//! The `outer_block_name` function that
//! `testOuterBlocksAreConvertedForAContentCallingAFunctionThatReceivesTheContext`
//! of tests/Integration/Twig/ComponentNodeTest.php adds to its
//! environment. `build.rs` compiles the templates with this extension; the
//! function's runtime is `outer_block_name.rs`.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/Twig/ComponentNodeTest.php

use twig::TwigCallable;
use twig::extension::Extension;

/// `new TwigFunction('outer_block_name', $outerBlockName, ['needs_context' => true])`.
pub struct OuterBlockNameExtension;

impl Extension for OuterBlockNameExtension {
    fn name(&self) -> &'static str {
        "OuterBlockNameExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("outer_block_name", Some("outer_block_name"))
                .needs_context()
                .rust("crate::outer_block_name::outer_block_name", Vec::new()),
        ]
    }
}
