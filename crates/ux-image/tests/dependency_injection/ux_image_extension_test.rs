//! Port of tests/DependencyInjection/UXImageExtensionTest.php.
//!
//! `UXImageBundle::$bridges` is replaced for the test's thread
//! ([`bridges::set_for_thread`]); the bridge's factory class is in the
//! container's class registry, as `class_exists()` sees it.
//!
//! Upstream: symfony/ux-image tests/DependencyInjection/UXImageExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the container takes its class registry as Arc"
)]

use std::sync::Arc;

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassMetadata;
use symfony_dependency_injection::definition::Index;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::reference::Reference;
use symfony_ux_image::ImageUrlGenerator;
use symfony_ux_image::provider::NullProviderFactory;
use symfony_ux_image::provider::bridges::{self, Bridge};
use symfony_ux_image::renderer::LayoutResolver;
use symfony_ux_image::renderer::image_renderer_interface::IMAGE_RENDERER_INTERFACE;
use symfony_ux_image::ux_image_bundle::UxImageBundle;

use crate::fixtures::fake_provider_factory::FakeProviderFactory;
use crate::support::{int, map_value, s};

/// `buildContainer($config)`.
fn build_container(config: PhpArray) -> symfony_dependency_injection::Result<ContainerBuilder> {
    let mut container = ContainerBuilder::new();
    container.set_parameter("kernel.environment", Value::from("test"))?;
    container.set_parameter("kernel.build_dir", Value::from(env!("CARGO_MANIFEST_DIR")))?;
    let mut registry = (*container.class_registry()).clone();
    registry.add_class(ClassMetadata::class(FakeProviderFactory::CLASS));
    container.set_class_registry(Arc::new(registry));

    let bundle = UxImageBundle::bundle();
    bundle
        .get_container_extension()?
        .expect("an extension")
        .load(&[Value::from(config)], &mut container)?;
    Ok(container)
}

fn built(config: PhpArray) -> ContainerBuilder {
    build_container(config).unwrap()
}

/// `getDefinition($id)->getArgument($index)`.
fn argument(container: &ContainerBuilder, id: &str, index: impl Into<Index>) -> Value {
    container
        .get_definition(id)
        .unwrap()
        .argument(index)
        .unwrap()
}

fn list(values: &[Value]) -> Value {
    Value::Array(PhpArray::list(values.iter().cloned()))
}

/// `expectException(InvalidConfigurationException::class)` and its message.
#[track_caller]
fn assert_invalid(config: PhpArray, message: &str) {
    let error = build_container(config).expect_err("an InvalidConfigurationException");
    // InvalidTypeException extends InvalidConfigurationException.
    assert!(
        [
            "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException",
            "Symfony\\Component\\Config\\Definition\\Exception\\InvalidTypeException",
        ]
        .contains(&error.class().as_str()),
        "{}",
        error.class()
    );
    assert!(error.message().contains(message), "{}", error.message());
}

/// `UXImageBundle::$bridges = ['fake' => ['factory' => FakeProviderFactory::class]]`.
fn fake_bridge() -> bridges::Restore {
    bridges::set_for_thread(vec![(
        "fake".to_owned(),
        Bridge {
            factory: FakeProviderFactory::CLASS.to_owned(),
        },
    )])
}

#[test]
fn testItRegistersTheRendererWithTheConfiguredFormats() {
    let container = built(php_array![
        "provider" => "fake://default",
        "formats" => PhpArray::list([s("webp"), s("jpeg")]),
    ]);

    assert!(container.has_definition("ux_image.renderer"));
    assert!(list(&[s("webp"), s("jpeg")]).identical(&argument(&container, "ux_image.renderer", 2)));
}

#[test]
fn testTheDefaultFormatsAreAvifWebpJpeg() {
    let container = built(PhpArray::new());

    assert!(
        list(&[s("avif"), s("webp"), s("jpeg")]).identical(&argument(
            &container,
            "ux_image.renderer",
            2
        ))
    );
}

#[test]
fn testItRegistersTheLayoutResolverWithTheConfiguredResolutions() {
    let container = built(php_array![
        "provider" => "fake://default",
        "resolutions" => PhpArray::list([int(1600), int(800), int(400)]),
    ]);

    assert!(container.has_definition("ux_image.layout_resolver"));
    assert!(list(&[int(1600), int(800), int(400)]).identical(&argument(
        &container,
        "ux_image.layout_resolver",
        0
    )));
}

