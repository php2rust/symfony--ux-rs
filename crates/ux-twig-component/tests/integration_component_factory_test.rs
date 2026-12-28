//! tests/Integration/ComponentFactoryTest.php: names, cases and
//! assertions are PHPUnit's, on the test kernel (`kernel.rs`) and its
//! environments. `spl_object_id()` comparisons compare the object
//! handles.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/ComponentFactoryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "php-value's Object is Arc<dyn PhpObject>: Arc::ptr_eq is spl_object_id()"
)]

use std::sync::Arc;

use php_value::{Key, Object, PhpArray, Value};
use rstest::rstest;
use symfony_ux_twig_component::component_factory::ComponentFactory;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::test::interacts_with_twig_components::InteractsWithTwigComponents;

use crate::component_attributes_test::stringable;
use crate::kernel::{Kernel, component_runtime, twig};
use crate::mergeable_tokens::mergeable_tokens_of;

/// The fixture components' namespace.
const NS: &str = "Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Component\\";

/// `[$key => $value, ...]` of strings.
fn data(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, Value::from(*value));
    }
    array
}

/// `$this->createComponent($name, $data)`.
fn create_component(factory: &ComponentFactory, name: &str, data: PhpArray) -> Object {
    factory
        .create(name.as_bytes(), data)
        .unwrap()
        .component()
        .clone()
}

/// `$component->$property`.
fn property(component: &Object, name: &str) -> Value {
    component.property(name.as_bytes()).unwrap_or(Value::Null)
}

/// `$component->$method()`.
fn call(component: &Object, method: &str) -> Value {
    component.call_method(method, &[]).unwrap().unwrap()
}

/// `$metadata->getTemplate()`, as text.
fn template(metadata: &ComponentMetadata) -> String {
    metadata.template().unwrap().to_string_lossy().into_owned()
}

/// `$metadata->getName()`, as text.
fn name(metadata: &ComponentMetadata) -> String {
    metadata.name().unwrap().to_string_lossy().into_owned()
}

/// `$this->factory()->metadataFor($name)`.
fn metadata_for(kernel: &Kernel, name: &str) -> ComponentMetadata {
    kernel
        .component_factory()
        .metadata_for(name.as_bytes())
        .unwrap()
}

#[test]
fn testCreatedComponentsAreNotShared() {
    let kernel = Kernel::boot();
    let component_a = create_component(
        kernel.component_factory(),
        "component_a",
        data(&[("propA", "A"), ("propB", "B")]),
    );

    let component_b = create_component(
        kernel.component_factory(),
        "component_a",
        data(&[("propA", "C"), ("propB", "D")]),
    );

    assert!(!Arc::ptr_eq(&component_a, &component_b));
    let (Value::Object(service_a), Value::Object(service_b)) = (
        call(&component_a, "getService"),
        call(&component_b, "getService"),
    ) else {
        panic!("getService() returns objects");
    };
    assert!(Arc::ptr_eq(&service_a, &service_b));
    assert_eq!(property(&component_a, "propA"), Value::from("A"));
    assert_eq!(call(&component_a, "getPropB"), Value::from("B"));
    assert_eq!(property(&component_b, "propA"), Value::from("C"));
    assert_eq!(call(&component_b, "getPropB"), Value::from("D"));
}

#[test]
fn testNonAutoConfiguredCreatedComponentsAreNotShared() {
    let kernel = Kernel::boot();
    let component_a = create_component(kernel.component_factory(), "component_b", PhpArray::new());

    let component_b = create_component(kernel.component_factory(), "component_b", PhpArray::new());

    assert!(!Arc::ptr_eq(&component_a, &component_b));
}

#[test]
fn testCanGetUnmountedComponent() {
    let component = Kernel::boot()
        .component_factory()
        .get(b"component_a")
        .unwrap();

    assert_eq!(property(&component, "propA"), Value::Null);
    assert_eq!(call(&component, "getPropB"), Value::Null);
}

