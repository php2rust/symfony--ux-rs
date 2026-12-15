//! Upstream: symfony/ux-keycdn-image tests/KeyCdnProviderTest.php

use php_value::Value;
use rstest::rstest;
use symfony_ux_image::provider::{Dsn, ProviderFactoryInterface, ProviderInterface};
use symfony_ux_image::renderer::{RenderOptions, RenderOptionsArgs};
use symfony_ux_image::{Fit, ImageTransformation, Layout};
use symfony_ux_keycdn_image::{KeyCdnProvider, KeyCdnProviderFactory};

use crate::support::{INCOMPLETE_DSN, INVALID_ARGUMENT, assert_error, transformation};

fn provider() -> KeyCdnProvider {
    KeyCdnProvider::new("zone.kxcdn.com", None)
}

fn signed() -> KeyCdnProvider {
    KeyCdnProvider::new("zone.kxcdn.com", Some("mysecret".to_owned()))
}

#[rstest]
#[case::width_only(
    transformation("hero.jpg", Some(800), None, None, None, None, &[]),
    "https://zone.kxcdn.com/hero.jpg?width=800"
)]
#[case::every_common_parameter(
    transformation("a/hero.jpg", Some(800), Some(450), Some(Fit::Cover), Some("webp"), Some(80), &[]),
    "https://zone.kxcdn.com/a/hero.jpg?width=800&height=450&fit=cover&format=webp&quality=80"
)]
#[case::provider_operation(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("grayscale", Value::Int(1))]),
    "https://zone.kxcdn.com/hero.jpg?width=800&grayscale=1"
)]
#[case::leading_slash_in_the_path_is_not_doubled(
    transformation("/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://zone.kxcdn.com/hero.jpg?width=800"
)]
#[case::a_space_in_a_path_segment_is_percent_encoded(
    transformation("hero image.jpg", Some(800), None, None, None, None, &[]),
    "https://zone.kxcdn.com/hero%20image.jpg?width=800"
)]
#[case::a_question_mark_in_a_path_segment_is_encoded_not_started_as_a_query_string(
    transformation("a?b=1/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://zone.kxcdn.com/a%3Fb%3D1/hero.jpg?width=800"
)]
fn testItGeneratesTheExpectedUrl(
    #[case] transformation: ImageTransformation,
    #[case] expected: &str,
) {
    assert_eq!(provider().generate_url(&transformation).unwrap(), expected);
}

/// `new ImageTransformation('hero.jpg', $options->width,
/// $options->height, $options->fit)`.
fn url_of(options: &RenderOptions) -> String {
    let transformation = ImageTransformation::with(
        "hero.jpg",
        options.width,
        options.height,
        options.fit,
        None,
        None,
        php_value::PhpArray::new(),
    )
    .unwrap();
    provider().generate_url(&transformation).unwrap()
}

#[test]
fn testWidthAndHeightBothGivenDefaultToACroppingFit() {
    let options = RenderOptions::new(RenderOptionsArgs {
        width: Some(800),
        height: Some(450),
        ..RenderOptionsArgs::default()
    })
    .unwrap();

    assert!(url_of(&options).contains("fit=cover"));
}

#[test]
fn testHeightOnlyWithNoWidthLeavesFitAndWidthUnsetForTheProvidersOwnDefault() {
    let options = RenderOptions::new(RenderOptionsArgs {
        layout: Layout::FullWidth,
        height: Some(450),
        ..RenderOptionsArgs::default()
    })
    .unwrap();

    assert_eq!(
        url_of(&options),
        "https://zone.kxcdn.com/hero.jpg?height=450"
    );
}

