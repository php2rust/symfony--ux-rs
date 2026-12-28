//! Upstream: symfony/ux-ipx-image tests/IpxProviderTest.php

use php_value::Value;
use rstest::rstest;
use symfony_ux_image::provider::{
    Dsn, ProviderFactoryInterface, ProviderInterface, SharedProvider,
};
use symfony_ux_image::{Error, Fit, ImageTransformation};
use symfony_ux_ipx_image::{IpxProvider, IpxProviderFactory};

use crate::support::{INCOMPLETE_DSN, INVALID_ARGUMENT, assert_error, transformation};

/// `new IpxProvider('images.example.com')`.
fn provider() -> IpxProvider {
    IpxProvider::new("images.example.com", None, "", true)
}

/// `new ImageTransformation($path, width: 800, operations: $operations)`.
fn wide(path: &str, operations: &[(&str, Value)]) -> ImageTransformation {
    transformation(path, Some(800), None, None, None, None, operations)
}

/// `new IpxProviderFactory()->create(new Dsn($dsn))`.
fn create(dsn: &str) -> Result<SharedProvider, Error> {
    IpxProviderFactory.create(&Dsn::new(dsn).unwrap())
}

/// `provideUrls()`.
#[rstest]
#[case::width_only(wide("hero.jpg", &[]), "https://images.example.com/w_800/hero.jpg")]
#[case::height_only(
    transformation("hero.jpg", None, Some(450), None, None, None, &[]),
    "https://images.example.com/h_450/hero.jpg"
)]
#[case::both_dimensions_are_one_resize(
    transformation("hero.jpg", Some(800), Some(450), None, None, None, &[]),
    "https://images.example.com/s_800x450/hero.jpg"
)]
#[case::every_common_parameter(
    transformation("a/hero.jpg", Some(800), Some(450), Some(Fit::Cover), Some("webp"), Some(80), &[]),
    "https://images.example.com/s_800x450,fit_cover,f_webp,q_80/a/hero.jpg"
)]
#[case::contain_fit_does_not_pad_the_image(
    transformation("hero.jpg", Some(800), Some(450), Some(Fit::Contain), None, None, &[]),
    "https://images.example.com/s_800x450,fit_inside/hero.jpg"
)]
#[case::auto_format(
    transformation("hero.jpg", Some(800), None, None, Some("auto"), None, &[]),
    "https://images.example.com/w_800,f_auto/hero.jpg"
)]
#[case::provider_operation(
    wide("hero.jpg", &[("blur", Value::Int(5)), ("position", Value::from("right-top"))]),
    "https://images.example.com/w_800,blur_5,position_right-top/hero.jpg"
)]
#[case::an_operation_with_several_arguments(
    wide("hero.jpg", &[("extract", Value::from("0_0_800_450"))]),
    "https://images.example.com/w_800,extract_0_0_800_450/hero.jpg"
)]
#[case::a_true_operation_is_a_flag(
    wide("hero.jpg", &[("grayscale", Value::Bool(true))]),
    "https://images.example.com/w_800,grayscale/hero.jpg"
)]
#[case::a_false_operation_is_passed_as_false(
    wide("hero.jpg", &[("negate", Value::Bool(false))]),
    "https://images.example.com/w_800,negate_false/hero.jpg"
)]
#[case::a_comma_in_an_operation_value_is_encoded_not_read_as_another_modifier(
    wide("hero.jpg", &[("background", Value::from("red,w_5000"))]),
    "https://images.example.com/w_800,background_red%2Cw_5000/hero.jpg"
)]
#[case::no_parameter(
    transformation("hero.jpg", None, None, None, None, None, &[]),
    "https://images.example.com/_/hero.jpg"
)]
#[case::leading_slash_in_the_path_is_not_doubled(
    wide("/hero.jpg", &[]),
    "https://images.example.com/w_800/hero.jpg"
)]
#[case::a_space_in_a_path_segment_is_percent_encoded(
    wide("hero image.jpg", &[]),
    "https://images.example.com/w_800/hero%20image.jpg"
)]
#[case::a_question_mark_in_a_path_segment_is_encoded_not_started_as_a_query_string(
    wide("a?b=1/hero.jpg", &[]),
    "https://images.example.com/w_800/a%3Fb%3D1/hero.jpg"
)]
fn testItGeneratesTheExpectedUrl(
    #[case] transformation: ImageTransformation,
    #[case] expected: &str,
) {
    assert_eq!(expected, provider().generate_url(&transformation).unwrap());
}