#[test]
fn testMountCanHaveOptionalParameters() {
    let kernel = Kernel::boot();
    let component = create_component(
        kernel.component_factory(),
        "component_c",
        data(&[("propA", "valueA"), ("propC", "valueC")]),
    );

    assert_eq!(property(&component, "propA"), Value::from("valueA"));
    assert_eq!(property(&component, "propB"), Value::Null);
    assert_eq!(property(&component, "propC"), Value::from("valueC"));

    let component = create_component(
        kernel.component_factory(),
        "component_c",
        data(&[("propA", "valueA"), ("propB", "valueB")]),
    );

    assert_eq!(property(&component, "propA"), Value::from("valueA"));
    assert_eq!(property(&component, "propB"), Value::from("valueB"));
    assert_eq!(property(&component, "propC"), Value::from("default"));
}

#[test]
fn testExceptionThrownIfRequiredMountParameterIsMissingFromPassedData() {
    let error = Kernel::boot()
        .component_factory()
        .create(b"component_c", PhpArray::new())
        .unwrap_err();

    assert_eq!(error.class(), "LogicException");
    assert!(String::from_utf8_lossy(error.message()).contains("\"Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Component\\ComponentC::mount()\" has a required $propA parameter. Make sure to pass it or give it a default value."));
}

#[test]
fn testStringableObjectCanBePassedToComponent() {
    let mut input = data(&[("propB", "B")]);
    input.insert("data-item-id-param", stringable("test"));
    let attributes = Kernel::boot()
        .component_factory()
        .create(b"component_a", input)
        .unwrap()
        .attributes()
        .all();

    assert_eq!(attributes, data(&[("data-item-id-param", "test")]));
}

#[test]
fn testTwigComponentServiceTagWithoutKeyUsesShortClassName() {
    // boots ComponentB, but with no key on the tag
    let kernel = Kernel::try_boot("missing_key").unwrap();
    let component = create_component(kernel.component_factory(), "ComponentB", PhpArray::new());
    assert_eq!(component.class(), format!("{NS}ComponentB"));
}

#[test]
fn testTwigComponentServiceTagWithoutKeyButCollissionCausesAnException() {
    let Err(error) = Kernel::try_boot("missing_key_with_collision") else {
        panic!("the kernel boots");
    };

    assert!(error.class.ends_with("LogicException"));
    assert!(error.message.to_string_lossy().contains("Failed creating the \"Symfony\\UX\\TwigComponent\\Tests\\Fixtures\\Component\\ComponentB\" component with the automatic name \"ComponentB\": another component already has this name. To fix this, give the component an explicit name (hint: using \"ComponentB\" will override the existing component)."));
}

#[test]
fn testAnonymous() {
    let kernel = Kernel::try_boot("anonymous_directory").unwrap();

    // Named templates should be found
    let metadata = metadata_for(&kernel, "foo:bar:baz");
    assert_eq!(template(&metadata), "components/foo/bar/baz.html.twig");

    // Unprefix anonymous templates should be found
    let metadata = metadata_for(&kernel, "AButton");
    assert_eq!(template(&metadata), "anonymous/AButton.html.twig");

    // Prefixed anonymous templates should not be found
    let error = kernel
        .component_factory()
        .metadata_for(b"anonymous:AButton")
        .unwrap_err();
    assert_eq!(error.class(), "InvalidArgumentException");
}

#[test]
fn testLoadingAnonymousComponentFromBundle() {
    let kernel = Kernel::boot();
    let metadata = metadata_for(&kernel, "Acme:Button");

    assert_eq!(template(&metadata), "@Acme/components/Button.html.twig");
    assert_eq!(name(&metadata), "Acme:Button");
    assert_eq!(metadata.get("class", Value::Null), Value::Null);
}