#[test]
fn testItSignsTheUrlWhenTheZoneRequiresASecureToken() {
    assert_eq!(
        signed()
            .generate_url(&transformation(
                "hero.jpg",
                Some(800),
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://zone.kxcdn.com/hero.jpg?width=800&token=PKgN7_Dp-WBe8kV7k3aHYQ"
    );
}

#[test]
fn testTheSignatureMatchesTheOneKeyCdnDocuments() {
    assert_eq!(
        signed()
            .generate_url(&transformation(
                "path/to/example.jpg",
                None,
                None,
                None,
                None,
                None,
                &[("flip", Value::Int(1)), ("width", Value::Int(400))]
            ))
            .unwrap(),
        "https://zone.kxcdn.com/path/to/example.jpg?flip=1&width=400&token=4oQx9QP64L6C7VOQc70hOw"
    );
}

#[test]
fn testTheSignatureCoversThePathAsItAppearsInTheUrl() {
    assert_eq!(
        signed()
            .generate_url(&transformation(
                "hero image.jpg",
                Some(800),
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://zone.kxcdn.com/hero%20image.jpg?width=800&token=43qEIcKIqR5CQM88jzAhyw"
    );
}

#[test]
fn testASignedUrlWithoutAnyTransformationCarriesTheTokenAlone() {
    assert_eq!(
        signed()
            .generate_url(&transformation(
                "hero.jpg",
                None,
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://zone.kxcdn.com/hero.jpg?token=Yy1YSrnx5e_zq1YU83KDbw"
    );
}

#[test]
fn testAnUnsignedUrlWithoutAnyTransformationHasNoQueryString() {
    assert_eq!(
        provider()
            .generate_url(&transformation(
                "hero.jpg",
                None,
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://zone.kxcdn.com/hero.jpg"
    );
}

#[test]
fn testItDoesNotSupportAutoFormat() {
    assert!(!provider().supports_auto_format());
}

#[test]
fn testItDoesNotAdvertiseAvif() {
    assert!(
        !provider()
            .get_supported_formats()
            .contains(&"avif".to_owned())
    );
}

#[test]
fn testItAdvertisesItsSupportedOperations() {
    assert_eq!(
        provider().get_supported_operations(),
        [
            "position",
            "enlarge",
            "trim",
            "crop",
            "bg",
            "rotate",
            "flip",
            "flop",
            "sharpen",
            "blur",
            "gamma",
            "grayscale",
            "progressive",
            "lossless",
            "metadata",
        ]
    );
}

#[test]
fn testItAdvertisesItsSupportedFormats() {
    assert_eq!(provider().get_supported_formats(), ["webp", "jpeg", "png"]);
}

#[test]
fn testItAdvertisesItsName() {
    assert_eq!(provider().get_name(), "keycdn");
}

#[test]
fn testTheFactoryRejectsAnotherScheme() {
    assert!(!KeyCdnProviderFactory.supports(&Dsn::new("cloudflare://cdn.example.com").unwrap()));
}

#[test]
fn testTheFactoryAcceptsItsOwnScheme() {
    assert!(KeyCdnProviderFactory.supports(&Dsn::new("keycdn://zone.kxcdn.com").unwrap()));
}

#[test]
fn testTheFactoryRequiresAHost() {
    assert_error(
        KeyCdnProviderFactory.create(&Dsn::new("keycdn:").unwrap()),
        INCOMPLETE_DSN,
        "The KeyCDN image provider requires a host, e.g. \"keycdn://myzone.kxcdn.com\".",
    );
}

#[test]
fn testAnEmptyAuthorityDsnFailsInDsnItselfNotInTheFactory() {
    assert_error(
        Dsn::new("keycdn://").and_then(|dsn| KeyCdnProviderFactory.create(&dsn)),
        INVALID_ARGUMENT,
        "The image provider DSN is invalid.",
    );
}

#[test]
fn testTheFactoryCreatesAConfiguredProvider() {
    let provider = KeyCdnProviderFactory
        .create(&Dsn::new("keycdn://zone.kxcdn.com").unwrap())
        .unwrap();

    assert!(provider.is::<KeyCdnProvider>());
    assert_eq!(
        provider
            .generate_url(&transformation(
                "hero.jpg",
                Some(800),
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://zone.kxcdn.com/hero.jpg?width=800"
    );
}

#[test]
fn testTheFactoryReadsTheSecureTokenFromTheDsn() {
    let provider = KeyCdnProviderFactory
        .create(&Dsn::new("keycdn://zone.kxcdn.com?secure_token=mysecret").unwrap())
        .unwrap();

    assert_eq!(
        provider
            .generate_url(&transformation(
                "hero.jpg",
                Some(800),
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://zone.kxcdn.com/hero.jpg?width=800&token=PKgN7_Dp-WBe8kV7k3aHYQ"
    );
}

#[test]
fn testTheFactoryRejectsAnEmptySecureToken() {
    assert_error(
        KeyCdnProviderFactory.create(&Dsn::new("keycdn://zone.kxcdn.com?secure_token=").unwrap()),
        INVALID_ARGUMENT,
        "The option \"secure_token\" with value \"\" is invalid.",
    );
}

#[test]
fn testTheFactoryRejectsAnUnknownOption() {
    assert_error(
        KeyCdnProviderFactory
            .create(&Dsn::new("keycdn://myzone.kxcdn.com?driver=imagick").unwrap()),
        INVALID_ARGUMENT,
        "The option \"driver\" does not exist. Defined options are: \"secure_token\".",
    );
}