#[test]
fn testTheDefaultResolutionsAreTheUnpicLadder() {
    let container = built(PhpArray::new());

    let expected: Vec<Value> = LayoutResolver::DEFAULT_RESOLUTIONS
        .iter()
        .copied()
        .map(int)
        .collect();
    assert!(list(&expected).identical(&argument(&container, "ux_image.layout_resolver", 0)));
}

#[test]
fn testItFallsBackToTheNullProviderWhenNoDsnIsConfigured() {
    let container = built(PhpArray::new());

    let definition = container
        .get_definition("ux_image.provider_factory.null")
        .unwrap();
    assert_eq!(
        (
            definition.class().as_deref(),
            definition.has_tag("ux_image.provider_factory")
        ),
        (Some(NullProviderFactory::CLASS), true)
    );
}

#[test]
fn testItRegistersTheNullProviderEvenWhenADsnIsConfigured() {
    let container = built(php_array!["provider" => "fake://default"]);

    assert!(container.has_definition("ux_image.provider_factory.null"));
}

#[test]
fn testTheDefaultDsnReachesTheProviderService() {
    let container = built(PhpArray::new());

    assert!(s("null://null").identical(&argument(&container, "ux_image.provider", 0)));
}

#[test]
fn testTheConfiguredDsnReachesTheProviderService() {
    let container = built(php_array!["provider" => "fake://default"]);

    assert!(s("fake://default").identical(&argument(&container, "ux_image.provider", 0)));
}

#[test]
fn testTheRendererInterfaceIsAliasedToTheRendererService() {
    let container = built(PhpArray::new());

    assert!(container.has_alias(IMAGE_RENDERER_INTERFACE));
    assert_eq!(
        container
            .get_alias(IMAGE_RENDERER_INTERFACE)
            .unwrap()
            .to_string(),
        "ux_image.renderer"
    );
}

#[test]
fn testItRegistersATaggedProviderFactoryForEachAvailableBridge() {
    let _bridges = fake_bridge();

    let container = built(PhpArray::new());

    let definition = container
        .get_definition("ux_image.provider_factory.fake")
        .unwrap();
    assert_eq!(
        (
            definition.class().as_deref(),
            definition.has_tag("ux_image.provider_factory")
        ),
        (Some(FakeProviderFactory::CLASS), true)
    );
}

#[test]
fn testProviderFactoriesAreTaggedWithTheirName() {
    let _bridges = fake_bridge();

    let container = built(PhpArray::new());

    let tag = |id: &str| {
        Value::Array(
            container
                .get_definition(id)
                .unwrap()
                .tag("ux_image.provider_factory"),
        )
    };
    assert!(
        list(&[map_value([("provider", s("null"))])])
            .identical(&tag("ux_image.provider_factory.null"))
    );
    assert!(
        list(&[map_value([("provider", s("fake"))])])
            .identical(&tag("ux_image.provider_factory.fake"))
    );
}

#[test]
fn testTheUrlGeneratorIsAutowirable() {
    let container = built(PhpArray::new());

    assert_eq!(
        (
            container
                .get_alias(ImageUrlGenerator::CLASS)
                .unwrap()
                .to_string(),
            container
                .get_definition("ux_image.url_generator")
                .unwrap()
                .class()
        ),
        (
            "ux_image.url_generator".to_owned(),
            Some(ImageUrlGenerator::CLASS.to_owned())
        )
    );
}

#[test]
fn testTheConfiguredQualityReachesTheUrlGenerator() {
    let container = built(php_array!["quality" => 75]);

    assert!(int(75).identical(&argument(
        &container,
        "ux_image.url_generator",
        "$defaultQuality"
    )));
}

#[test]
fn testTheQualityDefaultsToTheProviders() {
    let container = built(PhpArray::new());

    assert!(argument(&container, "ux_image.url_generator", "$defaultQuality").is_null());
}

#[test]
fn testAQualityOutOfRangeIsRejected() {
    assert_invalid(
        php_array!["quality" => 0],
        "The value 0 is too small for path \"ux_image.quality\".",
    );
}

#[test]
fn testThePresetsDefaultToNone() {
    let container = built(PhpArray::new());

    assert!(Value::Array(PhpArray::new()).identical(&argument(&container, ".ux_image.presets", 0)));
}