#[test]
fn testLoadingAnonymousComponentFromBundleWithFallback() {
    let kernel = Kernel::boot();
    // Component from external bundle with index.html.twig
    let metadata = metadata_for(&kernel, "Acme:Menu");
    assert_eq!(template(&metadata), "@Acme/components/Menu/index.html.twig");
    assert_eq!(name(&metadata), "Acme:Menu");
    assert_eq!(metadata.get("class", Value::Null), Value::Null);

    // Component from external bundle with named .html.twig
    let metadata = metadata_for(&kernel, "Acme:Menu:Item");
    assert_eq!(template(&metadata), "@Acme/components/Menu/Item.html.twig");
    assert_eq!(name(&metadata), "Acme:Menu:Item");
    assert_eq!(metadata.get("class", Value::Null), Value::Null);

    // Ensure @Acme/components/Bar.html.twig takes precedence over @Acme/components/Bar/index.html.twig
    let metadata = metadata_for(&kernel, "Acme:Bar");
    assert_eq!(template(&metadata), "@Acme/components/Bar.html.twig");
    assert_eq!(name(&metadata), "Acme:Bar");
    assert_eq!(metadata.get("class", Value::Null), Value::Null);

    // Test nested component with index.html.twig
    let metadata = metadata_for(&kernel, "Acme:Button:Secondary");
    assert_eq!(
        template(&metadata),
        "@Acme/components/Button/Secondary/index.html.twig"
    );
    assert_eq!(name(&metadata), "Acme:Button:Secondary");
    assert_eq!(metadata.get("class", Value::Null), Value::Null);
}

#[test]
fn testLoadingAnonymousComponentWithFallback() {
    let kernel = Kernel::try_boot("anonymous_directory").unwrap();

    let metadata = metadata_for(&kernel, "Menu");

    assert_eq!(template(&metadata), "anonymous/Menu/index.html.twig");
    assert_eq!(name(&metadata), "Menu");
    assert_eq!(metadata.get("class", Value::Null), Value::Null);

    let metadata = metadata_for(&kernel, "Menu:Item");

    assert_eq!(template(&metadata), "anonymous/Menu/Item.html.twig");
    assert_eq!(name(&metadata), "Menu:Item");
    assert_eq!(metadata.get("class", Value::Null), Value::Null);

    // Ensure anonymous/Bar.html.twig takes precedence over anonymous/Bar/index.html.twig
    let metadata = metadata_for(&kernel, "Bar");
    assert_eq!(template(&metadata), "anonymous/Bar.html.twig");
    assert_eq!(name(&metadata), "Bar");
    assert_eq!(metadata.get("class", Value::Null), Value::Null);
}

#[test]
fn testAutoNamingInSubDirectory() {
    let metadata = metadata_for(&Kernel::boot(), "SubDirectory:ComponentInSubDirectory");
    assert_eq!(name(&metadata), "SubDirectory:ComponentInSubDirectory");
    assert_eq!(
        template(&metadata),
        "components/SubDirectory/ComponentInSubDirectory.html.twig"
    );
}

#[test]
fn testAutoNamingWithNamePrefixAndDirectory() {
    let kernel = Kernel::boot();
    let metadata = metadata_for(&kernel, "AcmePrefix:AcmeRootComponent");
    assert_eq!(name(&metadata), "AcmePrefix:AcmeRootComponent");
    assert_eq!(
        template(&metadata),
        "acme_components/AcmeRootComponent.html.twig"
    );

    let metadata = metadata_for(&kernel, "AcmePrefix:AcmeSubDir:AcmeOtherComponent");
    assert_eq!(name(&metadata), "AcmePrefix:AcmeSubDir:AcmeOtherComponent");
    assert_eq!(
        template(&metadata),
        "acme_components/AcmeSubDir/AcmeOtherComponent.html.twig"
    );
}

#[test]
fn testAutoNamingWithNamePrefixOnly() {
    let kernel = Kernel::try_boot("no_template_directory").unwrap();
    let metadata = metadata_for(&kernel, "AcmePrefix:AcmeRootComponent");
    assert_eq!(name(&metadata), "AcmePrefix:AcmeRootComponent");
    // the "AcmePrefix" is never part of the template directory name
    // if the user wants it to be, they can set the "template_directory" option
    assert_eq!(
        template(&metadata),
        "components/AcmeRootComponent.html.twig"
    );
}

#[test]
fn testCanGetMetadataForComponentByName() {
    let metadata = metadata_for(&Kernel::boot(), "component_a");

    assert_eq!(template(&metadata), "components/component_a.html.twig");
    assert_eq!(name(&metadata), "component_a");
    assert_eq!(
        metadata.service_id().unwrap().to_string_lossy(),
        format!("{NS}ComponentA")
    );
    assert_eq!(
        metadata.class().unwrap().to_string_lossy(),
        format!("{NS}ComponentA")
    );
}

