//! Port of the tests of tests/Integration/LiveComponentHydratorTest.php
//! that need no kernel request: the hydrator and the metadata factory are
//! built as the container builds `ux.live_component.component_hydrator`
//! and `ux.live_component.metadata_factory`. The fixture classes (the
//! test's anonymous classes, `Component1`, `ScalarTypes`) are class
//! metadata with a property store.
//!
//! The dehydrated props and checksums are also checked against
//! `tests/data/live_component_hydrator.json` (recorded with
//! `scripts/record.sh live-component-hydrator`).
//!
//! Upstream: symfony/ux-live-component tests/Integration/LiveComponentHydratorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the hydrator shares the metadata factory (Rc), as upstream's services do"
)]

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use php_value::json::decode_assoc;
use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo, PropertyStore};
use php_value::value::new_object;
use php_value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use rstest::{fixture, rstest};
use symfony_property_access::PropertyAccess;
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_type_info::class_table;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::exception::{is_bad_request, is_hydration_exception};
use symfony_ux_live_component::live_component_hydrator::{
    CHECKSUM_SLOT_PROPS_FROM_PARENT, LiveComponentHydrator,
};
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory, register_live_component_class,
};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use twig::runtime::escaper::EscaperRuntime;

/// The secret of the test kernel (`framework.secret`).
const SECRET: &[u8] = b"S3CRET";

/// The component factory, which these tests do not ask.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("the tests build their metadata")
    }
}

/// An object of a fixture class.
struct Instance {
    info: Arc<ClassInfo>,
    store: PropertyStore,
}

impl fmt::Debug for Instance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Instance")
            .field("class", &self.info.name)
            .finish_non_exhaustive()
    }
}

impl PhpObject for Instance {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn methods(&self) -> Vec<String> {
        self.info.methods.iter().map(|m| m.name.clone()).collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        // the fixtures' methods do nothing
        self.methods()
            .iter()
            .any(|method| method.eq_ignore_ascii_case(name))
            .then_some(Ok(Value::Null))
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// A fixture class: its metadata and `#[LiveProp]`s.
struct FixtureClass {
    info: Arc<ClassInfo>,
}

impl FixtureClass {
    /// Declares `class` (for the property info extractor and the metadata
    /// factory).
    fn declare(class: LiveComponentClass) -> Self {
        class_table::declare_class(class.info.clone());
        let info = Arc::new(class.info.clone());
        register_live_component_class(class);
        Self { info }
    }

    /// `new Class()`.
    fn create(&self) -> Object {
        new_object(Instance {
            store: PropertyStore::new(&self.info),
            info: Arc::clone(&self.info),
        })
    }

    /// `$object->name`.
    fn get(object: &Object, name: &str) -> Value {
        object
            .property_store()
            .and_then(|store| store.get(name))
            .unwrap_or_default()
    }
}

/// A public typed property with a default.
fn typed(class: &str, name: &str, ty: &str, default: Value) -> PropertyInfo {
    let mut property = PropertyInfo::new(name).typed(ty).default_value(default);
    class.clone_into(&mut property.class);
    property
}

/// `#[LiveProp(...)]`.
fn live_prop(args: LivePropArgs) -> LiveProp {
    LiveProp::new(args).unwrap()
}

/// `#[LiveProp(writable: true)]`.
fn writable() -> LiveProp {
    live_prop(LivePropArgs {
        writable: Writable::Bool(true),
        ..LivePropArgs::default()
    })
}

/// `#[LiveProp(updateFromParent: true)]`.
fn update_from_parent() -> LiveProp {
    live_prop(LivePropArgs {
        update_from_parent: true,
        ..LivePropArgs::default()
    })
}

/// A live prop of a fixture class: name, type, default and `#[LiveProp]`.
type LivePropSpec<'a> = (&'a str, &'a str, Value, LiveProp);

/// A class with live props.
fn class_with(name: &str, props: Vec<LivePropSpec<'_>>) -> FixtureClass {
    class_with_plain(name, props, Vec::new())
}

/// A class with live props, then properties that are not live props.
fn class_with_plain(
    name: &str,
    props: Vec<LivePropSpec<'_>>,
    plain: Vec<PropertyInfo>,
) -> FixtureClass {
    let mut info = ClassInfo::new(name);
    for (prop, ty, default, _) in &props {
        info.properties.push(typed(name, prop, ty, default.clone()));
    }
    info.properties.extend(plain);
    let mut class = LiveComponentClass::new(info);
    for (prop, _, _, live_prop) in props {
        class = class.live_prop(prop, live_prop);
    }
    FixtureClass::declare(class)
}

/// The services of the test kernel.
struct Services {
    metadata_factory: Rc<LiveComponentMetadataFactory>,
    hydrator: LiveComponentHydrator,
}

impl Services {
    /// `createComponentAttributes($attributes)`.
    fn attributes(attributes: PhpArray) -> ComponentAttributes {
        ComponentAttributes::new(attributes, EscaperRuntime::new(b"UTF-8"))
    }

