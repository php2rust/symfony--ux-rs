//! Upstream: symfony/ux-imgix-image tests/ImgixProviderTest.php

use php_value::Value;
use rstest::rstest;
use symfony_ux_image::provider::{Dsn, ProviderFactoryInterface, ProviderInterface};
use symfony_ux_image::{Fit, ImageTransformation};
use symfony_ux_imgix_image::{ImgixProvider, ImgixProviderFactory};

use crate::support::{INCOMPLETE_DSN, INVALID_ARGUMENT, assert_error, transformation};

fn demo() -> ImgixProvider {
    ImgixProvider::new("demo.imgix.net", None)
}

#[rstest]
#[case::width_only(
    transformation("hero.jpg", Some(800), None, None, None, None, &[]),
    "https://demo.imgix.net/hero.jpg?w=800"
)]
#[case::every_common_parameter(
    transformation("a/hero.jpg", Some(800), Some(450), Some(Fit::Cover), Some("webp"), Some(80), &[]),
    "https://demo.imgix.net/a/hero.jpg?w=800&h=450&fit=crop&fm=webp&q=80"
)]
#[case::contain_fit(
    transformation("hero.jpg", Some(800), Some(450), Some(Fit::Contain), None, None, &[]),
    "https://demo.imgix.net/hero.jpg?w=800&h=450&fit=clip"
)]
#[case::jpeg_is_spelled_jpg(
    transformation("hero.jpg", Some(800), None, None, Some("jpeg"), None, &[]),
    "https://demo.imgix.net/hero.jpg?w=800&fm=jpg"
)]
#[case::auto_format(
    transformation("hero.jpg", Some(800), None, None, Some("auto"), None, &[]),
    "https://demo.imgix.net/hero.jpg?w=800&auto=format"
)]
#[case::auto_format_joins_an_auto_operation(
    transformation("hero.jpg", Some(800), None, None, Some("auto"), None, &[("auto", Value::from("compress"))]),
    "https://demo.imgix.net/hero.jpg?w=800&auto=format%2Ccompress"
)]
#[case::an_auto_operation_without_auto_format(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("auto", Value::from("compress"))]),
    "https://demo.imgix.net/hero.jpg?w=800&auto=compress"
)]
#[case::provider_operation(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("sat", Value::Int(-100)), ("fill-color", Value::from("ff0000"))]),
    "https://demo.imgix.net/hero.jpg?w=800&sat=-100&fill-color=ff0000"
)]
#[case::no_parameter(
    transformation("hero.jpg", None, None, None, None, None, &[]),
    "https://demo.imgix.net/hero.jpg"
)]
#[case::leading_slash_in_the_path_is_not_doubled(
    transformation("/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://demo.imgix.net/hero.jpg?w=800"
)]
#[case::a_space_in_a_path_segment_is_percent_encoded(
    transformation("hero image.jpg", Some(800), None, None, None, None, &[]),
    "https://demo.imgix.net/hero%20image.jpg?w=800"
)]
#[case::a_question_mark_in_a_path_segment_is_encoded_not_started_as_a_query_string(
    transformation("a?b=1/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://demo.imgix.net/a%3Fb%3D1/hero.jpg?w=800"
)]
#[case::an_operation_value_is_percent_encoded(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("rect", Value::from("0,0,100,100"))]),
    "https://demo.imgix.net/hero.jpg?w=800&rect=0%2C0%2C100%2C100"
)]
fn testItGeneratesTheExpectedUrl(
    #[case] transformation: ImageTransformation,
    #[case] expected: &str,
) {
    assert_eq!(demo().generate_url(&transformation).unwrap(), expected);
}

#[rstest]
#[case::with_a_parameter(
    transformation("dog.jpg", Some(500), None, None, None, None, &[]),
    "https://imgix-library-secure-test-source.imgix.net/dog.jpg?w=500&s=e4eb402d12bbdf267bf0fc5588170d56"
)]
#[case::without_a_parameter(
    transformation("dog.jpg", None, None, None, None, None, &[]),
    "https://imgix-library-secure-test-source.imgix.net/dog.jpg?s=2b0bc99b1042e3c1c9aae6598acc3def"
)]
fn testItMatchesTheSignaturesOfTheImgixSdk(
    #[case] transformation: ImageTransformation,
    #[case] expected: &str,
) {
    let provider = ImgixProvider::new(
        "imgix-library-secure-test-source.imgix.net",
        Some("EHFQXiZhxP4wA2c4".to_owned()),
    );
    assert_eq!(provider.generate_url(&transformation).unwrap(), expected);
}

