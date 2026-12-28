//! Upstream: symfony/ux-imagor-image tests/ImagorProviderTest.php

#![expect(
    clippy::disallowed_types,
    reason = "providers are shared services (Arc) and the container is shared, as in PHP"
)]

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{ContainerBuilder, recorded_classes};
use symfony_ux_image::dependency_injection::service_objects::ProviderObject;
use symfony_ux_image::provider::{
    Dsn, ProviderFactoryInterface, ProviderInterface, SharedProvider,
};
use symfony_ux_image::ux_image_bundle::UxImageBundle;
use symfony_ux_image::{Fit, GenerateOptions, ImageTransformation, ImageUrlGenerator};
use symfony_ux_imagor_image::{ImagorProvider, ImagorProviderFactory, Signer};

use crate::support::{INCOMPLETE_DSN, INVALID_ARGUMENT, assert_error, map, transformation};

/// `new ImagorProvider('https://images.example.com')`.
fn provider() -> ImagorProvider {
    ImagorProvider::new("https://images.example.com", None, None)
}

/// `new ImageTransformation($path)`.
fn image(path: &str) -> ImageTransformation {
    transformation(path, None, None, None, None, None, &[])
}

/// `new ImageTransformation('hero.jpg', operations: $operations)`.
fn with_operations(operations: &[(&str, Value)]) -> ImageTransformation {
    transformation("hero.jpg", None, None, None, None, None, operations)
}

/// `new ImagorProviderFactory()->create(new Dsn($dsn))`.
fn create(dsn: &str) -> Result<SharedProvider, symfony_ux_image::Error> {
    ImagorProviderFactory.create(&Dsn::new(dsn).unwrap())
}

/// `provideUrls()`.
#[rstest]
#[case::no_options(image("hero.jpg"), "hero.jpg")]
#[case::width(
    transformation("hero.jpg", Some(800), None, None, None, None, &[]),
    "800x0/hero.jpg"
)]
#[case::height(
    transformation("hero.jpg", None, Some(450), None, None, None, &[]),
    "0x450/hero.jpg"
)]
#[case::cover(
    transformation("hero.jpg", Some(800), Some(450), Some(Fit::Cover), Some("webp"), Some(80), &[]),
    "800x450/filters:quality(80):format(webp)/hero.jpg"
)]
#[case::contain(
    transformation("hero.jpg", Some(800), Some(450), Some(Fit::Contain), None, None, &[]),
    "fit-in/800x450/hero.jpg"
)]
#[case::jpeg(
    transformation("hero.jpg", None, None, None, Some("jpeg"), None, &[]),
    "filters:format(jpeg)/hero.jpg"
)]
#[case::storage_key(image("/bucket/hero image.jpg"), "bucket%2Fhero%20image.jpg")]
#[case::source_query(
    image("https://origin.test/a%20b.jpg?v=1&size=2#page"),
    "https%3A%2F%2Forigin.test%2Fa%2520b.jpg%3Fv%3D1%26size%3D2%23page"
)]
#[case::source_cannot_become_operations(
    image("meta/filters:grayscale()/a.jpg"),
    "meta%2Ffilters%3Agrayscale%28%29%2Fa.jpg"
)]
#[case::special_filename(image("café+100%.jpg"), "caf%C3%A9%2B100%25.jpg")]
#[case::ordered_filters(
    with_operations(&[
        ("rotate", Value::Int(90)),
        ("crop", Value::from("10,20,30,40")),
        ("grayscale", Value::Bool(true)),
        ("strip_exif", Value::Bool(false)),
    ]),
    "filters:rotate(90):crop(10,20,30,40):grayscale()/hero.jpg"
)]
#[case::zero_is_not_omitted(
    with_operations(&[("brightness", Value::Int(0))]),
    "filters:brightness(0)/hero.jpg"
)]
#[case::focal_region(
    with_operations(&[("focal", Value::from("10x20:30x40"))]),
    "filters:focal(10x20:30x40)/hero.jpg"
)]
fn testUrls(#[case] transformation: ImageTransformation, #[case] path: &str) {
    assert_eq!(
        format!("https://images.example.com/unsafe/{path}"),
        provider().generate_url(&transformation).unwrap()
    );
}

#[rstest]
fn testOriginEncodesFilenameBeforeEncodingTheSource() {
    let provider = ImagorProvider::new(
        "https://images.example.com/proxy/",
        None,
        Some("https://origin.test/media/"),
    );

    let url = provider.generate_url(&image("/a b?#%.jpg")).unwrap();

    assert_eq!(
        "https://images.example.com/proxy/unsafe/https%3A%2F%2Forigin.test%2Fmedia%2Fa%2520b%253F%2523%2525.jpg",
        url
    );
}

