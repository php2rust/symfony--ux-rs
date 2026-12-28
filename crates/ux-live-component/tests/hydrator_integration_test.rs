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

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use hmac::{Hmac, KeyInit, Mac};
use php_date::object::DateTime;
use php_date::{DateTimeImmutable, DateTimeZone};
use php_value::json::{decode_assoc, encode};
use php_value::object::EnumCase;
use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo};
use php_value::{Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value, base64, php_array};
use rstest::{fixture, rstest};
use sha2::Sha256;
use symfony_property_access::{
    Error as AccessError, PathArg, PropertyAccess, PropertyAccessor, PropertyAccessorInterface,
    PropertyPath, PropertyPathInterface,
};
use symfony_property_info::extractor::ReflectionExtractor;
use symfony_serializer::php::register_static_method;
use symfony_type_info::class_table;
use symfony_type_info::type_resolver::TypeResolver;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::exception::{is_bad_request, is_hydration_exception};
use symfony_ux_live_component::live_component_hydrator::{
    CHECKSUM_SLOT_PROPS, CHECKSUM_SLOT_PROPS_FROM_PARENT, LiveComponentHydrator,
};
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_live_component::metadata::live_component_metadata_factory::{
    ComponentMetadataProvider, LiveComponentMetadataFactory,
};
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use twig::runtime::escaper::EscaperRuntime;

use crate::fixture_enums::{ENUM_NAMESPACE, enum_case, enum_cases};
use crate::live_fixtures::{
    FixtureClass, class_with, class_with_methods, class_with_plain, live_prop, typed,
    update_from_parent, writable,
};
use crate::url_bound_props::{ADDRESS, declare_to_serializer, new_address};

/// The secret of the test kernel (`framework.secret`).
const SECRET: &[u8] = b"S3CRET";

/// The component factory, which these tests do not ask.
struct NoComponents;

impl ComponentMetadataProvider for NoComponents {
    fn metadata_for(&self, _name: &[u8]) -> Result<ComponentMetadata, twig::Error> {
        unreachable!("the tests build their metadata")
    }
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
    services_with(Box::new(PropertyAccess::create_property_accessor()))
}

/// The services, with the hydrator's `$propertyAccessor`.
fn services_with(property_accessor: Box<dyn PropertyAccessorInterface>) -> Services {
    let metadata_factory = Rc::new(LiveComponentMetadataFactory::new(
        Box::new(NoComponents),
        Box::new(ReflectionExtractor::default()),
        TypeResolver::create(None),
        None,
        PhpArray::new(),
    ));
    let hydrator = LiveComponentHydrator::new(
        Vec::new(),
        property_accessor,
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
    let updated_from_parent_data = services
        .hydrator
        .add_checksum_to_data(
            php_array!["shouldUppercase" => true],
            "__testing",
            CHECKSUM_SLOT_PROPS_FROM_PARENT,
            "",
        )
        .unwrap();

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
    let mut updated_from_parent_data = services
        .hydrator
        .add_checksum_to_data(
            php_array!["name" => "Kevin"],
            "__testing",
            CHECKSUM_SLOT_PROPS_FROM_PARENT,
            "",
        )
        .unwrap();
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
    let data = services
        .hydrator
        .add_checksum_to_data(
            php_array!["shouldUppercase" => true],
            "__testing",
            CHECKSUM_SLOT_PROPS_FROM_PARENT,
            "",
        )
        .unwrap();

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

    // the props are hydrated in the form the browser sends them back in:
    // the keys that are array indexes first, in ascending order
    let Some(Value::Array(data)) = recorded("nested").get(&"data".into()).cloned() else {
        panic!("the recorded $data is an array");
    };
    let mut expected = php_array! { 2_i64 => "two", 10_i64 => true };
    for (key, value) in data.iter() {
        if !matches!(key, Key::Int(_)) {
            expected.insert(key.clone(), value.clone());
        }
    }
    let hydrated = FixtureClass::get(&component, "data");
    assert!(Value::Array(expected).identical(&hydrated), "{hydrated:?}");
}

/// A class with a writable `\DateTime $createdAt` with `format`, set to
/// now by its constructor. (`testPassingArrayToWritablePropForHydrationIsNotAllowed`
/// stays pending: its prop has no format, and php-date's
/// `createFromFormat()` does not read the `P` of `DATE_RFC3339`.)
fn created_at_class(name: &str, format: Option<&str>) -> FixtureClass {
    class_with(
        name,
        vec![(
            "createdAt",
            "DateTime",
            DateTime::object(DateTimeImmutable::now()),
            live_prop(LivePropArgs {
                writable: Writable::Bool(true),
                format: format.map(str::to_owned),
                ..LivePropArgs::default()
            }),
        )],
    )
}

#[rstest]
fn testHydrationWithInvalidDate(services: Services) {
    let class = created_at_class("class@anonymous/HydrationWithInvalidDate", Some("Y. m. d."));
    // mountWith()
    let component = class.create();
    let zone = DateTimeZone::new("America/New_York").unwrap();
    let created_at = DateTimeImmutable::new("2023-03-05 9:23", Some(&zone)).unwrap();
    component
        .property_store()
        .unwrap()
        .set("createdAt", DateTime::object(created_at));
    let metadata = services.live_metadata("__testing", &class);

    let dehydrated_props = services.dehydrate(&component, PhpArray::new(), &metadata);

    // assertDehydratesTo()
    assert_eq!(
        Some(&Value::from("2023. 03. 05.")),
        dehydrated_props.get(&Key::from("createdAt"))
    );

    // userUpdatesProps(): hydrates a new component
    let error = hydrate_component(
        &services,
        &class.create(),
        &metadata,
        dehydrated_props,
        &php_array! { "createdAt" => "0" },
    )
    .map(|_| ())
    .expect_err("BadRequestHttpException");
    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException",
        error.class
    );
    assert_eq!(
        "The model path \"createdAt\" was sent invalid date data \"0\" or in an invalid format. Make sure it's a valid date and it matches the expected format \"Y. m. d.\".",
        error.message.to_string_lossy()
    );
}

