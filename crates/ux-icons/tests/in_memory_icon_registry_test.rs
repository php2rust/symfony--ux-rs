//! tests/Unit/Registry/InMemoryIconRegistryTest.php.
//!
//! Upstream: symfony/ux-icons tests/Unit/Registry/InMemoryIconRegistryTest.php

use php_value::PhpArray;
use rstest::rstest;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_registry_interface::IconRegistryInterface;

use crate::strings;
use crate::util::InMemoryIconRegistry;

#[rstest]
fn testRegistryConstructor() {
    let icon = Icon::new("foo", strings(&[("bar", "foobar")]));
    let registry = InMemoryIconRegistry::new(vec![("foo", icon.clone())]);

    assert_eq!(icon, registry.get("foo").unwrap());
}

#[rstest]
fn testRegistryReplaceIcon() {
    let registry = InMemoryIconRegistry::default();
    let foo = Icon::new("foo", PhpArray::new());
    let bar = Icon::new("bar", PhpArray::new());

    registry.set("foo", foo.clone());
    assert_eq!(foo, registry.get("foo").unwrap());

    registry.set("bar", bar.clone());
    assert_eq!(bar, registry.get("bar").unwrap());

    registry.set("bar", foo.clone());
    assert_eq!(foo, registry.get("bar").unwrap());
}

#[rstest]
fn testRegistryThrowsExceptionOnUnknownIcon() {
    let registry = InMemoryIconRegistry::default();
    let error = registry.get("foo").unwrap_err();

    assert_eq!(
        "Symfony\\UX\\Icons\\Exception\\IconNotFoundException",
        error.class()
    );
    assert_eq!("Icon \"foo\" not found.", error.message());
}