#[test]
fn testTheUrlGeneratorAndTheRendererShareThePresetsService() {
    let container = built(PhpArray::new());

    let reference = |value: Value| {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Reference>())
            .map(ToString::to_string)
    };
    assert_eq!(
        (
            reference(argument(&container, "ux_image.url_generator", "$presets")),
            reference(argument(&container, "ux_image.renderer", 4))
        ),
        (
            Some(".ux_image.presets".to_owned()),
            Some(".ux_image.presets".to_owned())
        )
    );
}

#[test]
fn testTheConfiguredPresetsReachThePresetsService() {
    let container =
        built(php_array!["presets" => php_array!["thumbnail" => php_array!["width" => 200]]]);

    let expected = map_value([(
        "thumbnail",
        map_value([
            ("width", int(200)),
            ("operations", Value::Array(PhpArray::new())),
        ]),
    )]);
    assert!(expected.identical(&argument(&container, ".ux_image.presets", 0)));
}

#[test]
fn testPresetAndOperationNamesAreKeptAsWritten() {
    let presets = php_array![
        "warm-summer" => php_array!["operations" => php_array!["my-cdn" => php_array!["some-op" => 1]]],
    ];

    let container = built(php_array!["presets" => presets]);

    let argument = argument(&container, ".ux_image.presets", 0);
    let argument = argument.as_array().unwrap();
    let keys: Vec<String> = argument
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect();
    let operations = argument
        .get(&"warm-summer".into())
        .and_then(Value::as_array)
        .and_then(|preset| preset.get(&"operations".into()))
        .cloned()
        .unwrap_or_default();
    assert_eq!(keys, ["warm-summer"]);
    assert!(map_value([("my-cdn", map_value([("some-op", int(1))]))]).identical(&operations));
}

#[test]
fn testAPresetRejectsAPlacementOption() {
    assert_invalid(
        php_array!["presets" => php_array!["hero" => php_array!["layout" => "full-width"]]],
        "Unrecognized option \"layout\" under \"ux_image.presets.hero\".",
    );
}

#[test]
fn testAPresetQualityOutOfRangeIsRejected() {
    assert_invalid(
        php_array!["presets" => php_array!["thumbnail" => php_array!["quality" => 0]]],
        "The value 0 is too small for path \"ux_image.presets.thumbnail.quality\".",
    );
}

#[test]
fn testAnEmptyPresetFormatIsRejected() {
    assert_invalid(
        php_array!["presets" => php_array!["thumbnail" => php_array!["format" => ""]]],
        "The path \"ux_image.presets.thumbnail.format\" cannot contain an empty value, but got \"\".",
    );
}

#[test]
fn testANonStringPresetFormatIsRejected() {
    assert_invalid(
        php_array!["presets" => php_array!["thumbnail" => php_array!["format" => true]]],
        "Invalid type for path \"ux_image.presets.thumbnail.format\". Expected \"string\", but got \"bool\".",
    );
}

#[test]
fn testANameKeyInsideAPresetIsRejectedRatherThanRenamingIt() {
    assert_invalid(
        php_array!["presets" => php_array!["thumbnail" => php_array!["name" => "other", "width" => 200]]],
        "Unrecognized option \"name\" under \"ux_image.presets.thumbnail\".",
    );
}

#[test]
fn testANullPresetOperationIsRejected() {
    assert_invalid(
        php_array!["presets" => php_array!["blurry" => php_array!["operations" => php_array!["cloudflare" => php_array!["blur" => Value::Null]]]]],
        "The path \"ux_image.presets.blurry.operations.cloudflare.blur\" cannot contain an empty value, but got null.",
    );
}

#[test]
fn testAProviderOperationInsideAPresetIsRejectedRatherThanRenamingTheProvider() {
    assert_invalid(
        php_array!["presets" => php_array!["hero" => php_array!["operations" => php_array!["my-cdn" => php_array!["provider" => "s3", "blur" => 5]]]]],
        "The operation name \"provider\" under \"ux_image.presets.hero.operations.my-cdn\" is reserved.",
    );
}

#[test]
fn testAPresetFitOutsideTheEnumIsRejected() {
    assert_invalid(
        php_array!["presets" => php_array!["thumbnail" => php_array!["fit" => "scale-down"]]],
        "Invalid configuration for path \"ux_image.presets.thumbnail.fit\": The value \"scale-down\" is not allowed, expected one of \"cover\", \"contain\".",
    );
}