#[rstest]
fn testPassingArrayToWritablePropForHydrationIsNotAllowed(services: Services) {
    let class = created_at_class(
        "class@anonymous/PassingArrayToWritablePropForHydrationIsNotAllowed",
        None,
    );
    let component = class.create();
    let metadata = services.live_metadata("__testing", &class);

    let dehydrated_props = services.dehydrate(&component, PhpArray::new(), &metadata);

    let updated_props = php_array! { "createdAt" => php_array! { "year" => 2023, "month" => 2 } };
    let error = hydrate_component(
        &services,
        &component,
        &metadata,
        dehydrated_props,
        &updated_props,
    )
    .map(|_| ())
    .expect_err("BadRequestHttpException");
    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException",
        error.class
    );
    // expectExceptionMessageMatches()
    assert!(
        error
            .message
            .to_string_lossy()
            .contains("The model path \"createdAt\" was sent an invalid data type \"array\""),
        "{}",
        error.message.to_string_lossy()
    );
}

/// The type of a prop typed with an enum of tests/Fixtures/Enum.
fn enum_type(name: &str, nullable: bool) -> String {
    enum_cases(name);
    format!("{}{ENUM_NAMESPACE}{name}", if nullable { "?" } else { "" })
}

/// `HydrationTest::create($component)->mountWith($props)`, then
/// `->userUpdatesProps($updated)`: the dehydrated props of the mounted
/// component and a new component hydrated from them with the updates.
fn mount_and_update(
    services: &Services,
    class: &FixtureClass,
    mount: Vec<(&str, Value)>,
    updated: &PhpArray,
) -> (PhpArray, Object) {
    let component = class.create();
    for (prop, value) in mount {
        component.property_store().unwrap().set(prop, value);
    }
    let metadata = services.live_metadata("__testing", class);
    let dehydrated_props = services.dehydrate(&component, PhpArray::new(), &metadata);
    let hydrated = class.create();
    hydrate_component(
        services,
        &hydrated,
        &metadata,
        dehydrated_props.clone(),
        updated,
    )
    .unwrap();
    (dehydrated_props, hydrated)
}