#[test]
fn testTheSignatureCoversTheEncodedPathAndQuery() {
    let provider = ImgixProvider::new("demo.imgix.net", Some("secret".to_owned()));
    assert_eq!(
        provider
            .generate_url(&transformation(
                "hero image.jpg",
                Some(800),
                Some(450),
                Some(Fit::Cover),
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://demo.imgix.net/hero%20image.jpg?w=800&h=450&fit=crop&s=884e765cec4c78cac8e88992411e5835"
    );
}

#[test]
fn testItAdvertisesAutoFormatSupport() {
    assert!(demo().supports_auto_format());
}

#[test]
fn testItAdvertisesItsSupportedOperations() {
    assert_eq!(
        demo().get_supported_operations(),
        [
            "auto",
            "bg",
            "blur",
            "border",
            "bri",
            "con",
            "crop",
            "dpr",
            "exp",
            "fill",
            "fill-color",
            "flip",
            "fp-x",
            "fp-y",
            "fp-z",
            "gam",
            "high",
            "invert",
            "monochrome",
            "orient",
            "pad",
            "rect",
            "rot",
            "sat",
            "sepia",
            "shad",
            "sharp",
            "trim",
            "usm",
            "vib",
        ]
    );
}

#[test]
fn testItAdvertisesItsSupportedFormats() {
    assert_eq!(
        demo().get_supported_formats(),
        ["avif", "webp", "jpeg", "png"]
    );
}

#[test]
fn testItAdvertisesItsName() {
    assert_eq!(demo().get_name(), "imgix");
}

#[test]
fn testTheFactoryRejectsAnotherScheme() {
    assert!(!ImgixProviderFactory.supports(&Dsn::new("cloudflare://cdn.example.com").unwrap()));
}

#[test]
fn testTheFactoryAcceptsItsOwnScheme() {
    assert!(ImgixProviderFactory.supports(&Dsn::new("imgix://demo.imgix.net").unwrap()));
}

#[test]
fn testTheFactoryRequiresAHost() {
    assert_error(
        ImgixProviderFactory.create(&Dsn::new("imgix:").unwrap()),
        INCOMPLETE_DSN,
        "The imgix image provider requires a source domain, e.g. \"imgix://my-source.imgix.net\".",
    );
}

#[test]
fn testTheFactoryCreatesAConfiguredProvider() {
    let provider = ImgixProviderFactory
        .create(&Dsn::new("imgix://demo.imgix.net").unwrap())
        .unwrap();

    assert!(provider.is::<ImgixProvider>());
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
        "https://demo.imgix.net/hero.jpg?w=800"
    );
}

#[test]
fn testTheFactoryPassesTheSignKeyOn() {
    let provider = ImgixProviderFactory
        .create(
            &Dsn::new(
                "imgix://imgix-library-secure-test-source.imgix.net?sign_key=EHFQXiZhxP4wA2c4",
            )
            .unwrap(),
        )
        .unwrap();

    assert_eq!(
        provider
            .generate_url(&transformation(
                "dog.jpg",
                Some(500),
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://imgix-library-secure-test-source.imgix.net/dog.jpg?w=500&s=e4eb402d12bbdf267bf0fc5588170d56"
    );
}

#[test]
fn testTheFactoryRejectsAnEmptySignKey() {
    assert_error(
        ImgixProviderFactory.create(&Dsn::new("imgix://demo.imgix.net?sign_key=").unwrap()),
        INVALID_ARGUMENT,
        "The option \"sign_key\" with value \"\" is invalid.",
    );
}

#[test]
fn testTheFactoryRejectsAnUnknownOption() {
    assert_error(
        ImgixProviderFactory.create(&Dsn::new("imgix://demo.imgix.net?driver=imagick").unwrap()),
        INVALID_ARGUMENT,
        "The option \"driver\" does not exist. Defined options are: \"sign_key\".",
    );
}
