//! Port of tests/Unit/Registry/IconifyOnDemandRegistryTest.php.
//!
//! Upstream: symfony/ux-icons tests/Unit/Registry/IconifyOnDemandRegistryTest.php

use std::collections::HashMap;

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_ux_icons::icon_registry_interface::IconRegistryInterface;
use symfony_ux_icons::registry::iconify_on_demand_registry::IconifyOnDemandRegistry;

use crate::iconify_test::{iconify, json, mock_client};

#[rstest]
fn testWithIconSetAlias() {
    let client = mock_client(vec![
        json(php_array!["lucide" => PhpArray::new()], PhpArray::new()),
        json(
            php_array!["icons" => php_array![
                "circle" => php_array!["body" => "<path aria-label=\"lucide:circle\"/>", "height" => 24],
            ]],
            PhpArray::new(),
        ),
    ]);

    let registry = IconifyOnDemandRegistry::new(
        iconify("https://example.com", client, None),
        HashMap::from([("bi".to_owned(), "lucide".to_owned())]),
    );

    let icon = registry.get("bi:circle").unwrap();
    assert_eq!("<path aria-label=\"lucide:circle\"/>", icon.inner_svg());
}
