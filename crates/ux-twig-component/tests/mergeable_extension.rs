//! `tests/Fixtures/MergeableExtension.php`: the test-only
//! `mergeable_tokens` filter. `build.rs` compiles the fixture templates
//! with this extension; the filter's runtime is `mergeable_tokens.rs`.
//!
//! Upstream: symfony/ux-twig-component tests/Fixtures/MergeableExtension.php

use twig::TwigCallable;
use twig::extension::Extension;

/// `MergeableExtension`.
pub struct MergeableExtension;

impl Extension for MergeableExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\MergeableExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::filter(
                "mergeable_tokens",
                Some("Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\MergeableExtension::mergeableTokens"),
            )
            .rust("crate::mergeable_tokens::mergeable_tokens", Vec::new()),
        ]
    }
}
