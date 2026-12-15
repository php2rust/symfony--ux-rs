//! Upstream: symfony/ux-cloudflare-image tests/CloudflareProviderTest.php

use php_value::Value;
use rstest::rstest;
use symfony_ux_cloudflare_image::{CloudflareProvider, CloudflareProviderFactory};
use symfony_ux_image::provider::{Dsn, ProviderFactoryInterface, ProviderInterface};
use symfony_ux_image::renderer::{RenderOptions, RenderOptionsArgs};
use symfony_ux_image::{Fit, ImageTransformation, Layout};

use crate::support::{INCOMPLETE_DSN, INVALID_ARGUMENT, assert_error, transformation};

fn provider() -> CloudflareProvider {
    CloudflareProvider::new("cdn.example.com")
}

#[rstest]
#[case::width_only(
    transformation("hero.jpg", Some(800), None, None, None, None, &[]),
    "https://cdn.example.com/cdn-cgi/image/width=800/hero.jpg"
)]
#[case::every_common_parameter(
    transformation("a/hero.jpg", Some(800), Some(450), Some(Fit::Cover), Some("auto"), Some(80), &[]),
    "https://cdn.example.com/cdn-cgi/image/width=800,height=450,fit=cover,format=auto,quality=80/a/hero.jpg"
)]
#[case::provider_operation(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("gravity", Value::from("auto"))]),
    "https://cdn.example.com/cdn-cgi/image/width=800,gravity=auto/hero.jpg"
)]
#[case::leading_slash_in_the_path_is_not_doubled(
    transformation("/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://cdn.example.com/cdn-cgi/image/width=800/hero.jpg"
)]
#[case::a_space_in_a_path_segment_is_percent_encoded(
    transformation("hero image.jpg", Some(800), None, None, None, None, &[]),
    "https://cdn.example.com/cdn-cgi/image/width=800/hero%20image.jpg"
)]
#[case::a_question_mark_in_a_path_segment_is_encoded_not_started_as_a_query_string(
    transformation("a?b=1/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://cdn.example.com/cdn-cgi/image/width=800/a%3Fb%3D1/hero.jpg"
)]
#[case::a_hash_in_an_operation_value_is_encoded_not_started_as_a_fragment(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("background", Value::from("#ff0000"))]),
    "https://cdn.example.com/cdn-cgi/image/width=800,background=%23ff0000/hero.jpg"
)]
#[case::a_slash_in_an_operation_value_is_encoded_not_ending_the_options_segment(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("onerror", Value::from("redirect/../../evil"))]),
    "https://cdn.example.com/cdn-cgi/image/width=800,onerror=redirect%2F..%2F..%2Fevil/hero.jpg"
)]
#[case::a_space_in_an_operation_value_is_encoded(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("metadata", Value::from("a b"))]),
    "https://cdn.example.com/cdn-cgi/image/width=800,metadata=a%20b/hero.jpg"
)]
#[case::no_options_at_all_falls_back_to_the_origin_url_not_an_empty_options_segment(
    transformation("hero.jpg", None, None, None, None, None, &[]),
    "https://cdn.example.com/hero.jpg"
)]
#[case::a_false_boolean_is_the_literal_false(
    transformation("hero.gif", Some(800), None, None, None, None, &[("anim", Value::Bool(false))]),
    "https://cdn.example.com/cdn-cgi/image/width=800,anim=false/hero.gif"
)]
#[case::a_true_boolean_is_the_literal_true(
    transformation("hero.gif", Some(800), None, None, None, None, &[("anim", Value::Bool(true))]),
    "https://cdn.example.com/cdn-cgi/image/width=800,anim=true/hero.gif"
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
        "https://cdn.example.com/cdn-cgi/image/height=450/hero.jpg"
    );
}

#[test]
fn testItAdvertisesAutoFormatSupport() {
    assert!(provider().supports_auto_format());
}

#[test]
fn testItAdvertisesItsSupportedOperations() {
    assert_eq!(
        provider().get_supported_operations(),
        [
            "gravity",
            "dpr",
            "rotate",
            "trim",
            "blur",
            "brightness",
            "contrast",
            "gamma",
            "saturation",
            "sharpen",
            "background",
            "border",
            "anim",
            "metadata",
            "onerror",
            "compression",
        ]
    );
}

#[test]
fn testItAdvertisesItsSupportedFormats() {
    assert_eq!(
        provider().get_supported_formats(),
        ["avif", "webp", "jpeg", "png"]
    );
}

#[test]
fn testItAdvertisesItsName() {
    assert_eq!(provider().get_name(), "cloudflare");
}

#[test]
fn testTheFactoryRejectsAnotherScheme() {
    assert!(!CloudflareProviderFactory.supports(&Dsn::new("keycdn://zone.kxcdn.com").unwrap()));
}

#[test]
fn testTheFactoryAcceptsItsOwnScheme() {
    assert!(CloudflareProviderFactory.supports(&Dsn::new("cloudflare://cdn.example.com").unwrap()));
}

#[test]
fn testTheFactoryRequiresAHost() {
    assert_error(
        CloudflareProviderFactory.create(&Dsn::new("cloudflare:").unwrap()),
        INCOMPLETE_DSN,
        "The Cloudflare image provider requires a host, e.g. \"cloudflare://cdn.example.com\".",
    );
}

#[test]
fn testAnEmptyAuthorityDsnFailsInDsnItselfNotInTheFactory() {
    assert_error(
        Dsn::new("cloudflare://").and_then(|dsn| CloudflareProviderFactory.create(&dsn)),
        INVALID_ARGUMENT,
        "The image provider DSN is invalid.",
    );
}

#[test]
fn testTheFactoryCreatesAConfiguredProvider() {
    let provider = CloudflareProviderFactory
        .create(&Dsn::new("cloudflare://cdn.example.com").unwrap())
        .unwrap();

    assert!(provider.is::<CloudflareProvider>());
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
        "https://cdn.example.com/cdn-cgi/image/width=800/hero.jpg"
    );
}

#[test]
fn testTheFactoryRejectsAnUnknownOption() {
    assert_error(
        CloudflareProviderFactory
            .create(&Dsn::new("cloudflare://cdn.example.com?driver=imagick").unwrap()),
        INVALID_ARGUMENT,
        "Invalid \"cloudflare\" image provider DSN: the provider takes no option, \"driver\" given.",
    );
}
