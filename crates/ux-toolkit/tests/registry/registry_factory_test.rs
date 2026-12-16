//! Upstream: symfony/ux-toolkit tests/Registry/RegistryFactoryTest.php

use std::any::Any;
use std::fmt;

use rstest::rstest;
use symfony_ux_toolkit::kit::Kit;
use symfony_ux_toolkit::registry::{LocalRegistry, RegistryFactory, RegistryInterface, Type};
use symfony_ux_toolkit::{Error, Result};

use crate::support::{INVALID_ARGUMENT, assert_error};

/// A stand-in for `GitHubRegistry` in the `ux_toolkit.registry.registry_factory`
/// locator, as only its type is checked.
struct GitHubRegistryStandIn;

impl fmt::Debug for GitHubRegistryStandIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GitHubRegistry")
    }
}

impl RegistryInterface for GitHubRegistryStandIn {
    fn get_kit(&self, kit_name: &str) -> Result<Kit> {
        Err(Error::runtime(kit_name))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The `ux_toolkit.registry.registry_factory` service.
fn registry_factory() -> RegistryFactory {
    RegistryFactory::new(vec![
        (Type::Local, Box::new(LocalRegistry::default())),
        (Type::GitHub, Box::new(GitHubRegistryStandIn)),
    ])
}

#[rstest]
#[case("shadcn", "LocalRegistry")]
#[case("foo-bar", "LocalRegistry")]
#[case("https://github.com/user/repo", "GitHubRegistry")]
#[case("https://github.com/user/repo:1.0.0", "GitHubRegistry")]
#[case("https://github.com/user/repo:2.x", "GitHubRegistry")]
#[case("github.com/user/repo", "GitHubRegistry")]
#[case("github.com/user/repo:1.0.0", "GitHubRegistry")]
#[case("github.com/user/repo:2.x", "GitHubRegistry")]
fn testCanCreateRegistry(#[case] registry_name: &str, #[case] expected_registry_class: &str) {
    let registry_factory = registry_factory();

    let registry = registry_factory.get_for_kit(registry_name).unwrap();

    let class = if registry.as_any().is::<LocalRegistry>() {
        "LocalRegistry"
    } else if registry.as_any().is::<GitHubRegistryStandIn>() {
        "GitHubRegistry"
    } else {
        "other"
    };
    assert_eq!(class, expected_registry_class);
}

#[rstest]
#[case("")]
#[case("httpppps://github.com/user/repo@kit-name:2.x")]
#[case("github.com/user/repo:kit-name@1.0.0")]
#[case("github.com/user/repo@2.1")]
fn testShouldFailIfRegistryIsNotFound(#[case] registry_name: &str) {
    assert_error(
        registry_factory().get_for_kit(registry_name),
        INVALID_ARGUMENT,
        &format!("The kit \"{registry_name}\" is not valid."),
    );
}