/// `$provider->generateUrl(new ImageTransformation('hero.jpg', width: 800))`.
fn hero(provider: &dyn ProviderInterface) -> String {
    provider.generate_url(&wide("hero.jpg", &[])).unwrap()
}

#[rstest]
fn testItPrefixesTheUrlWithTheBasePath() {
    assert_eq!(
        "https://example.com/_ipx/w_800/hero.jpg",
        hero(&IpxProvider::new("example.com", None, "/_ipx", true))
    );
}

#[rstest]
fn testItKeepsThePort() {
    assert_eq!(
        "https://images.example.com:8443/w_800/hero.jpg",
        hero(&IpxProvider::new(
            "images.example.com",
            Some(8443),
            "",
            true
        ))
    );
}

#[rstest]
fn testItUsesPlainHttpWhenNotSecure() {
    assert_eq!(
        "http://127.0.0.1:3000/w_800/hero.jpg",
        hero(&IpxProvider::new("127.0.0.1", Some(3000), "", false))
    );
}

#[rstest]
fn testItAdvertisesAutoFormatSupport() {
    assert!(provider().supports_auto_format());
}

#[rstest]
fn testItAdvertisesItsSupportedOperations() {
    assert_eq!(
        "animated autoorient background blur brightness clahe dilate enlarge erode extend extract flatten flip flop gamma grayscale hue kernel lightness linear median modulate negate normalize opacity position rotate saturation sharpen threshold tint trim unflatten",
        provider().get_supported_operations().join(" ")
    );
}

#[rstest]
fn testItAdvertisesItsSupportedFormats() {
    assert_eq!(
        vec!["avif", "webp", "jpeg", "png"],
        provider().get_supported_formats()
    );
}

#[rstest]
fn testItAdvertisesItsName() {
    assert_eq!("ipx", provider().get_name());
}

#[rstest]
fn testTheFactoryRejectsAnotherScheme() {
    assert!(!IpxProviderFactory.supports(&Dsn::new("cloudflare://cdn.example.com").unwrap()));
}

#[rstest]
fn testTheFactoryAcceptsItsOwnScheme() {
    assert!(IpxProviderFactory.supports(&Dsn::new("ipx://images.example.com").unwrap()));
}

#[rstest]
fn testTheFactoryRequiresAHost() {
    assert_error(
        create("ipx:"),
        INCOMPLETE_DSN,
        "The IPX image provider requires a host, e.g. \"ipx://images.example.com\".",
    );
}

#[rstest]
fn testTheFactoryCreatesAConfiguredProvider() {
    let provider = create("ipx://images.example.com").unwrap();

    assert!(provider.as_any().is::<IpxProvider>());
    assert_eq!(
        "https://images.example.com/w_800/hero.jpg",
        hero(&*provider)
    );
}

#[rstest]
fn testTheFactoryPassesTheBasePathOn() {
    assert_eq!(
        "https://example.com/_ipx/w_800/hero.jpg",
        hero(&*create("ipx://example.com/_ipx/").unwrap())
    );
}

#[rstest]
fn testTheFactoryPassesThePortOn() {
    assert_eq!(
        "https://images.example.com:8443/_ipx/w_800/hero.jpg",
        hero(&*create("ipx://images.example.com:8443/_ipx").unwrap())
    );
}

#[rstest]
fn testTheFactoryUsesPlainHttpWhenNotSecure() {
    assert_eq!(
        "http://127.0.0.1:3000/w_800/hero.jpg",
        hero(&*create("ipx://127.0.0.1:3000?secure=false").unwrap())
    );
}

#[rstest]
fn testTheFactoryUsesHttpsWhenSecure() {
    assert_eq!(
        "https://images.example.com/w_800/hero.jpg",
        hero(&*create("ipx://images.example.com?secure=true").unwrap())
    );
}

#[rstest]
fn testTheFactoryRejectsAnInvalidSecureValue() {
    assert_error(
        create("ipx://images.example.com?secure=no"),
        INVALID_ARGUMENT,
        "The option \"secure\" with value \"no\" is invalid. Accepted values are: \"true\", \"false\".",
    );
}

#[rstest]
fn testTheFactoryRejectsAnUnknownOption() {
    assert_error(
        create("ipx://images.example.com?driver=imagick"),
        INVALID_ARGUMENT,
        "The option \"driver\" does not exist. Defined options are: \"secure\".",
    );
}
