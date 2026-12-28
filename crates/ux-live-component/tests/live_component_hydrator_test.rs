//! Port of tests/Unit/LiveComponentHydratorTest.php. Upstream's stubs
//! are a property accessor, a metadata factory that no test asks, and a
//! serializer (`new Serializer([new ObjectNormalizer()])`) that the null
//! value never reaches.
//!
//! Upstream: symfony/ux-live-component tests/Unit/LiveComponentHydratorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the hydrator shares the metadata factory (Rc), as upstream's services do"
)]

use std::rc::Rc;

use php_value::object::StdClass;
use php_value::{PhpArray, Thrown, Value};
use rstest::{fixture, rstest};
use symfony_property_access::PropertyAccess;
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_type_info::Type;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs};
use symfony_ux_live_component::live_component_hydrator::{LiveComponentHydrator, LiveSerializer};
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory,
};
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use twig::runtime::escaper::EscaperRuntime;

const FOO: &str = "Symfony\\UX\\LiveComponent\\Tests\\Unit\\Foo";

/// The component factory stub.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("the tests do not ask the component factory")
    }
}

/// The serializer, which a null value never reaches.
struct UnusedSerializer;

impl LiveSerializer for UnusedSerializer {
    fn normalize(&self, _data: &Value, _context: &PhpArray) -> Option<Result<Value, Thrown>> {
        unreachable!("the tests do not normalize")
    }

    fn denormalize(
        &self,
        _data: &Value,
        _ty: &str,
        _context: &PhpArray,
    ) -> Option<Result<Value, Thrown>> {
        unreachable!("a null value is not denormalized")
    }
}

/// `new LiveComponentHydrator([], ..., $secret, ...)`.
fn hydrator(secret: &[u8]) -> Result<LiveComponentHydrator, Thrown> {
    LiveComponentHydrator::new(
        Vec::new(),
        Box::new(PropertyAccess::create_property_accessor()),
        Rc::new(LiveComponentMetadataFactory::new(
            Box::new(NoComponents),
            Box::new(ReflectionExtractor::default()),
            TypeResolver::create(None),
            None,
            PhpArray::new(),
        )),
        Some(Box::new(UnusedSerializer)),
        secret,
        EscaperRuntime::new(b"UTF-8"),
    )
}

#[fixture]
fn foo_hydrator() -> LiveComponentHydrator {
    hydrator(b"foo").unwrap()
}

#[rstest]
fn testConstructWithEmptySecret() {
    let Err(error) = hydrator(b"") else {
        panic!("an empty secret must throw");
    };
    assert_eq!(
        (
            error.class.as_str(),
            error.message.to_string_lossy().as_ref()
        ),
        (
            "InvalidArgumentException",
            "A non-empty secret is required."
        )
    );
}

#[rstest]
fn testItCanHydrateWithNullValues(foo_hydrator: LiveComponentHydrator) {
    let metadata = LivePropMetadata::new(
        "foo",
        LiveProp::new(LivePropArgs {
            use_serializer_for_hydration: true,
            ..LivePropArgs::default()
        })
        .unwrap(),
        Some(Type::nullable(Type::object_of(FOO)).unwrap()),
    );
    // parentObject: not relevant in this test
    let Value::Object(parent) = StdClass::object(PhpArray::new()) else {
        unreachable!("StdClass::object() is an object")
    };

    let hydrated = foo_hydrator
        .hydrate_value(&Value::Null, &metadata, &parent)
        .unwrap();

    assert!(hydrated.is_null());
}