#[test]
fn testCanGetMetadataForSameComponentWithDifferentName() {
    let metadata = metadata_for(&Kernel::boot(), "component_d");

    assert_eq!(template(&metadata), "components/custom2.html.twig");
    assert_eq!(name(&metadata), "component_d");
    assert_eq!(
        metadata.service_id().unwrap().to_string_lossy(),
        "component_d"
    );
    assert_eq!(
        metadata.class().unwrap().to_string_lossy(),
        format!("{NS}ComponentB")
    );
}

#[test]
fn testCannotGetConfigByNameForNonRegisteredComponent() {
    let error = Kernel::boot()
        .component_factory()
        .metadata_for(b"tabler")
        .unwrap_err();

    assert_eq!(error.class(), "InvalidArgumentException");
    assert!(
        String::from_utf8_lossy(error.message())
            .contains("Unknown component \"tabler\". Did you mean this: \"table\"?")
    );
}

#[rstest]
#[case::tabler(
    "tabler",
    "Unknown component \"tabler\". Did you mean this: \"table\"?"
)]
#[case::basic_upper(
    "Basic",
    "Unknown component \"Basic\". Did you mean this: \"BasicComponent\"?"
)]
#[case::basic(
    "basic",
    "Unknown component \"basic\". Did you mean this: \"BasicComponent\"?"
)]
#[case::with(
    "with",
    "Unknown component \"with\". Did you mean one of these: \"with_attributes\", \"WithExposedTraitChild\", \"WithExposedTraitParent\", \"with_exposed_variables\", \"WithSlots\"?"
)]
#[case::anon_anon(
    "anonAnon",
    "Unknown component \"anonAnon\". And no matching anonymous component template was found."
)]
fn testCannotGetInvalidComponent(#[case] name: &str, #[case] expected_exception_message: &str) {
    let error = Kernel::boot()
        .component_factory()
        .get(name.as_bytes())
        .unwrap_err();

    assert_eq!(error.class(), "InvalidArgumentException");
    assert!(
        String::from_utf8_lossy(error.message()).contains(expected_exception_message),
        "{}",
        String::from_utf8_lossy(error.message())
    );
}

#[test]
fn testInputPropsStoredOnMountedComponent() {
    let mounted_component = Kernel::boot()
        .component_factory()
        .create(b"component_a", data(&[("propA", "A"), ("propB", "B")]))
        .unwrap();
    assert_eq!(
        *mounted_component.input_props().unwrap(),
        data(&[("propA", "A"), ("propB", "B")])
    );
}

/// `#[DoesNotPerformAssertions]`: no call throws.
#[test]
fn testGetComponentWithClassName() {
    let kernel = Kernel::boot();
    let factory = kernel.component_factory();
    let with_slots = format!("{NS}WithSlots");

    factory
        .create(with_slots.as_bytes(), PhpArray::new())
        .unwrap();
    factory.get(with_slots.as_bytes()).unwrap();
    factory.metadata_for(with_slots.as_bytes()).unwrap();
}

#[test]
fn testObjectDefaultValueOfAMountParameterIsNotSharedBetweenMounts() {
    let kernel = Kernel::boot();
    let fresh = |component: Object| match property(&component, "fresh") {
        Value::Object(fresh) => fresh,
        other => panic!("{other:?}"),
    };
    let first = fresh(create_component(
        kernel.component_factory(),
        "object_default_mount",
        PhpArray::new(),
    ));
    let second = fresh(create_component(
        kernel.component_factory(),
        "object_default_mount",
        PhpArray::new(),
    ));

    assert_eq!("stdClass", first.class());
    assert!(!Arc::ptr_eq(&first, &second));
}

#[test]
fn testMergeableObjectPassedToComponentIsKeptAsIs() {
    let twig = twig();
    let mergeable = mergeable_tokens_of("c");
    let mut input = data(&[("propB", "B")]);
    input.insert("data-foo", Value::Object(mergeable.clone()));

    let attributes = component_runtime(&twig)
        .renderer()
        .factory()
        .create(b"component_a", input)
        .unwrap()
        .attributes()
        .all();

    match attributes.get(&Key::from("data-foo")) {
        Some(Value::Object(kept)) => assert!(Arc::ptr_eq(&mergeable, kept)),
        other => panic!("{other:?}"),
    }
}
