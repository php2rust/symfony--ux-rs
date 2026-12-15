//! Upstream: symfony/ux-image tests/Exception/UnsupportedSchemeExceptionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the previous exception is shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::Thrown;
use symfony_ux_image::Error;
use symfony_ux_image::exception::Previous;
use symfony_ux_image::provider::Dsn;
use symfony_ux_image::provider::bridges::{self, Bridge};

fn keycdn_not_installed() -> bridges::Restore {
    bridges::set_for_thread(vec![(
        "keycdn".to_owned(),
        Bridge {
            factory: "Symfony\\UX\\Image\\Bridge\\KeyCdn\\NotInstalledFactory".to_owned(),
        },
    )])
}

#[test]
fn testMessageWhenSchemeIsUnknown() {
    let _bridges = bridges::set_for_thread(Vec::new());

    let exception =
        Error::unsupported_scheme(&Dsn::new("cloudflare://cdn.example.com").unwrap(), None);

    assert_eq!(
        exception.message(),
        "The image provider \"cloudflare\" is not supported."
    );
}

#[test]
fn testMessageWhenBridgeIsKnownButFactoryClassIsMissing() {
    let _bridges = keycdn_not_installed();

    let exception =
        Error::unsupported_scheme(&Dsn::new("keycdn://myzone.kxcdn.com").unwrap(), None);

    assert_eq!(
        exception.message(),
        "Unable to generate images via \"keycdn\" as the bridge is not installed. Try running \"composer require symfony/ux-keycdn-image\"."
    );
}

#[test]
fn testThePreviousExceptionIsKeptWhenTheBridgeIsNotInstalled() {
    let _bridges = keycdn_not_installed();
    let previous: Previous = Arc::new(Thrown::new("RuntimeException", "", 0));

    let exception = Error::unsupported_scheme(
        &Dsn::new("keycdn://myzone.kxcdn.com").unwrap(),
        Some(previous.clone()),
    );

    assert!(
        exception
            .previous()
            .is_some_and(|p| Arc::ptr_eq(p, &previous))
    );
}
