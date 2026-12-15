//! Upstream: symfony/ux-image tests/Provider/NullProviderTest.php

use php_value::PhpArray;
use symfony_ux_image::provider::{NullProvider, ProviderInterface};
use symfony_ux_image::{Fit, ImageTransformation};

#[test]
fn testItReturnsTheOriginalPathWhateverTheTransformation() {
    let transformation = ImageTransformation::with(
        "/uploads/hero.jpg",
        Some(800),
        Some(450),
        Some(Fit::Cover),
        Some("webp".to_owned()),
        Some(80),
        PhpArray::new(),
    )
    .unwrap();

    assert_eq!(
        NullProvider.generate_url(&transformation).unwrap(),
        "/uploads/hero.jpg"
    );
}