/// `$value->value` of an enum case.
fn backing_value(value: &Value) -> Option<Value> {
    match value {
        Value::Object(object) => object
            .downcast_ref::<EnumCase>()
            .and_then(EnumCase::value)
            .cloned(),
        _ => None,
    }
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its `Enum: null
/// remains null` case.
#[rstest]
fn hydration_enum_null_remains_null(services: Services) {
    let class = class_with(
        "class@anonymous/EnumNullRemainsNull",
        vec![
            (
                "int",
                &enum_type("IntEnum", true),
                Value::Null,
                LiveProp::default(),
            ),
            (
                "string",
                &enum_type("StringEnum", true),
                Value::Null,
                LiveProp::default(),
            ),
        ],
    );
    let (dehydrated, object) = mount_and_update(&services, &class, vec![], &PhpArray::new());

    assert_eq!(
        php_array! { "int" => Value::Null, "string" => Value::Null },
        props_only(&dehydrated)
    );
    assert_eq!(Value::Null, FixtureClass::get(&object, "int"));
    assert_eq!(Value::Null, FixtureClass::get(&object, "string"));
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its `Enum:
/// (de)hydrates correctly` case.
#[rstest]
fn hydration_enum_dehydrates_and_hydrates(services: Services) {
    let class = class_with(
        "class@anonymous/EnumDehydratesAndHydrates",
        vec![
            (
                "int",
                &enum_type("IntEnum", true),
                Value::Null,
                LiveProp::default(),
            ),
            (
                "string",
                &enum_type("StringEnum", true),
                Value::Null,
                LiveProp::default(),
            ),
        ],
    );
    let (dehydrated, object) = mount_and_update(
        &services,
        &class,
        vec![
            ("int", enum_case("IntEnum", 0)),
            ("string", enum_case("StringEnum", 1)),
        ],
        &PhpArray::new(),
    );

    assert_eq!(
        php_array! { "int" => 10, "string" => "active" },
        props_only(&dehydrated)
    );
    assert!(FixtureClass::get(&object, "int").identical(&enum_case("IntEnum", 0)));
    assert_eq!(
        Some(Value::Int(10)),
        backing_value(&FixtureClass::get(&object, "int"))
    );
    assert!(FixtureClass::get(&object, "string").identical(&enum_case("StringEnum", 1)));
    assert_eq!(
        Some(Value::from("active")),
        backing_value(&FixtureClass::get(&object, "string"))
    );
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its `Enum:
/// writable enums can be changed` case.
#[rstest]
fn hydration_enum_writable_can_be_changed(services: Services) {
    let class = class_with(
        "class@anonymous/EnumWritableCanBeChanged",
        vec![("int", &enum_type("IntEnum", true), Value::Null, writable())],
    );
    let (_, object) = mount_and_update(
        &services,
        &class,
        vec![("int", enum_case("IntEnum", 0))],
        &php_array! { "int" => 1 },
    );

    assert_eq!(
        Some(Value::Int(1)),
        backing_value(&FixtureClass::get(&object, "int"))
    );
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its `Enum: a
/// non-scalar updated value is ignored gracefully (not a 500)` case.
#[rstest]
fn hydration_enum_non_scalar_update_is_ignored(services: Services) {
    let class = class_with(
        "class@anonymous/EnumNonScalarUpdateIsIgnored",
        vec![(
            "int",
            &enum_type("IntEnum", false),
            enum_case("IntEnum", 0),
            writable(),
        )],
    );
    let (_, object) = mount_and_update(
        &services,
        &class,
        vec![("int", enum_case("IntEnum", 0))],
        &php_array! { "int" => php_array!["not-a-scalar"] },
    );

    assert!(FixtureClass::get(&object, "int").identical(&enum_case("IntEnum", 0)));
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its `Enum:
/// null-like enum values are handled correctly` case.
#[rstest]
fn hydration_enum_null_like_values(services: Services) {
    let class = class_with(
        "class@anonymous/EnumNullLikeValues",
        vec![
            (
                "zeroInt",
                &enum_type("ZeroIntEnum", true),
                Value::Null,
                writable(),
            ),
            (
                "zeroInt2",
                &enum_type("ZeroIntEnum", true),
                Value::Null,
                writable(),
            ),
            (
                "emptyString",
                &enum_type("EmptyStringEnum", true),
                Value::Null,
                writable(),
            ),
        ],
    );
    let (dehydrated, object) = mount_and_update(
        &services,
        &class,
        vec![],
        &php_array! { "zeroInt" => 0, "zeroInt2" => "0", "emptyString" => "" },
    );

    assert_eq!(
        php_array! { "zeroInt" => Value::Null, "zeroInt2" => Value::Null, "emptyString" => Value::Null },
        props_only(&dehydrated)
    );
    assert!(FixtureClass::get(&object, "zeroInt").identical(&enum_case("ZeroIntEnum", 0)));
    assert!(FixtureClass::get(&object, "zeroInt2").identical(&enum_case("ZeroIntEnum", 0)));
    assert!(FixtureClass::get(&object, "emptyString").identical(&enum_case("EmptyStringEnum", 0)));
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its `Enum:
/// nullable enum with invalid value sets to null` case.
#[rstest]
fn hydration_enum_nullable_invalid_value_is_null(services: Services) {
    let class = class_with(
        "class@anonymous/EnumNullableInvalidValueIsNull",
        vec![("int", &enum_type("IntEnum", true), Value::Null, writable())],
    );
    let (dehydrated, object) = mount_and_update(
        &services,
        &class,
        vec![("int", enum_case("IntEnum", 0))],
        &php_array! { "int" => 99999 },
    );

    assert_eq!(php_array! { "int" => 10 }, props_only(&dehydrated));
    assert_eq!(Value::Null, FixtureClass::get(&object, "int"));
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its
/// `invalid_types_enum_with_an_invalid_value` case.
#[rstest]
fn hydration_invalid_types_enum_with_an_invalid_value(services: Services) {
    let class = class_with(
        "class@anonymous/InvalidTypesEnumWithAnInvalidValue",
        vec![
            (
                "nullableInt",
                &enum_type("IntEnum", true),
                Value::Null,
                writable(),
            ),
            (
                "nonNullableInt",
                &enum_type("IntEnum", false),
                Value::Null,
                writable(),
            ),
        ],
    );
    let (dehydrated, object) = mount_and_update(
        &services,
        &class,
        vec![
            ("nullableInt", enum_case("IntEnum", 1)),
            ("nonNullableInt", enum_case("IntEnum", 1)),
        ],
        &php_array! { "nullableInt" => 500, "nonNullableInt" => 500 },
    );

    assert_eq!(
        php_array! { "nullableInt" => 1, "nonNullableInt" => 1 },
        props_only(&dehydrated)
    );
    // nullable int becomes null
    assert_eq!(Value::Null, FixtureClass::get(&object, "nullableInt"));
    // non-nullable change is rejected (1=LOW)
    assert_eq!(
        Some(Value::Int(1)),
        backing_value(&FixtureClass::get(&object, "nonNullableInt"))
    );
}

/// The dehydrated props without `@checksum` (`assertDehydratesTo()`).
fn props_only(dehydrated: &PhpArray) -> PhpArray {
    let mut props = dehydrated.clone();
    props.remove(&Key::from("@checksum"));
    props
}

/// `Symfony\Component\Uid\AbstractUid`.
const ABSTRACT_UID: &str = "Symfony\\Component\\Uid\\AbstractUid";
/// `Symfony\Component\Uid\Uuid`.
const UUID: &str = "Symfony\\Component\\Uid\\Uuid";
/// `Symfony\Component\Uid\UuidV4`.
const UUID_V4: &str = "Symfony\\Component\\Uid\\UuidV4";
/// `Symfony\Component\Uid\Ulid`.
const ULID: &str = "Symfony\\Component\\Uid\\Ulid";

/// A uid object of the test (symfony/uid is not ported): its class and
/// its canonical string (`__toString()`).
#[derive(Debug)]
struct Uid {
    class: &'static str,
    text: String,
}

impl PhpObject for Uid {
    fn class(&self) -> &'static str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == self.class || class == ABSTRACT_UID || (self.class == UUID_V4 && class == UUID)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.text.as_str().into())
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

/// `new $class($text)`.
fn uid(class: &'static str, text: &str) -> Value {
    Value::new_object(Uid {
        class,
        text: text.to_owned(),
    })
}

/// `assertEquals(new $class($text), $value)`.
fn assert_uid(class: &str, text: &str, value: &Value) {
    let Value::Object(object) = value else {
        panic!("not a uid: {value:?}");
    };
    let uid = object.downcast_ref::<Uid>().unwrap();
    assert_eq!((class, text), (uid.class, uid.text.as_str()));
}

/// The first argument of a static method, as a string.
fn string_argument(arguments: &[Value]) -> String {
    match arguments.first() {
        Some(Value::String(text)) => text.to_string_lossy().into_owned(),
        _ => String::new(),
    }
}

/// Declares the uid classes the test uses, and their `fromString()`: the
/// version digit of a RFC 4122 uuid picks its class, as
/// `Uuid::fromString()` does (only version 4 here); a ULID stays a ULID.
fn declare_uid_classes() {
    static DECLARED: OnceLock<()> = OnceLock::new();
    DECLARED.get_or_init(|| {
        let declare = |name: &str, parents: &[&str]| {
            let mut info = ClassInfo::new(name);
            info.parents = parents.iter().map(|p| (*p).to_owned()).collect();
            info.methods.push(MethodInfo::new("fromString"));
            class_table::declare_class(info);
        };
        declare(ABSTRACT_UID, &[]);
        declare(UUID, &[ABSTRACT_UID]);
        declare(UUID_V4, &[UUID, ABSTRACT_UID]);
        declare(ULID, &[ABSTRACT_UID]);
        for class in [UUID, UUID_V4] {
            register_static_method(
                class,
                "fromString",
                Arc::new(|arguments: &[Value]| {
                    let text = string_argument(arguments);
                    match text.as_bytes().get(14) {
                        Some(b'4') => Ok(uid(UUID_V4, &text)),
                        _ => Err(Thrown::new(
                            "InvalidArgumentException",
                            format!("Invalid UUID: \"{text}\"."),
                            0,
                        )),
                    }
                }),
            );
        }
        register_static_method(
            ULID,
            "fromString",
            Arc::new(|arguments: &[Value]| {
                let text = string_argument(arguments);
                Ok(uid(ULID, &text))
            }),
        );
    });
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its `Uuid:
/// (de)hydrates correctly` case.
#[rstest]
fn hydration_uuid_dehydrates_and_hydrates(services: Services) {
    declare_uid_classes();
    let class = class_with(
        "class@anonymous/UuidDehydratesAndHydrates",
        vec![("id", UUID, Value::Null, LiveProp::default())],
    );
    let (dehydrated, object) = mount_and_update(
        &services,
        &class,
        vec![("id", uid(UUID_V4, "ffdb229c-13e6-4bc4-939e-c8e73958104c"))],
        &PhpArray::new(),
    );

    assert_eq!(
        php_array! { "id" => "ffdb229c-13e6-4bc4-939e-c8e73958104c" },
        props_only(&dehydrated)
    );
    assert_uid(
        UUID_V4,
        "ffdb229c-13e6-4bc4-939e-c8e73958104c",
        &FixtureClass::get(&object, "id"),
    );
}

/// `testCanDehydrateAndHydrateComponentWithTestCases`, its `Ulid:
/// (de)hydrates correctly` case.
#[rstest]
fn hydration_ulid_dehydrates_and_hydrates(services: Services) {
    declare_uid_classes();
    let class = class_with(
        "class@anonymous/UlidDehydratesAndHydrates",
        vec![("id", ULID, Value::Null, LiveProp::default())],
    );
    let (dehydrated, object) = mount_and_update(
        &services,
        &class,
        vec![("id", uid(ULID, "01AN4Z07BY79KA1307SR9X4MV3"))],
        &PhpArray::new(),
    );

    assert_eq!(
        php_array! { "id" => "01AN4Z07BY79KA1307SR9X4MV3" },
        props_only(&dehydrated)
    );
    assert_uid(
        ULID,
        "01AN4Z07BY79KA1307SR9X4MV3",
        &FixtureClass::get(&object, "id"),
    );
}

/// The uid branch of `hydrateObjectValue()`: a value that is not a string
/// is a `BadRequestHttpException`, as for a date in
/// `testPassingArrayToWritablePropForHydrationIsNotAllowed`.
#[rstest]
fn hydration_uuid_with_an_array_is_a_bad_request(services: Services) {
    declare_uid_classes();
    let class = class_with(
        "class@anonymous/UuidWithAnArrayIsABadRequest",
        vec![("id", UUID, Value::Null, writable())],
    );
    let component = class.create();
    component
        .property_store()
        .unwrap()
        .set("id", uid(UUID_V4, "ffdb229c-13e6-4bc4-939e-c8e73958104c"));
    let metadata = services.live_metadata("__testing", &class);
    let dehydrated_props = services.dehydrate(&component, PhpArray::new(), &metadata);

    let error = hydrate_component(
        &services,
        &class.create(),
        &metadata,
        dehydrated_props,
        &php_array! { "id" => php_array!["not-a-string"] },
    )
    .map(|_| ())
    .expect_err("BadRequestHttpException");
    assert_eq!(
        (
            "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException",
            "The model path \"id\" was sent an invalid data type \"array\" for a uuid.".to_owned()
        ),
        (
            error.class.as_str(),
            error.message.to_string_lossy().into_owned()
        )
    );
}

const JSON_EXCEPTION: &str = "JsonException";
const HYDRATION_EXCEPTION: &str = "Symfony\\UX\\LiveComponent\\Exception\\HydrationException";

/// The class and the message of a thrown exception.
fn class_and_message(error: &Thrown) -> (&str, String) {
    (
        error.class.as_str(),
        error.message.to_string_lossy().into_owned(),
    )
}

#[rstest]
fn testHydrationResetsTheTimeMissingFromTheDateFormat(services: Services) {
    let class = created_at_class(
        "class@anonymous/HydrationResetsTheTimeMissingFromTheDateFormat",
        Some("Y-m-d"),
    );
    let created_at = DateTimeImmutable::new("2023-03-05 09:23", None).unwrap();

    let (dehydrated, object) = mount_and_update(
        &services,
        &class,
        vec![("createdAt", DateTime::object(created_at))],
        &php_array! { "createdAt" => "2024-04-06" },
    );

    assert_eq!(
        php_array! { "createdAt" => "2023-03-05" },
        props_only(&dehydrated)
    );
    let created_at = FixtureClass::get(&object, "createdAt");
    assert_eq!(
        Value::from("2024-04-06 00:00:00"),
        created_at
            .as_object()
            .unwrap()
            .call_method("format", &[Value::from("Y-m-d H:i:s")])
            .unwrap()
            .unwrap()
    );
}

/// The anonymous `PropertyAccessorInterface` of
/// `testNestedPathIsReadPartByPart`: counts the path elements it reads.
struct CountingPropertyAccessor {
    property_accessor: PropertyAccessor,
    read_elements: Rc<Cell<usize>>,
}

impl PropertyAccessorInterface for CountingPropertyAccessor {
    fn set_value(
        &self,
        object_or_array: &mut Value,
        property_path: PathArg<'_>,
        value: Value,
    ) -> Result<(), AccessError> {
        self.property_accessor
            .set_value(object_or_array, property_path, value)
    }

    fn get_value(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<Value, AccessError> {
        let length = match &property_path {
            PathArg::String(path) => PropertyPath::new(path)?.get_length(),
            PathArg::Path(path) => path.get_length(),
        };
        self.read_elements.set(self.read_elements.get() + length);
        self.property_accessor
            .get_value(object_or_array, property_path)
    }

    fn is_writable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, AccessError> {
        self.property_accessor
            .is_writable(object_or_array, property_path)
    }

    fn is_readable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, AccessError> {
        self.property_accessor
            .is_readable(object_or_array, property_path)
    }
}

#[rstest]
fn testNestedPathIsReadPartByPart() {
    let read_elements = Rc::new(Cell::new(0));
    let services = services_with(Box::new(CountingPropertyAccessor {
        property_accessor: PropertyAccess::create_property_accessor(),
        read_elements: Rc::clone(&read_elements),
    }));
    let class = class_with(
        "class@anonymous/NestedPathIsReadPartByPart",
        vec![(
            "options",
            "array",
            Value::Array(PhpArray::new()),
            writable(),
        )],
    );
    let component = class.create();
    let options = (0..100).fold(PhpArray::new(), |options, _| php_array!["a" => options]);
    let props = services
        .hydrator
        .add_checksum_to_data(
            php_array!["options" => PhpArray::new()],
            "__testing",
            CHECKSUM_SLOT_PROPS,
            "",
        )
        .unwrap();
    let mut updated = php_array!["options" => options];
    updated.insert(format!("options{}", ".a".repeat(100)), Value::from("foo"));

    hydrate_component(
        &services,
        &component,
        &services.live_metadata("__testing", &class),
        props,
        &updated,
    )
    .unwrap();

    assert!(read_elements.get() < 300, "{}", read_elements.get());
    assert_eq!(
        Value::from("foo"),
        PropertyAccess::create_property_accessor()
            .get_value(
                &FixtureClass::get(&component, "options"),
                PathArg::String(&"[a]".repeat(100))
            )
            .unwrap()
    );
}

/// Where `testMalformedPayloadIsRejectedAsBadRequest` puts its value.
#[derive(Clone, Copy)]
enum Slot {
    Props,
    Updated,
    PropsFromParent,
}

#[rstest]
#[case::props_checksum_is_an_array("@checksum", php_array!["foo"], Slot::Props)]
#[case::props_checksum_is_an_integer("@checksum", 1, Slot::Props)]
#[case::props_checksum_is_null("@checksum", Value::Null, Slot::Props)]
#[case::props_from_parent_checksum_is_an_array(
    "@checksum",
    php_array!["foo"],
    Slot::PropsFromParent
)]
#[case::int_enum_updated_with_a_non_numeric_string("level", "abc", Slot::Updated)]
#[case::uuid_updated_with_an_invalid_string("uuid", "zzz", Slot::Updated)]
fn testMalformedPayloadIsRejectedAsBadRequest(
    services: Services,
    #[case] property: &str,
    #[case] value: impl Into<Value>,
    #[case] slot: Slot,
) {
    declare_uid_classes();
    let class = class_with(
        "class@anonymous/MalformedPayloadIsRejectedAsBadRequest",
        vec![
            (
                "level",
                &enum_type("IntEnum", false),
                enum_case("IntEnum", 1),
                writable(),
            ),
            ("uuid", &format!("?{UUID}"), Value::Null, writable()),
        ],
    );
    let metadata = services.live_metadata("__testing", &class);
    let mut props = services
        .hydrator
        .add_checksum_to_data(
            php_array!["level" => 1, "uuid" => Value::Null],
            "__testing",
            CHECKSUM_SLOT_PROPS,
            "",
        )
        .unwrap();
    let mut updated_props = PhpArray::new();
    let mut props_from_parent = PhpArray::new();
    match slot {
        Slot::Props => &mut props,
        Slot::Updated => &mut updated_props,
        Slot::PropsFromParent => &mut props_from_parent,
    }
    .insert(property, value.into());

    let error = services
        .hydrator
        .hydrate(
            &class.create(),
            props,
            &updated_props,
            &metadata,
            props_from_parent,
        )
        .map(|_| ())
        .unwrap_err();

    assert!(is_bad_request(&error), "{error:?}");
}

#[rstest]
fn testChecksumOfDataThatCannotBeEncodedFails(services: Services) {
    let error = services
        .hydrator
        .add_checksum_to_data(
            php_array!["value" => f64::INFINITY],
            "__testing",
            CHECKSUM_SLOT_PROPS,
            "",
        )
        .unwrap_err();

    assert_eq!(JSON_EXCEPTION, error.class);
}

#[rstest]
fn testHydrationFailsWhenPropsCannotBeEncoded(services: Services) {
    let class = class_with(
        "class@anonymous/HydrationFailsWhenPropsCannotBeEncoded",
        vec![("value", "float", Value::Float(1.0), LiveProp::default())],
    );
    // the checksum that every payload got when json_encode() failed on it,
    // as for INF (sent as 1e400)
    let checksum = {
        let mut mac = Hmac::<Sha256>::new_from_slice(SECRET).unwrap();
        mac.update(b"__testing\0props\0");
        base64::encode(&mac.finalize().into_bytes())
    };

    let error = hydrate_component(
        &services,
        &class.create(),
        &services.live_metadata("__testing", &class),
        php_array!["value" => f64::INFINITY, "@checksum" => checksum],
        &PhpArray::new(),
    )
    .map(|_| ())
    .unwrap_err();

    assert_eq!(
        (
            HYDRATION_EXCEPTION,
            "Invalid checksum sent when updating the live component.".to_owned()
        ),
        class_and_message(&error)
    );
}

#[rstest]
fn testPropsFromParentIssuedForAnotherChildAreRejected(services: Services) {
    let class = class_with(
        "class@anonymous/PropsFromParentIssuedForAnotherChild",
        vec![("editable", "bool", Value::Bool(false), update_from_parent())],
    );
    let metadata = services.live_metadata("__testing", &class);
    let props = services.dehydrate(&class.create(), php_array!["id" => "live-1-2"], &metadata);
    let hydrate_from_parent = |child_id: &str| {
        let props_from_parent = services
            .hydrator
            .add_checksum_to_data(
                php_array!["editable" => true],
                "__testing",
                CHECKSUM_SLOT_PROPS_FROM_PARENT,
                child_id,
            )
            .unwrap();
        let component = class.create();
        services
            .hydrator
            .hydrate(
                &component,
                props.clone(),
                &PhpArray::new(),
                &metadata,
                props_from_parent,
            )
            .map(|_| FixtureClass::get(&component, "editable"))
    };

    assert_eq!(Value::Bool(true), hydrate_from_parent("live-1-2").unwrap());
    assert_eq!(
        (
            HYDRATION_EXCEPTION,
            "Invalid checksum for the data sent from the parent component.".to_owned()
        ),
        class_and_message(&hydrate_from_parent("live-1-1").unwrap_err())
    );
}

/// `$prop->withWritable(false)` when `published`, else `$prop`.
fn lock_when(published: bool, arguments: &[Value]) -> Result<Value, Thrown> {
    let prop = arguments
        .first()
        .and_then(Value::as_object)
        .and_then(|object| object.downcast_ref::<LiveProp>())
        .ok_or_else(|| Thrown::new("TypeError", "not a LiveProp", 0))?;
    Ok(Value::new_object(if published {
        prop.with_writable(Writable::Bool(false))
    } else {
        prop.clone()
    }))
}

#[rstest]
fn testModifierSeesTheValueOfItsOwnProp(services: Services) {
    declare_to_serializer();
    let modified = |writable, modifier: &str| {
        live_prop(LivePropArgs {
            writable,
            modifier: Some(modifier.to_owned()),
            ..LivePropArgs::default()
        })
    };
    let published = Value::from("published");
    let status = published.clone();
    let class = class_with_methods(
        "class@anonymous/ModifierSeesTheValueOfItsOwnProp",
        vec![
            (
                "status",
                "string",
                Value::from("draft"),
                modified(Writable::Bool(true), "lockWhenPublished"),
            ),
            (
                "address",
                &format!("?{ADDRESS}"),
                Value::Null,
                modified(
                    Writable::Paths(vec!["city".to_owned()]),
                    "lockAddressWhenPublished",
                ),
            ),
        ],
        &["lockWhenPublished", "lockAddressWhenPublished"],
    )
    .with_body(
        "lockWhenPublished",
        Arc::new(move |store, arguments| {
            lock_when(store.get("status").as_ref() == Some(&status), arguments)
        }),
    )
    .with_body(
        "lockAddressWhenPublished",
        Arc::new(move |store, arguments| {
            let address = store.get("address").and_then(|address| {
                address
                    .as_object()
                    .map(|address| FixtureClass::get(address, "address"))
            });
            lock_when(address.as_ref() == Some(&published), arguments)
        }),
    );
    let component = class.create();
    let address = new_address();
    let store = address.property_store().unwrap();
    store.set("address", Value::from("published"));
    store.set("city", Value::from("Paris"));
    let store = component.property_store().unwrap();
    store.set("status", Value::from("published"));
    store.set("address", Value::Object(address));
    let metadata = services.live_metadata("__testing", &class);
    let props = services.dehydrate(&component, PhpArray::new(), &metadata);

    for (model, value) in [("status", "draft"), ("address.city", "London")] {
        let error = hydrate_component(
            &services,
            &class.create(),
            &metadata,
            props.clone(),
            &php_array![model => value],
        )
        .map(|_| ())
        .unwrap_err();

        let (class, message) = class_and_message(&error);
        assert_eq!(HYDRATION_EXCEPTION, class);
        assert!(
            message.contains(&format!(
                "The model \"{model}\" was sent for update, but it is not writable."
            )),
            "{message}"
        );
    }
}

/// `$changed + $props`.
fn replaced(props: &PhpArray, changed: PhpArray) -> PhpArray {
    let mut replaced = changed;
    for (key, value) in props.iter() {
        if replaced.get(key).is_none() {
            replaced.insert(key.clone(), value.clone());
        }
    }
    replaced
}

#[rstest]
fn testPropsAreHydratedInTheFormTheyAreSigned(services: Services) {
    let class = class_with(
        "class@anonymous/PropsAreHydratedInTheFormTheyAreSigned",
        vec![
            (
                "seats",
                "array",
                Value::Array(php_array![3, 7]),
                LiveProp::default(),
            ),
            (
                "priorities",
                "array",
                Value::Array(php_array![2 => "low", 0 => "high", 1 => "medium"]),
                LiveProp::default(),
            ),
            (
                "steps",
                "array",
                Value::Array(php_array!["review" => 1, "approve" => 2]),
                LiveProp::default(),
            ),
        ],
    );
    let metadata = services.live_metadata("__testing", &class);
    let dehydrated = services.dehydrate(&class.create(), PhpArray::new(), &metadata);
    let json = encode(&Value::Array(dehydrated), 0, 512)
        .unwrap()
        .json
        .unwrap();
    let Value::Array(props) = decode_assoc(json.as_bytes(), 512, false).unwrap() else {
        unreachable!("the props are an array")
    };
    let assert_prop = |component: &Object, prop: &str, expected: PhpArray| {
        let actual = FixtureClass::get(component, prop);
        assert!(Value::Array(expected).identical(&actual), "{actual:?}");
    };
    let hydrate = |props: PhpArray| {
        let component = class.create();
        hydrate_component(&services, &component, &metadata, props, &PhpArray::new())
            .map(|_| component)
    };

    let component = hydrate(props.clone()).unwrap();
    assert_prop(&component, "seats", php_array![3, 7]);
    assert_prop(
        &component,
        "priorities",
        php_array!["high", "medium", "low"],
    );
    assert_prop(
        &component,
        "steps",
        php_array!["review" => 1, "approve" => 2],
    );

    let component = hydrate(replaced(
        &props,
        php_array![
            "seats" => php_array![3, 7.0],
            "priorities" => php_array![1 => "medium", 0 => "high", 2 => "low"],
        ],
    ))
    .unwrap();
    assert_prop(&component, "seats", php_array![3, 7]);
    assert_prop(
        &component,
        "priorities",
        php_array!["high", "medium", "low"],
    );

    let error = hydrate(replaced(
        &props,
        php_array!["steps" => php_array!["approve" => 2, "review" => 1]],
    ))
    .unwrap_err();
    assert_eq!(
        (
            HYDRATION_EXCEPTION,
            "Invalid checksum sent when updating the live component.".to_owned()
        ),
        class_and_message(&error)
    );
}

/// The anonymous `\Stringable` `MergeableInterface` of
/// `testStringableAttributesAreDehydratedAsStrings`.
#[derive(Debug)]
struct Mergeable;

impl PhpObject for Mergeable {
    fn class(&self) -> &'static str {
        "class@anonymous/Mergeable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "Stringable",
            "Twig\\Extra\\Html\\HtmlAttr\\MergeableInterface",
        ]
        .contains(&class)
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some("foo".into())
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

#[rstest]
fn testStringableAttributesAreDehydratedAsStrings(services: Services) {
    let class = class_with(
        "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\ComponentWithAttributes",
        Vec::new(),
    );
    let metadata = services.live_metadata("with_attributes", &class);

    let props = services.dehydrate(
        &class.create(),
        php_array!["class" => Value::new_object(Mergeable)],
        &metadata,
    );

    let expected = php_array!["class" => "foo"];
    assert_eq!(
        Some(&Value::Array(expected.clone())),
        props.get(&Key::from("@attributes"))
    );
    let attributes = hydrate_component(
        &services,
        &class.create(),
        &metadata,
        props,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(expected, attributes.all());
}