#[rstest]
fn testAnAbsoluteSourceStaysUnderTheOrigin() {
    let provider = ImagorProvider::new(
        "https://images.example.com",
        Some("secret".to_owned()),
        Some("https://origin.test"),
    );

    let url = provider
        .generate_url(&image("http://169.254.169.254/latest/meta-data/"))
        .unwrap();

    assert!(
        url.ends_with(
            "/https%3A%2F%2Forigin.test%2Fhttp%253A%2F%2F169.254.169.254%2Flatest%2Fmeta-data%2F"
        ),
        "{url}"
    );
}

/// `provideSignatures()`: generated independently by upstream with
/// `imagorpath.NewHMACSigner` from Imagor v1.9.13.
#[rstest]
#[case(Signer::Sha1, 0, "xqIjQjjuAWi5TgqFIYtYNYceflA=")]
#[case(Signer::Sha256, 40, "mqayiXbd1wwtfx_fD-JxRqtFSMVIy7fO_vk6eoAh")]
#[case(
    Signer::Sha512,
    0,
    "34NIUztGQsU_3ezmBC-75zlD7lOIP-Gw2Wk1Fcnv0TIQOktkJ3S_wiCUajVjht4G9x5LJqyQCjOG36yq5YEp_g=="
)]
fn testStockImagorSignatures(
    #[case] signer: Signer,
    #[case] truncate: usize,
    #[case] signature: &str,
) {
    let provider = ImagorProvider::new(
        "https://images.example.com/proxy",
        Some("secret".to_owned()),
        None,
    )
    .with_signer(signer, truncate);
    let transformation = transformation(
        "https://origin.test/a.jpg?v=1",
        Some(800),
        Some(450),
        Some(Fit::Cover),
        Some("webp"),
        Some(80),
        &[],
    );

    assert_eq!(
        format!(
            "https://images.example.com/proxy/{signature}/800x450/filters:quality(80):format(webp)/https%3A%2F%2Forigin.test%2Fa.jpg%3Fv%3D1"
        ),
        provider.generate_url(&transformation).unwrap()
    );
}

#[rstest]
fn testFactory() {
    let supports = |dsn| ImagorProviderFactory.supports(&Dsn::new(dsn).unwrap());

    let provider = create(
        "imagor://localhost:8000/proxy?secure=false&origin=https%3A%2F%2Forigin.test%2Fmedia",
    )
    .unwrap();

    assert!(supports("imagor://localhost"));
    assert!(!supports("imgix://localhost"));
    assert_eq!(
        "http://localhost:8000/proxy/unsafe/https%3A%2F%2Forigin.test%2Fmedia%2Fhero.jpg",
        provider.generate_url(&image("hero.jpg")).unwrap()
    );
    assert_eq!("imagor", provider.get_name());
    assert!(!provider.supports_auto_format());
    assert_eq!(
        vec!["avif", "webp", "jpeg", "png"],
        provider.get_supported_formats()
    );
}

#[rstest]
fn testBundleRegistersAndResolvesTheProvider() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter("kernel.environment", Value::from("test"))
        .unwrap();
    container
        .set_parameter("kernel.build_dir", Value::from(env!("CARGO_MANIFEST_DIR")))
        .unwrap();
    // The classes PHP declared for the kernel of symfony/ux-image.
    let recording: serde_json::Value =
        serde_json::from_str(include_str!("../../ux-image/tests/data/kernel.json")).unwrap();
    let mut registry =
        recorded_classes::registry(&recording["classes"], env!("CARGO_MANIFEST_DIR"));
    symfony_ux_image::register_classes(&mut registry);
    symfony_ux_imagor_image::register(&mut registry);
    container.set_class_registry(Arc::new(registry));
    let bundle = UxImageBundle::bundle();
    bundle.build(&mut container).unwrap();
    bundle
        .get_container_extension()
        .unwrap()
        .expect("an extension")
        .load(
            &[Value::Array(
                php_array!["provider" => "imagor://images.example.com"],
            )],
            &mut container,
        )
        .unwrap();
    container
        .get_definition("ux_image.provider")
        .unwrap()
        .set_public(true);

    let factory_tags = container
        .get_definition("ux_image.provider_factory.imagor")
        .unwrap()
        .tag("ux_image.provider_factory");
    container.compile(false).unwrap();
    let container = Arc::new(Mutex::new(container));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));
    let provider = container
        .lock()
        .unwrap()
        .get("ux_image.provider", InvalidBehavior::Exception)
        .unwrap()
        .expect("a service");

    assert_eq!(
        PhpArray::list([Value::Array(php_array!["provider" => "imagor"])]),
        factory_tags
    );
    let provider = ProviderObject::of(&provider).expect("a provider");
    assert!(provider.as_any().is::<ImagorProvider>());
    assert_eq!(
        "https://images.example.com/unsafe/hero.jpg",
        provider.generate_url(&image("hero.jpg")).unwrap()
    );
}

