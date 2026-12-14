//! Port of `Symfony\UX\Map\Tests\Renderer\DsnTest`.
//!
//! Upstream: symfony/ux-map tests/Renderer/DsnTest.php

use php_value::{PhpArray, PhpString, php_array};
use rstest::rstest;
use symfony_ux_map::error::INVALID_ARGUMENT_EXCEPTION;
use symfony_ux_map::renderer::dsn::Dsn;

use crate::support::{assert_same, expect_error};

#[rstest]
#[case::simple_dsn("scheme://default", "scheme", "default", None, php_array![])]
#[case::simple_dsn_including_at_sign_but_no_user_password_token("scheme://@default", "scheme", "default", None, php_array![])]
#[case::simple_dsn_including_colon_sign_and_at_sign_but_no_user_password_token("scheme://:@default", "scheme", "default", None, php_array![])]
#[case::simple_dsn_including_user_colon_sign_and_at_sign_but_no_password("scheme://user1:@default", "scheme", "default", Some("user1"), php_array![])]
#[case::dsn_with_user("scheme://u$er@default", "scheme", "default", Some("u$er"), php_array![])]
#[case::dsn_with_user_and_custom_option("scheme://u$er@default?api_key=MY_API_KEY", "scheme", "default", Some("u$er"), php_array!["api_key" => "MY_API_KEY"])]
fn testConstruct(
    #[case] dsn_string: &str,
    #[case] scheme: &str,
    #[case] host: &str,
    #[case] user: Option<&str>,
    #[case] options: PhpArray,
) {
    let dsn = Dsn::new(dsn_string).unwrap();
    assert_eq!(&PhpString::from(dsn_string), dsn.get_original_dsn());

    assert_eq!(&PhpString::from(scheme), dsn.get_scheme());
    assert_eq!(&PhpString::from(host), dsn.get_host());
    assert_eq!(user.map(PhpString::from).as_ref(), dsn.get_user());
    assert_same(&options, dsn.get_options());
}

#[rstest]
#[case::_0("leaflet://", "The map renderer DSN is invalid.")]
#[case::_1("//default", "The map renderer DSN must contain a scheme.")]
fn testInvalidDsn(#[case] dsn_string: &str, #[case] message: &str) {
    expect_error(
        Dsn::new(dsn_string),
        INVALID_ARGUMENT_EXCEPTION,
        Some(message),
    );
}
