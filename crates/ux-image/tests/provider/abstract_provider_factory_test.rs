//! Upstream: symfony/ux-image tests/Provider/AbstractProviderFactoryTest.php

use symfony_options_resolver::{Class, Error as OptionsResolverError};
use symfony_ux_image::provider::{Dsn, NullProviderFactory, ProviderFactoryInterface};

use crate::fixtures::fake_provider_factory::FakeProviderFactory;
use crate::support::{INVALID_ARGUMENT, assert_error};

#[test]
fn testAnOptionTheFactoryDoesNotSupportIsRejected() {
    assert_error(
        FakeProviderFactory.create(&Dsn::new("fake://default?driver=imagick").unwrap()),
        INVALID_ARGUMENT,
        "The option \"driver\" does not exist. Defined options are: \"auto_format\".",
    );
}

#[test]
fn testAFactoryWithoutOptionsRejectsAnyOption() {
    assert_error(
        NullProviderFactory.create(&Dsn::new("null://null?foo=1&bar=2").unwrap()),
        INVALID_ARGUMENT,
        "Invalid \"null\" image provider DSN: the provider takes no option, \"foo\", \"bar\" given.",
    );
}

#[test]
fn testAnOptionThatIsNotAStringIsRejected() {
    assert_error(
        FakeProviderFactory.create(&Dsn::new("fake://default?auto_format[]=1").unwrap()),
        INVALID_ARGUMENT,
        "Invalid \"fake\" image provider DSN: the \"auto_format\" option must be a string, \"array\" given.",
    );
}

#[test]
fn testTheOptionsResolverErrorIsKeptAsThePreviousException() {
    let error = FakeProviderFactory
        .create(&Dsn::new("fake://default?driver=imagick").unwrap())
        .expect_err("Expected an InvalidArgumentException.");

    let previous = error
        .previous()
        .and_then(|previous| previous.downcast_ref::<OptionsResolverError>());
    assert!(previous.is_some_and(|previous| previous.is_a(&Class::UndefinedOptions)));
}

#[test]
fn testASupportedStringOptionIsAccepted() {
    let provider = FakeProviderFactory
        .create(&Dsn::new("fake://default?auto_format=0").unwrap())
        .unwrap();

    assert!(!provider.supports_auto_format());
}