#[rstest]
fn testFactorySigningOptions() {
    let expected = ImagorProvider::new(
        "https://images.example.com",
        Some("secret".to_owned()),
        None,
    )
    .with_signer(Signer::Sha256, 40);

    let provider =
        create("imagor://images.example.com?sign_key=secret&signer=sha256&sign_truncate=40")
            .unwrap();

    assert_eq!(
        expected.generate_url(&image("hero.jpg")).unwrap(),
        provider.generate_url(&image("hero.jpg")).unwrap()
    );
}

#[rstest]
fn testMissingHost() {
    assert_error(create("imagor:"), INCOMPLETE_DSN, "");
}

/// `provideInvalidDsns()`.
#[rstest]
#[case("?unknown=1")]
#[case("?sign_key=")]
#[case("?sign_key[]=x")]
#[case("?signer=md5")]
#[case("?sign_truncate=16")]
#[case("?sign_truncate=89")]
#[case("?sign_truncate=-1")]
#[case("?sign_truncate=abc")]
#[case("?secure=maybe")]
#[case("?origin=relative")]
#[case("?origin=https://example.com?x=1")]
fn testInvalidDsn(#[case] suffix: &str) {
    assert_error(
        create(&format!("imagor://localhost{suffix}")),
        INVALID_ARGUMENT,
        "",
    );
}

/// `provideInvalidOperations()`.
#[rstest]
#[case::a_flag_takes_a_boolean("grayscale", Value::from("false"))]
#[case::an_argument_cannot_close_the_filter("blur", Value::from("1):format(png"))]
#[case::an_argument_cannot_add_a_path_segment("fill", Value::from("red/other.jpg"))]
#[case::an_argument_must_be_a_scalar("blur", Value::Array(PhpArray::new()))]
#[case::an_argument_must_be_a_number_or_a_string("blur", Value::Bool(true))]
fn testInvalidOperations(#[case] name: &str, #[case] value: Value) {
    assert_error(
        provider().generate_url(&with_operations(&[(name, value)])),
        INVALID_ARGUMENT,
        "",
    );
}

/// `new ImageUrlGenerator(new ImagorProvider(...), ['imagor'])`.
fn generator() -> ImageUrlGenerator {
    ImageUrlGenerator::with(
        Arc::new(provider()),
        Some(vec!["imagor".to_owned()]),
        None,
        None,
    )
}

/// `operations: ['imagor' => [$name => true]]`.
fn flag(name: &str) -> PhpArray {
    map(&[("imagor", Value::Array(map(&[(name, Value::Bool(true))])))])
}

/// `provideUnsupportedOperations()`.
#[rstest]
#[case::an_unknown_filter("ocr")]
#[case::the_meta_endpoint("meta")]
#[case::the_common_format("format")]
#[case::the_common_quality("quality")]
fn testUrlGeneratorRejectsUnsupportedOperations(#[case] name: &str) {
    assert_error(
        generator().generate(
            "hero.jpg",
            GenerateOptions {
                operations: flag(name),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        &format!("The image operation \"{name}\" is not supported by the \"imagor\" provider"),
    );
}

#[rstest]
fn testUrlGeneratorDefaultsToCoverAndRejectsAutoFormat() {
    let url = generator()
        .generate(
            "hero.jpg",
            GenerateOptions {
                width: Some(400),
                height: Some(300),
                operations: flag("grayscale"),
                ..GenerateOptions::default()
            },
        )
        .unwrap();

    assert_eq!(
        "https://images.example.com/unsafe/400x300/filters:grayscale()/hero.jpg",
        url
    );
    assert_error(
        generator().generate(
            "hero.jpg",
            GenerateOptions {
                format: Some("auto".to_owned()),
                ..GenerateOptions::default()
            },
        ),
        INVALID_ARGUMENT,
        "",
    );
}
