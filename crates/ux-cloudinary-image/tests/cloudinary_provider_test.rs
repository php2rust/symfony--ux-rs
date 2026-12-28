//! Upstream: symfony/ux-cloudinary-image tests/CloudinaryProviderTest.php

use php_value::Value;
use php_value::url::rawurlencode;
use rstest::rstest;
use symfony_ux_cloudinary_image::{CloudinaryProvider, CloudinaryProviderFactory};
use symfony_ux_image::provider::{Dsn, ProviderFactoryInterface, ProviderInterface};
use symfony_ux_image::{Error, Fit, ImageTransformation};

use crate::support::{INCOMPLETE_DSN, INVALID_ARGUMENT, assert_error, transformation};

fn fetch() -> CloudinaryProvider {
    CloudinaryProvider::new("demo", Some("https://example.com"), None)
}

#[rstest]
#[case::width_only(
    transformation("hero.jpg", Some(800), None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/fetch/w_800/https://example.com/hero.jpg"
)]
#[case::every_common_parameter(
    transformation("a/hero.jpg", Some(800), Some(450), Some(Fit::Cover), Some("auto"), Some(80), &[]),
    "https://res.cloudinary.com/demo/image/fetch/w_800,h_450,c_fill,f_auto,q_80/https://example.com/a/hero.jpg"
)]
#[case::contain_fits_inside_the_box(
    transformation("hero.jpg", Some(800), Some(450), Some(Fit::Contain), None, None, &[]),
    "https://res.cloudinary.com/demo/image/fetch/w_800,h_450,c_fit/https://example.com/hero.jpg"
)]
#[case::jpeg_is_spelled_jpg(
    transformation("hero.png", Some(800), None, None, Some("jpeg"), None, &[]),
    "https://res.cloudinary.com/demo/image/fetch/w_800,f_jpg/https://example.com/hero.png"
)]
#[case::provider_operations(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("g", Value::from("auto")), ("e", Value::from("sharpen:100"))]),
    "https://res.cloudinary.com/demo/image/fetch/w_800,g_auto,e_sharpen:100/https://example.com/hero.jpg"
)]
#[case::leading_slash_in_the_path_is_not_doubled(
    transformation("/uploads/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/fetch/w_800/https://example.com/uploads/hero.jpg"
)]
#[case::a_space_in_a_path_segment_is_percent_encoded(
    transformation("hero image.jpg", Some(800), None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/fetch/w_800/https://example.com/hero%20image.jpg"
)]
#[case::a_question_mark_in_a_path_segment_is_encoded_not_started_as_a_query_string(
    transformation("a?b=1/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/fetch/w_800/https://example.com/a%3Fb%3D1/hero.jpg"
)]
#[case::a_hash_in_an_operation_value_is_encoded_not_started_as_a_fragment(
    transformation("hero.jpg", Some(800), None, None, None, None, &[("b", Value::from("#ff0000"))]),
    "https://res.cloudinary.com/demo/image/fetch/w_800,b_%23ff0000/https://example.com/hero.jpg"
)]
#[case::no_transformation_at_all_still_goes_through_Cloudinary(
    transformation("hero.jpg", None, None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/fetch/https://example.com/hero.jpg"
)]
fn testItGeneratesTheExpectedUrl(
    #[case] transformation: ImageTransformation,
    #[case] expected: &str,
) {
    assert_eq!(fetch().generate_url(&transformation).unwrap(), expected);
}

#[rstest]
#[case::width_only(
    transformation("hero.jpg", Some(800), None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/upload/w_800/hero.jpg"
)]
#[case::every_common_parameter(
    transformation("uploads/hero.jpg", Some(800), Some(450), Some(Fit::Cover), Some("auto"), Some(80), &[]),
    "https://res.cloudinary.com/demo/image/upload/w_800,h_450,c_fill,f_auto,q_80/uploads/hero.jpg"
)]
#[case::the_leading_slash_is_not_part_of_the_public_id(
    transformation("/uploads/hero.jpg", Some(800), None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/upload/w_800/uploads/hero.jpg"
)]
#[case::a_space_in_a_path_segment_is_percent_encoded(
    transformation("hero image.jpg", Some(800), None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/upload/w_800/hero%20image.jpg"
)]
#[case::no_transformation_at_all(
    transformation("hero.jpg", None, None, None, None, None, &[]),
    "https://res.cloudinary.com/demo/image/upload/hero.jpg"
)]
fn testWithoutAnOriginItUsesUploadDelivery(
    #[case] transformation: ImageTransformation,
    #[case] expected: &str,
) {
    let provider = CloudinaryProvider::new("demo", None, None);
    assert_eq!(provider.generate_url(&transformation).unwrap(), expected);
}