    /// `new LiveComponentMetadata(new ComponentMetadata(['key' =>
    /// $key]), $metadataFactory->createPropMetadatas($class))`.
    fn live_metadata(&self, key: &str, class: &FixtureClass) -> LiveComponentMetadata {
        LiveComponentMetadata::new(
            ComponentMetadata::new(php_array!["key" => key]),
            self.metadata_factory
                .create_prop_metadatas(&class.info)
                .unwrap(),
        )
    }

    /// `dehydrate($component, $attributes, $metadata)->getProps()`.
    fn dehydrate(
        &self,
        component: &Object,
        attributes: PhpArray,
        metadata: &LiveComponentMetadata,
    ) -> PhpArray {
        self.hydrator
            .dehydrate(component, &Self::attributes(attributes), metadata)
            .unwrap()
            .get_props()
            .clone()
    }
}

#[fixture]
fn services() -> Services {
    let metadata_factory = Rc::new(LiveComponentMetadataFactory::new(
        Box::new(NoComponents),
        Box::new(ReflectionExtractor::default()),
        TypeResolver::create(None),
    ));
    let hydrator = LiveComponentHydrator::new(
        Vec::new(),
        Box::new(PropertyAccess::create_property_accessor()),
        Rc::clone(&metadata_factory),
        None,
        SECRET,
        EscaperRuntime::new(b"UTF-8"),
    )
    .unwrap();
    Services {
        metadata_factory,
        hydrator,
    }
}

/// tests/Fixtures/Component/Component1.php (its live props only matter
/// after the checksum check).
fn component1() -> FixtureClass {
    const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\Component1";
    let mut info = ClassInfo::new(CLASS);
    let mut prop3 = PropertyInfo::new("prop3");
    CLASS.clone_into(&mut prop3.class);
    let mut prop4 = PropertyInfo::new("prop4");
    CLASS.clone_into(&mut prop4.class);
    info.properties.push(prop3);
    info.properties.push(prop4);
    info.methods.push(MethodInfo::new("__invoke"));
    info.methods.push(MethodInfo::new("method1"));
    info.methods.push(MethodInfo::new("method2"));
    FixtureClass::declare(LiveComponentClass::new(info).live_prop("prop3", writable()))
}

/// tests/Fixtures/Component/ScalarTypes.php.
fn scalar_types() -> FixtureClass {
    class_with(
        "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\ScalarTypes",
        vec![
            ("int", "int", Value::Int(1), writable()),
            ("float", "float", Value::Float(1.0), writable()),
            ("bool", "bool", Value::Bool(true), writable()),
            ("nullableInt", "?int", Value::Int(1), writable()),
            ("nullableFloat", "?float", Value::Float(1.0), writable()),
            ("nullableBool", "?bool", Value::Bool(true), writable()),
        ],
    )
}

/// `hydrateComponent($component, $name, $props, $updatedProps)`.
fn hydrate_component(
    services: &Services,
    component: &Object,
    metadata: &LiveComponentMetadata,
    props: PhpArray,
    updated_props: &PhpArray,
) -> Result<ComponentAttributes, Thrown> {
    services
        .hydrator
        .hydrate(component, props, updated_props, metadata, PhpArray::new())
}

#[rstest]
fn testHydrationFailsIfChecksumMissing(services: Services) {
    let class = component1();
    let metadata = services.live_metadata("component1", &class);

    let error = hydrate_component(
        &services,
        &class.create(),
        &metadata,
        PhpArray::new(),
        &PhpArray::new(),
    )
    .unwrap_err();

    assert!(is_bad_request(&error), "{error:?}");
}

#[rstest]
fn testHydrationFailsOnChecksumMismatch(services: Services) {
    let class = component1();
    let metadata = services.live_metadata("component1", &class);

    let error = hydrate_component(
        &services,
        &class.create(),
        &metadata,
        php_array!["@checksum" => "invalid"],
        &PhpArray::new(),
    )
    .unwrap_err();

    assert!(is_bad_request(&error), "{error:?}");
}

#[rstest]
fn testHydrationTakeUpdatedParentPropsIntoAccount(services: Services) {
    let class = class_with(
        "class@anonymous/HydrationTakeUpdatedParentProps",
        vec![
            ("name", "string", Value::from("Ryan"), writable()),
            (
                "shouldUppercase",
                "bool",
                Value::Bool(false),
                update_from_parent(),
            ),
        ],
    );
    let component = class.create();
    let fresh_component = class.create();
    let metadata = services.live_metadata("__testing", &class);
    let dehydrated = services.dehydrate(&component, PhpArray::new(), &metadata);
    let updated_from_parent_data = services.hydrator.add_checksum_to_data(
        php_array!["shouldUppercase" => true],
        "__testing",
        CHECKSUM_SLOT_PROPS_FROM_PARENT,
    );

    services
        .hydrator
        .hydrate(
            &fresh_component,
            dehydrated,
            &PhpArray::new(),
            &metadata,
            updated_from_parent_data,
        )
        .unwrap();

    assert_eq!(
        (
            FixtureClass::get(&fresh_component, "name"),
            FixtureClass::get(&fresh_component, "shouldUppercase"),
        ),
        // keeps original, dehydrated value; updated from parent
        (Value::from("Ryan"), Value::Bool(true))
    );
}

#[rstest]
fn testHydrationWithUpdatesParentPropsAndBadChecksumFails(services: Services) {
    let class = class_with(
        "class@anonymous/HydrationWithUpdatesParentPropsAndBadChecksum",
        vec![("name", "string", Value::from("Ryan"), update_from_parent())],
    );
    let component = class.create();
    let fresh_component = class.create();
    let metadata = services.live_metadata("__testing", &class);
    let dehydrated = services.dehydrate(&component, PhpArray::new(), &metadata);
    let mut updated_from_parent_data = services.hydrator.add_checksum_to_data(
        php_array!["name" => "Kevin"],
        "__testing",
        CHECKSUM_SLOT_PROPS_FROM_PARENT,
    );
    // change the data again: now the checksum is wrong!
    updated_from_parent_data.insert("name", Value::from("Fabien"));

    let error = services
        .hydrator
        .hydrate(
            &fresh_component,
            dehydrated,
            &PhpArray::new(),
            &metadata,
            updated_from_parent_data,
        )
        .unwrap_err();

    assert!(is_bad_request(&error), "{error:?}");
}

/// The class of the checksum replay tests: `#[LiveProp] public int
/// $userId = 1`.
fn user_id_class(name: &str, live_prop: LiveProp) -> FixtureClass {
    class_with(name, vec![("userId", "int", Value::Int(1), live_prop)])
}

#[rstest]
fn testCrossComponentChecksumReplayIsRejected(services: Services) {
    let class = user_id_class(
        "class@anonymous/CrossComponentChecksumReplay",
        live_prop(LivePropArgs::default()),
    );
    let meta_a = services.live_metadata("componentA", &class);
    let meta_b = services.live_metadata("componentB", &class);
    let dehydrated = services.dehydrate(&class.create(), PhpArray::new(), &meta_a);

    let error = services
        .hydrator
        .hydrate(
            &class.create(),
            dehydrated,
            &PhpArray::new(),
            &meta_b,
            PhpArray::new(),
        )
        .unwrap_err();

    assert!(is_hydration_exception(&error), "{error:?}");
    assert_eq!(
        "Invalid checksum sent when updating the live component.",
        error.message.to_string_lossy()
    );
}

#[rstest]
fn testCrossSlotChecksumReplayIsRejected(services: Services) {
    let class = user_id_class(
        "class@anonymous/CrossSlotChecksumReplay",
        update_from_parent(),
    );
    let metadata = services.live_metadata("__testing", &class);
    let valid_props_envelope = services.dehydrate(&class.create(), PhpArray::new(), &metadata);

    let error = services
        .hydrator
        .hydrate(
            &class.create(),
            valid_props_envelope.clone(),
            &PhpArray::new(),
            &metadata,
            valid_props_envelope,
        )
        .unwrap_err();

    assert!(is_hydration_exception(&error), "{error:?}");
    assert_eq!(
        "Invalid checksum for the data sent from the parent component.",
        error.message.to_string_lossy()
    );
}

/// `testCoerce*ValuesForScalarTypes($prop, $value, $expected)`.
fn coerce(services: &Services, prop: &str, value: &str) -> Value {
    let class = scalar_types();
    let metadata = services.live_metadata("scalar_types", &class);
    // mountComponent('scalar_types') adds a dummy live id
    let attributes = php_array!["id" => "in-a-real-scenario-it-would-already-have-one"];
    let dehydrated_props = services.dehydrate(&class.create(), attributes, &metadata);

    let hydrated_component = class.create();
    hydrate_component(
        services,
        &hydrated_component,
        &metadata,
        dehydrated_props,
        &php_array![prop => value],
    )
    .unwrap();

    FixtureClass::get(&hydrated_component, prop)
}

#[rstest]
#[case::int_1("int", "1", Value::Int(1))]
#[case::float_1("float", "1", Value::Float(1.0))]
#[case::float_true("float", "true", Value::Float(0.0))]
#[case::bool_true("bool", "true", Value::Bool(true))]
#[case::bool_1("bool", "1", Value::Bool(true))]
fn testCoerceTruthyValuesForScalarTypes(
    services: Services,
    #[case] prop: &str,
    #[case] value: &str,
    #[case] expected: Value,
) {
    assert_eq!(expected, coerce(&services, prop, value));
}

#[rstest]
#[case::int_empty("int", "", Value::Int(0))]
#[case::int_spaces("int", "   ", Value::Int(0))]
#[case::int_apple("int", "apple", Value::Int(0))]
#[case::float_empty("float", "", Value::Float(0.0))]
#[case::float_spaces("float", "   ", Value::Float(0.0))]
#[case::float_apple("float", "apple", Value::Float(0.0))]
#[case::bool_empty("bool", "", Value::Bool(false))]
#[case::bool_spaces("bool", "   ", Value::Bool(false))]
#[case::bool_false("bool", "false", Value::Bool(false))]
#[case::nullable_int_empty("nullableInt", "", Value::Null)]
#[case::nullable_int_spaces("nullableInt", "   ", Value::Null)]
#[case::nullable_int_apple("nullableInt", "apple", Value::Int(0))]
#[case::nullable_float_empty("nullableFloat", "", Value::Null)]
#[case::nullable_float_spaces("nullableFloat", "   ", Value::Null)]
#[case::nullable_float_apple("nullableFloat", "apple", Value::Float(0.0))]
#[case::nullable_bool_empty("nullableBool", "", Value::Null)]
#[case::fooey_o_booey_todo("nullableBool", "   ", Value::Null)]
fn testCoerceFalseyValuesForScalarTypes(
    services: Services,
    #[case] prop: &str,
    #[case] value: &str,
    #[case] expected: Value,
) {
    assert_eq!(expected, coerce(&services, prop, value));
}

/// The recorded case `name`.
fn recorded(name: &str) -> PhpArray {
    let Value::Array(cases) = decode_assoc(
        include_bytes!("data/live_component_hydrator.json"),
        512,
        false,
    )
    .unwrap() else {
        unreachable!("the recording is an object")
    };
    match cases.get(&name.into()) {
        Some(Value::Array(case)) => case.clone(),
        other => panic!("no recorded case {name}: {other:?}"),
    }
}

/// The recorder's `NestedProps` class.
fn nested_props() -> FixtureClass {
    let data = php_array![
        "z" => 1,
        "a" => php_array!["y" => "\u{e9}/<>&'\"\u{2028}", "b" => 2.5, "c" => Value::Null],
        "list" => php_array![3, 1, 2],
        10 => true,
        2 => "two",
    ];
    class_with_plain(
        "NestedProps",
        vec![
            ("data", "array", Value::Array(data), writable()),
            (
                "name",
                "string",
                Value::from("Ryan"),
                live_prop(LivePropArgs {
                    field_name: Some("renamed".to_owned()),
                    ..LivePropArgs::default()
                }),
            ),
            (
                "count",
                "?int",
                Value::Null,
                live_prop(LivePropArgs::default()),
            ),
        ],
        vec![typed("NestedProps", "notLive", "string", Value::from("x"))],
    )
}

#[rstest]
fn dehydrate_scalar_types_as_php(services: Services) {
    let class = scalar_types();
    let metadata = services.live_metadata("scalar_types", &class);
    let attributes = php_array!["id" => "in-a-real-scenario-it-would-already-have-one"];

    let props = services.dehydrate(&class.create(), attributes, &metadata);

    assert_eq!(recorded("scalar_types"), props);
}

#[rstest]
fn dehydrate_nested_props_as_php(services: Services) {
    let class = nested_props();
    let metadata = services.live_metadata("nested", &class);

    let props = services.dehydrate(&class.create(), PhpArray::new(), &metadata);

    assert_eq!(recorded("nested"), props);
}

#[rstest]
fn add_checksum_to_data_as_php(services: Services) {
    let data = services.hydrator.add_checksum_to_data(
        php_array!["shouldUppercase" => true],
        "__testing",
        CHECKSUM_SLOT_PROPS_FROM_PARENT,
    );

    assert_eq!(recorded("from_parent"), data);
}

#[rstest]
fn hydrate_recorded_nested_props(services: Services) {
    let class = nested_props();
    let metadata = services.live_metadata("nested", &class);
    let component = class.create();

    services
        .hydrator
        .hydrate(
            &component,
            recorded("nested"),
            &PhpArray::new(),
            &metadata,
            PhpArray::new(),
        )
        .unwrap();

    assert_eq!(
        recorded("nested").get(&"data".into()).cloned(),
        Some(FixtureClass::get(&component, "data"))
    );
}
