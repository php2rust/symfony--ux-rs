//! Upstream: symfony/ux-image tests/Provider/DsnTest.php

use php_value::Value;
use symfony_ux_image::provider::Dsn;

use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testItParsesAHostOnlyDsn() {
    let dsn = Dsn::new("cloudflare://cdn.example.com").unwrap();

    assert_eq!(
        (dsn.scheme(), dsn.host(), dsn.path()),
        ("cloudflare", Some("cdn.example.com"), None)
    );
}

#[test]
fn testItParsesADsnWithAPlaceholderHostAPathAndOptions() {
    let dsn =
        Dsn::new("glide://default/images?source=/app/public/uploads&sign_key=s3cret").unwrap();

    let fallback = Value::from("fallback");
    assert_eq!(
        (
            dsn.scheme(),
            dsn.host(),
            dsn.path(),
            dsn.get_option("source"),
            dsn.get_option("sign_key"),
            dsn.get_option("cache"),
            dsn.get_option("cache").unwrap_or(&fallback),
        ),
        (
            "glide",
            Some("default"),
            Some("/images"),
            Some(&Value::from("/app/public/uploads")),
            Some(&Value::from("s3cret")),
            None,
            &fallback,
        )
    );
}

#[test]
fn testItRejectsADsnWithoutAScheme() {
    assert_error(
        Dsn::new("cdn.example.com"),
        INVALID_ARGUMENT,
        "The image provider DSN must contain a scheme.",
    );
}

#[test]
fn testItKeepsTheOriginalDsn() {
    assert_eq!(
        Dsn::new("keycdn://zone.kxcdn.com").unwrap().original_dsn(),
        "keycdn://zone.kxcdn.com"
    );
}

#[test]
fn testItParsesASchemeOnlyDsnWithoutAHost() {
    let dsn = Dsn::new("cloudflare:").unwrap();

    assert_eq!(
        (dsn.scheme(), dsn.host(), dsn.path()),
        ("cloudflare", None, None)
    );
}

#[test]
fn testItRejectsAnEmptyAuthorityDsn() {
    assert_error(
        Dsn::new("glide:///images"),
        INVALID_ARGUMENT,
        "The image provider DSN is invalid.",
    );
}

#[test]
fn testItParsesAPort() {
    let dsn = Dsn::new("ipx://images.example.com:8443/_ipx").unwrap();

    assert_eq!(
        (Some("images.example.com"), Some(8443), Some("/_ipx")),
        (dsn.host(), dsn.port(), dsn.path())
    );
}