#[test]
fn testTheOriginKeepsItsPathPrefix() {
    let provider = CloudinaryProvider::new("demo", Some("https://example.com/app/"), None);
    assert_eq!(
        provider
            .generate_url(&transformation(
                "/hero.jpg",
                Some(800),
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://res.cloudinary.com/demo/image/fetch/w_800/https://example.com/app/hero.jpg"
    );
}

#[rstest]
#[case::a_slash_would_start_a_new_transformation_component("sharpen/c_scale")]
#[case::an_encoded_slash_is_decoded_by_Cloudinary_first("sharpen%2Fc_scale")]
#[case::a_comma_would_start_a_new_parameter("sharpen,w_2000")]
#[case::an_encoded_comma_is_decoded_by_Cloudinary_first("sharpen%2cw_2000")]
fn testAnOperationValueThatCloudinaryWouldSplitIsRejected(#[case] value: &str) {
    assert_error(
        fetch().generate_url(&transformation(
            "hero.jpg",
            None,
            None,
            None,
            None,
            None,
            &[("e", Value::from(value))],
        )),
        INVALID_ARGUMENT,
        &format!(
            "The value \"{value}\" of the \"e\" Cloudinary operation must not contain a \"/\" or a \",\"."
        ),
    );
}

#[test]
fn testItSignsTheUrlTheSameWayAsTheCloudinarySdk() {
    let provider =
        CloudinaryProvider::new("test123", Some("http://google.com"), Some("b".to_owned()));
    assert_eq!(
        provider
            .generate_url(&transformation(
                "path/to/image.png",
                None,
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://res.cloudinary.com/test123/image/fetch/s--hH_YcbiS--/http://google.com/path/to/image.png"
    );
}

#[test]
fn testItSignsAnUploadUrlTheSameWayAsTheCloudinarySdk() {
    let provider = CloudinaryProvider::new("test123", None, Some("b".to_owned()));
    assert_eq!(
        provider
            .generate_url(&transformation(
                "sample.jpg",
                None,
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://res.cloudinary.com/test123/image/upload/s--v2fTPYTu--/sample.jpg"
    );
}

#[test]
fn testTheUploadSignatureCoversTheTransformationAndTheDecodedPublicId() {
    let provider = CloudinaryProvider::new("demo", None, Some("secret".to_owned()));

    assert_eq!(
        provider
            .generate_url(&transformation(
                "/uploads/hero.jpg",
                Some(800),
                Some(450),
                Some(Fit::Cover),
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://res.cloudinary.com/demo/image/upload/s--gNRhgbXl--/w_800,h_450,c_fill/uploads/hero.jpg"
    );
    assert_eq!(
        provider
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
        "https://res.cloudinary.com/demo/image/upload/s--UxzL8AXX--/w_800/hero%20image.jpg"
    );
}

#[test]
fn testTheSignatureCoversTheTransformation() {
    let provider = CloudinaryProvider::new(
        "demo",
        Some("https://example.com"),
        Some("secret".to_owned()),
    );
    assert_eq!(
        provider
            .generate_url(&transformation(
                "hero.jpg",
                Some(800),
                Some(450),
                Some(Fit::Cover),
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://res.cloudinary.com/demo/image/fetch/s---eG9qMD---/w_800,h_450,c_fill/https://example.com/hero.jpg"
    );
}

#[test]
fn testTheSignatureCoversTheDecodedPath() {
    let provider = CloudinaryProvider::new(
        "demo",
        Some("https://example.com"),
        Some("secret".to_owned()),
    );
    assert_eq!(
        provider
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
        "https://res.cloudinary.com/demo/image/fetch/s--23LKKv2O--/w_800/https://example.com/hero%20image.jpg"
    );
}

#[test]
fn testItAdvertisesAutoFormatSupport() {
    assert!(fetch().supports_auto_format());
}

#[test]
fn testItAdvertisesItsSupportedOperations() {
    assert_eq!(
        fetch().get_supported_operations(),
        [
            "a", "b", "bo", "co", "d", "dpr", "e", "fl", "g", "o", "r", "t", "x", "y", "z"
        ]
    );
}

#[test]
fn testItAdvertisesItsSupportedFormats() {
    assert_eq!(
        fetch().get_supported_formats(),
        ["avif", "webp", "jpeg", "png"]
    );
}

#[test]
fn testItAdvertisesItsName() {
    assert_eq!(fetch().get_name(), "cloudinary");
}

#[test]
fn testTheFactoryRejectsAnotherScheme() {
    assert!(
        !CloudinaryProviderFactory.supports(&Dsn::new("cloudflare://cdn.example.com").unwrap())
    );
}

#[test]
fn testTheFactoryAcceptsItsOwnScheme() {
    assert!(
        CloudinaryProviderFactory
            .supports(&Dsn::new("cloudinary://demo?origin=https://example.com").unwrap())
    );
}

#[test]
fn testTheFactoryRequiresACloudName() {
    assert_error(
        CloudinaryProviderFactory
            .create(&Dsn::new("cloudinary:?origin=https://example.com").unwrap()),
        INCOMPLETE_DSN,
        "The Cloudinary image provider requires a cloud name, e.g. \"cloudinary://my-cloud\".",
    );
}

#[test]
fn testTheFactoryCreatesAnUploadProviderWithoutAnOrigin() {
    let provider = CloudinaryProviderFactory
        .create(&Dsn::new("cloudinary://demo").unwrap())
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
        "https://res.cloudinary.com/demo/image/upload/w_800/hero.jpg"
    );
}

#[test]
fn testTheFactoryPassesTheSecretOnWithoutAnOrigin() {
    let provider = CloudinaryProviderFactory
        .create(&Dsn::new("cloudinary://test123?api_secret=b").unwrap())
        .unwrap();
    assert_eq!(
        provider
            .generate_url(&transformation(
                "sample.jpg",
                None,
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://res.cloudinary.com/test123/image/upload/s--v2fTPYTu--/sample.jpg"
    );
}

#[rstest]
#[case::no_scheme("example.com")]
#[case::not_http("ftp://example.com")]
#[case::no_host("https:///uploads")]
#[case::a_query_string("https://example.com?a=1")]
#[case::a_fragment("https://example.com#a")]
fn testTheFactoryRejectsAnOriginThatIsNotAnAbsoluteHttpUrl(#[case] origin: &str) {
    let origin = String::from_utf8_lossy(&rawurlencode(origin.as_bytes())).into_owned();
    assert_error(
        CloudinaryProviderFactory
            .create(&Dsn::new(&format!("cloudinary://demo?origin={origin}")).unwrap()),
        INVALID_ARGUMENT,
        "The option \"origin\" with value",
    );
}

#[test]
fn testTheFactoryCreatesAConfiguredProvider() {
    let provider = CloudinaryProviderFactory
        .create(&Dsn::new("cloudinary://demo?origin=https://example.com").unwrap())
        .unwrap();

    assert!(provider.is::<CloudinaryProvider>());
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
        "https://res.cloudinary.com/demo/image/fetch/w_800/https://example.com/hero.jpg"
    );
}

#[test]
fn testTheFactoryPassesTheSecretOn() {
    let provider = CloudinaryProviderFactory
        .create(&Dsn::new("cloudinary://test123?origin=http://google.com&api_secret=b").unwrap())
        .unwrap();

    assert_eq!(
        provider
            .generate_url(&transformation(
                "path/to/image.png",
                None,
                None,
                None,
                None,
                None,
                &[]
            ))
            .unwrap(),
        "https://res.cloudinary.com/test123/image/fetch/s--hH_YcbiS--/http://google.com/path/to/image.png"
    );
}

#[test]
fn testTheFactoryRejectsAnEmptyApiSecret() {
    assert_error(
        CloudinaryProviderFactory
            .create(&Dsn::new("cloudinary://demo?origin=https://example.com&api_secret=").unwrap()),
        INVALID_ARGUMENT,
        "The option \"api_secret\" with value \"\" is invalid.",
    );
}

#[test]
fn testTheFactoryRejectsAnUnknownOption() {
    assert_error(
        CloudinaryProviderFactory.create(
            &Dsn::new("cloudinary://demo?origin=https://example.com&driver=imagick").unwrap(),
        ),
        INVALID_ARGUMENT,
        "The option \"driver\" does not exist. Defined options are: \"api_secret\", \"origin\".",
    );
}

/// `generateUrl(new ImageTransformation($publicId, width: 800))`.
fn url_of(provider: &CloudinaryProvider, public_id: &str) -> Result<String, Error> {
    provider.generate_url(&transformation(
        public_id,
        Some(800),
        None,
        None,
        None,
        None,
        &[],
    ))
}

/// A provider that signs its upload URLs.
fn signed() -> CloudinaryProvider {
    CloudinaryProvider::new("demo", None, Some("secret".to_owned()))
}

/// `provideSignedPublicIdsThatCloudinaryWouldSplit()`.
#[rstest]
#[case::a_parameter("w_4000/avatars/42.png", "w_4000")]
#[case::a_leading_slash("/w_4000/avatars/42.png", "w_4000")]
#[case::several_parameters("w_4000,h_4000,c_fill/avatars/42.png", "w_4000,h_4000,c_fill")]
#[case::a_parameter_after_a_comma("uploads,e_blur:2000/hero.jpg", "uploads,e_blur:2000")]
#[case::an_overlay("l_sample/fl_layer_apply/hero.jpg", "l_sample")]
#[case::a_named_transformation("t_original/hero.jpg", "t_original")]
#[case::a_variable("$w_4000/hero.jpg", "$w_4000")]
#[case::an_encoded_parameter_is_decoded_by_Cloudinary_first("%65_blur/hero.jpg", "e_blur")]
#[case::an_encoded_slash_is_decoded_by_Cloudinary_first("e_blur%2Fhero.jpg", "e_blur")]
fn testASignedPublicIdWhoseFirstFolderReadsAsATransformationIsRejected(
    #[case] public_id: &str,
    #[case] folder: &str,
) {
    assert_error(
        url_of(&signed(), public_id),
        INVALID_ARGUMENT,
        &format!(
            "The first folder \"{folder}\" of the Cloudinary public ID \"{public_id}\" must not read as a transformation when URLs are signed."
        ),
    );
}

/// `provideSignedPublicIds()`.
#[rstest]
#[case::a_file_name(
    "w_4000.jpg",
    "https://res.cloudinary.com/demo/image/upload/s--IR6ZwFTY--/w_800/w_4000.jpg"
)]
#[case::underscores_in_a_folder(
    "my_folder/user_uploads/hero.jpg",
    "https://res.cloudinary.com/demo/image/upload/s--ffpsJ9QO--/w_800/my_folder/user_uploads/hero.jpg"
)]
#[case::a_parameter_after_the_first_folder(
    "users/u_42/avatar.png",
    "https://res.cloudinary.com/demo/image/upload/s--wOgOGkT6--/w_800/users/u_42/avatar.png"
)]
fn testASignedPublicIdWhoseFirstFolderIsNoTransformationIsAccepted(
    #[case] public_id: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, url_of(&signed(), public_id).unwrap());
}

#[test]
fn testAnUnsignedPublicIdIsNotChecked() {
    let provider = CloudinaryProvider::new("demo", None, None);

    assert_eq!(
        "https://res.cloudinary.com/demo/image/upload/w_800/w_4000/hero.jpg",
        url_of(&provider, "w_4000/hero.jpg").unwrap()
    );
}

#[test]
fn testAFetchedPathIsNotChecked() {
    let provider = CloudinaryProvider::new(
        "demo",
        Some("https://example.com"),
        Some("secret".to_owned()),
    );

    assert_eq!(
        "https://res.cloudinary.com/demo/image/fetch/s--B09enXfd--/w_800/https://example.com/w_4000/hero.jpg",
        url_of(&provider, "w_4000/hero.jpg").unwrap()
    );
}
