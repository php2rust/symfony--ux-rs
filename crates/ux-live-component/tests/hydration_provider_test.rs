//! Port of `LiveComponentHydratorTest::testCanDehydrateAndHydrateComponentWithTestCases`
//! and `testInvalidTypeHydration`: `executeHydrationTestCase()` with
//! the booted test kernel's metadata factory, hydrator and component
//! factory, Foundry's `Factories` and `ResetDatabase`, and the
//! provider's cases (`HydrationTest`). The anonymous classes of the
//! cases are fixture classes (`live_fixtures`); their method bodies are
//! Rust closures over the object's properties.
//!
//! The enum and uid cases of the provider are in
//! `hydrator_integration_test.rs`.
//!
//! Upstream: symfony/ux-live-component tests/Integration/LiveComponentHydratorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc and method bodies as Arc, as PHP shares them"
)]

use std::rc::Rc;
use std::sync::Arc;

use foundry::persistence::functions::persist;
use foundry::persistence::persistent_object_factory::Attributes;
use php_date::object::DateTime;
use php_date::{DateTimeImmutable, DateTimeZone};
use php_pcre::Pcre;
use php_value::compare::loose_equals;
use php_value::json::{decode_assoc, encode};
use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo};
use php_value::value::same_object;
use php_value::{Key, Object, PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_orm::object::{EntityObject, construct};
use php2rust_doctrine_persistence::php_reflection::{
    ClassInfo as ReflectionClassInfo, register_class,
};
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_framework_bundle::test::test_container::TestContainer;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::dependency_injection::service_objects::{
    hydrator_of, metadata_factory_of,
};
use symfony_ux_live_component::exception::is_bad_request;
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::dependency_injection::service_objects::component_factory_of;
use twig::runtime::escaper::EscaperRuntime;

use crate::foundry::{ENTITY1, FoundryTest, PRODUCT, USER};
use crate::live_fixtures::{Body, FixtureClass, live_prop, writable};
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Integration\\LiveComponentHydratorTest";

/// Whether a thrown exception is the one a case expects
/// (`expectException()`: an instance of the class).
type ExceptionCheck = fn(&Thrown) -> bool;

/// `HydrationTest`: a case of the provider.
pub struct HydrationTest {
    class: FixtureClass,
    input_props: PhpArray,
    expected_dehydrated_props: Option<PhpArray>,
    updated_props: PhpArray,
    changed_original_props: Option<PhpArray>,
    assert_object_after_hydration: Option<Box<dyn Fn(&Object)>>,
    before_hydration: Option<Box<dyn Fn()>>,
    expected_exception: Option<(ExceptionCheck, Option<&'static str>)>,
}

impl HydrationTest {
    /// `HydrationTest::create($component)`.
    fn create(class: FixtureClass) -> Self {
        Self {
            class,
            input_props: PhpArray::new(),
            expected_dehydrated_props: None,
            updated_props: PhpArray::new(),
            changed_original_props: None,
            assert_object_after_hydration: None,
            before_hydration: None,
            expected_exception: None,
        }
    }

    /// `mountWith($props)`.
    fn mount_with(mut self, props: PhpArray) -> Self {
        self.input_props = props;
        self
    }

    /// `assertDehydratesTo($props)`.
    fn assert_dehydrates_to(mut self, props: PhpArray) -> Self {
        self.expected_dehydrated_props = Some(props);
        self
    }

    /// `userUpdatesProps($props)`.
    fn user_updates_props(mut self, props: PhpArray) -> Self {
        self.updated_props = props;
        self
    }

    /// `userChangesOriginalPropsTo($props)`.
    fn user_changes_original_props_to(mut self, props: PhpArray) -> Self {
        self.changed_original_props = Some(props);
        self
    }

    /// `assertObjectAfterHydration($callable)`.
    fn assert_object_after_hydration(mut self, assert: impl Fn(&Object) + 'static) -> Self {
        self.assert_object_after_hydration = Some(Box::new(assert));
        self
    }

    /// `beforeHydration($callable)`.
    #[expect(dead_code, reason = "for the Doctrine cases")]
    fn before_hydration(mut self, before: impl Fn() + 'static) -> Self {
        self.before_hydration = Some(Box::new(before));
        self
    }

    /// `expectsExceptionDuringHydration($class, $message)`.
    fn expects_exception_during_hydration(
        mut self,
        class: ExceptionCheck,
        message: Option<&'static str>,
    ) -> Self {
        self.expected_exception = Some((class, message));
        self
    }
}

/// `expectException(\Exception::class)`: any exception.
const fn any_exception(_: &Thrown) -> bool {
    true
}

/// `$container->get($id)`.
fn service(case: &KernelTestCase<Hooks>, id: &str) -> Value {
    let container = case.get_container().expect("container");
    TestContainer::from_value(&container)
        .expect("test container")
        .get(id, InvalidBehavior::Exception)
        .expect("service")
        .expect("service")
}

/// `new ComponentAttributes([], $escaper)`.
fn attributes() -> ComponentAttributes {
    ComponentAttributes::new(PhpArray::new(), EscaperRuntime::new(b"UTF-8"))
}

/// `json_decode(json_encode($props), true)`: what the frontend sends.
fn over_the_wire(props: &PhpArray) -> PhpArray {
    let json = encode(&Value::Array(props.clone()), 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .expect("json_encode");
    match decode_assoc(json.as_bytes(), 512, false).expect("json") {
        Value::Array(array) => array,
        other => panic!("not an array: {other:?}"),
    }
}

/// `executeHydrationTestCase($testFactory)`.
fn execute_hydration_test_case(test_factory: fn() -> HydrationTest) {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(CLASS));
    let foundry = FoundryTest::kernel(CLASS, &case);

    let test = test_factory();

    let metadata_factory =
        metadata_factory_of(&service(&case, "ux.live_component.metadata_factory"))
            .expect("metadata factory");
    let hydrator =
        hydrator_of(&service(&case, "ux.live_component.component_hydrator")).expect("hydrator");
    let component_factory =
        component_factory_of(&service(&case, "ux.twig_component.component_factory"))
            .expect("component factory");

    let info = &test.class.info;
    let mount: PhpArray = if info
        .methods
        .iter()
        .any(|m| m.name.eq_ignore_ascii_case("mount"))
    {
        php_array!["mount"]
    } else {
        PhpArray::new()
    };
    let live_metadata = LiveComponentMetadata::new(
        ComponentMetadata::new(php_array! {
            "key" => "__testing",
            "mount" => mount,
            "service_id" => "__testing_id",
        }),
        metadata_factory
            .create_prop_metadatas(info)
            .expect("createPropMetadatas()"),
    );

    let original_component_with_data = test.class.create();
    let component_after_hydration = test.class.create();
    let hydrated_component2 = test.class.create();

    component_factory
        .mount_from_object(
            original_component_with_data.clone(),
            test.input_props.clone(),
            live_metadata.get_component_metadata(),
        )
        .expect("mountFromObject()");

    let dehydrated_props = hydrator
        .dehydrate(&original_component_with_data, &attributes(), &live_metadata)
        .expect("dehydrate()")
        .get_props()
        .clone();

    assert!(dehydrated_props.get(&Key::from("@attributes")).is_none());

    if let Some(mut expected) = test.expected_dehydrated_props.clone() {
        let checksum = dehydrated_props
            .get(&Key::from("@checksum"))
            .cloned()
            .unwrap_or_default();
        expected.insert(Key::from("@checksum"), checksum);
        assert!(
            loose_equals(
                &Value::Array(expected.clone()),
                &Value::Array(dehydrated_props.clone())
            ),
            "Dehydrated props do not match expected.\n{expected:?}\n{dehydrated_props:?}"
        );
    }

    if let Some(before) = &test.before_hydration {
        before();
    }

    let original_props_to_send = over_the_wire(
        test.changed_original_props
            .as_ref()
            .unwrap_or(&dehydrated_props),
    );

    let hydrated = hydrator.hydrate(
        &component_after_hydration,
        original_props_to_send,
        &test.updated_props,
        &live_metadata,
        PhpArray::new(),
    );

    if let Some((is_expected, message)) = test.expected_exception {
        let thrown = hydrated.expect_err("an exception during hydration");
        assert!(is_expected(&thrown), "unexpected exception {thrown:?}");
        if let Some(pattern) = message {
            assert!(
                Pcre::new(pattern.as_bytes())
                    .expect("pattern")
                    .is_match(thrown.message.as_bytes())
                    .expect("match"),
                "{:?} does not match {pattern}",
                thrown.message
            );
        }
        drop(foundry);
        case.tear_down().expect("tearDown()");
        return;
    }
    hydrated.expect("hydrate()");

    if let Some(assert) = &test.assert_object_after_hydration {
        assert(&component_after_hydration);
    }

    let dehydrated_props2 = hydrator
        .dehydrate(&component_after_hydration, &attributes(), &live_metadata)
        .expect("dehydrate()")
        .get_props()
        .clone();
    hydrator
        .hydrate(
            &hydrated_component2,
            dehydrated_props2,
            &PhpArray::new(),
            &live_metadata,
            PhpArray::new(),
        )
        .expect("hydrate()");
    assert!(
        loose_equals(
            &Value::Object(Arc::clone(&component_after_hydration)),
            &Value::Object(Arc::clone(&hydrated_component2))
        ),
        "After another round of (de)hydration, things still match\n{:?}\n{:?}",
        component_after_hydration.properties(),
        hydrated_component2.properties()
    );

    drop(foundry);
    case.tear_down().expect("tearDown()");
}

/// A prop of an anonymous class: name, type, default (`None`: not
/// initialized) and `#[LiveProp]` (`None`: not a live prop).
type Prop<'a> = (&'a str, &'a str, Option<Value>, Option<LiveProp>);

/// An anonymous class of a case, with its methods.
fn anonymous(name: &str, props: Vec<Prop<'_>>, methods: Vec<(&str, Body)>) -> FixtureClass {
    let class_name = format!("class@anonymous/{name}");
    // `(new \ReflectionClass($component))->isAnonymous()` for Doctrine.
    register_class(ReflectionClassInfo::anonymous(class_name.clone()));
    let mut info = ClassInfo::new(&class_name);
    for (prop, ty, default, _) in &props {
        let mut property = PropertyInfo::new(prop).typed(ty);
        if let Some(default) = default {
            property = property.default_value(default.clone());
        }
        class_name.clone_into(&mut property.class);
        info.properties.push(property);
    }
    for (method, _) in &methods {
        info.methods.push(MethodInfo::new(method));
    }
    let mut class = LiveComponentClass::new(info);
    for (prop, _, _, live_prop) in props {
        if let Some(live_prop) = live_prop {
            class = class.live_prop(prop, live_prop);
        }
    }
    methods
        .into_iter()
        .fold(FixtureClass::declare(class), |class, (method, body)| {
            class.with_body(method, body)
        })
}

/// `#[LiveProp]`.
fn read_only() -> LiveProp {
    LiveProp::default()
}

/// `#[LiveProp(writable: true, onUpdated: $on_updated)]`.
fn writable_on_updated(on_updated: Value) -> LiveProp {
    live_prop(LivePropArgs {
        writable: Writable::Bool(true),
        on_updated,
        ..LivePropArgs::default()
    })
}

/// `self::assertSame($expected, $actual)`.
fn assert_same(expected: &Value, actual: &Value) {
    assert!(expected.identical(actual), "{expected:?} !== {actual:?}");
}

fn on_updated_exception_if_method_not_exists() -> HydrationTest {
    HydrationTest::create(anonymous(
        "OnUpdatedMethodNotExists",
        vec![(
            "firstName",
            "string",
            None,
            Some(writable_on_updated(Value::from("onFirstNameUpdated"))),
        )],
        Vec::new(),
    ))
    .mount_with(php_array! { "firstName" => "Ryan" })
    .user_updates_props(php_array! { "firstName" => "Victor" })
    .expects_exception_during_hydration(
        any_exception,
        Some(
            "/onFirstNameUpdated\\(\\)\" specified as LiveProp \"onUpdated\" hook does not exist/",
        ),
    )
}

fn on_updated_with_scalar_value() -> HydrationTest {
    let on_first_name_updated: Body = Arc::new(|store, arguments| {
        if store
            .get("firstName")
            .is_some_and(|name| name == Value::from("Victor"))
        {
            let old_value = arguments.first().cloned().unwrap_or_default();
            let old_value = old_value.to_php_string().unwrap_or_default();
            store.set(
                "firstName",
                Value::from(format!("Revert to {}", old_value.to_string_lossy())),
            );
        }
        Ok(Value::Null)
    });
    HydrationTest::create(anonymous(
        "OnUpdatedWithScalarValue",
        vec![(
            "firstName",
            "string",
            None,
            Some(writable_on_updated(Value::from("onFirstNameUpdated"))),
        )],
        vec![("onFirstNameUpdated", on_first_name_updated)],
    ))
    .mount_with(php_array! { "firstName" => "Ryan" })
    .user_updates_props(php_array! { "firstName" => "Victor" })
    .assert_object_after_hydration(|object| {
        assert_same(
            &Value::from("Revert to Ryan"),
            &FixtureClass::get(object, "firstName"),
        );
    })
}

fn string_dehydrates_correctly() -> HydrationTest {
    HydrationTest::create(anonymous(
        "StringDehydratesCorrectly",
        vec![("firstName", "string", None, Some(read_only()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "firstName" => "Ryan" })
    .assert_dehydrates_to(php_array! { "firstName" => "Ryan" })
    .assert_object_after_hydration(|object| {
        assert_same(
            &Value::from("Ryan"),
            &FixtureClass::get(object, "firstName"),
        );
    })
}

fn string_changing_non_writable_causes_checksum_fail() -> HydrationTest {
    HydrationTest::create(anonymous(
        "StringChangingNonWritable",
        vec![("firstName", "string", None, Some(read_only()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "firstName" => "Ryan" })
    .assert_dehydrates_to(php_array! { "firstName" => "Ryan" })
    .user_changes_original_props_to(php_array! { "firstName" => "Kevin" })
    .expects_exception_during_hydration(is_bad_request, Some("/checksum/i"))
}

fn string_changing_writable_field_works() -> HydrationTest {
    HydrationTest::create(anonymous(
        "StringChangingWritable",
        vec![("firstName", "string", None, Some(writable()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "firstName" => "Ryan" })
    .assert_dehydrates_to(php_array! { "firstName" => "Ryan" })
    .user_updates_props(php_array! { "firstName" => "Kevin" })
    .assert_object_after_hydration(|object| {
        assert_same(
            &Value::from("Kevin"),
            &FixtureClass::get(object, "firstName"),
        );
    })
}

fn float_precision_change_to_the_frontend_works_ok() -> HydrationTest {
    HydrationTest::create(anonymous(
        "FloatPrecision",
        vec![("price", "float", None, Some(writable()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "price" => 123.00 })
    .assert_dehydrates_to(php_array! { "price" => 123.00 })
    .assert_object_after_hydration(|object| {
        assert_same(&Value::Float(123.00), &FixtureClass::get(object, "price"));
    })
}

/// `$date->format('U')`.
fn timestamp(value: &Value) -> Value {
    let Value::Object(object) = value else {
        panic!("not a date: {value:?}");
    };
    object
        .call_method("format", &[Value::from("U")])
        .expect("format()")
        .expect("format()")
}

fn date_time_dehydrates_correctly() -> HydrationTest {
    let zone = DateTimeZone::new("America/New_York").expect("zone");
    let date =
        DateTime::object(DateTimeImmutable::new("2023-03-05 9:23", Some(&zone)).expect("date"));
    let expected = timestamp(&date);
    HydrationTest::create(anonymous(
        "DateTimeDehydratesCorrectly",
        vec![("createdAt", "\\DateTime", None, Some(read_only()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "createdAt" => date })
    .assert_dehydrates_to(php_array! { "createdAt" => "2023-03-05T09:23:00-05:00" })
    .assert_object_after_hydration(move |object| {
        assert_same(
            &expected,
            &timestamp(&FixtureClass::get(object, "createdAt")),
        );
    })
}

/// An array as a value.
fn arr(array: PhpArray) -> Value {
    Value::Array(array)
}

/// `#[LiveProp(writable: [...$paths])]`.
fn writable_paths(paths: &[&str]) -> LiveProp {
    live_prop(LivePropArgs {
        writable: Writable::Paths(paths.iter().map(|path| (*path).to_owned()).collect()),
        ..LivePropArgs::default()
    })
}

/// An anonymous class with one array live prop (default `[]`).
fn array_class(name: &str, prop: &str, live_prop: LiveProp) -> FixtureClass {
    anonymous(
        name,
        vec![(prop, "array", Some(arr(PhpArray::new())), Some(live_prop))],
        Vec::new(),
    )
}

/// `self::assertSame($expected, $object->$prop)`.
fn assert_prop_same(expected: PhpArray, prop: &'static str) -> impl Fn(&Object) + 'static {
    move |object| assert_same(&arr(expected.clone()), &FixtureClass::get(object, prop))
}

fn index_array_dehydrates_correctly() -> HydrationTest {
    HydrationTest::create(array_class("IndexArray", "foods", read_only()))
        .mount_with(php_array! { "foods" => arr(php_array!["banana", "popcorn"]) })
        .assert_dehydrates_to(php_array! { "foods" => arr(php_array!["banana", "popcorn"]) })
        .assert_object_after_hydration(assert_prop_same(php_array!["banana", "popcorn"], "foods"))
}

fn index_array_writable_allows_all_keys_to_change() -> HydrationTest {
    HydrationTest::create(array_class("IndexArrayWritable", "foods", writable()))
        .mount_with(php_array! { "foods" => arr(php_array!["banana", "popcorn"]) })
        .user_updates_props(php_array! { "foods" => arr(php_array!["apple", "chips"]) })
        .assert_object_after_hydration(assert_prop_same(php_array!["apple", "chips"], "foods"))
}

/// The show, character and quote of the associative array cases.
fn bluth(quote: bool) -> PhpArray {
    let mut options = php_array! {
        "show" => "Arrested development",
        "character" => "Michael Bluth",
    };
    if quote {
        options.insert(Key::from("quote"), Value::from("I've made a huge mistake"));
    }
    options
}

fn associative_array_dehydrates_correctly() -> HydrationTest {
    HydrationTest::create(array_class("AssociativeArray", "options", read_only()))
        .mount_with(php_array! { "options" => arr(bluth(true)) })
        .assert_dehydrates_to(php_array! { "options" => arr(bluth(true)) })
        .assert_object_after_hydration(assert_prop_same(bluth(true), "options"))
}

fn associative_array_fully_writable_allows_anything_to_change() -> HydrationTest {
    let simpsons = php_array! { "show" => "Simpsons", "quote" => "I didn't do it" };
    HydrationTest::create(array_class(
        "AssociativeArrayWritable",
        "options",
        writable(),
    ))
    .mount_with(php_array! { "options" => arr(bluth(false)) })
    .assert_dehydrates_to(php_array! { "options" => arr(bluth(false)) })
    .user_updates_props(php_array! { "options" => arr(simpsons.clone()) })
    .assert_object_after_hydration(assert_prop_same(simpsons, "options"))
}

fn associative_array_fully_writable_allows_partial_changes() -> HydrationTest {
    HydrationTest::create(array_class(
        "AssociativeArrayPartial",
        "options",
        writable(),
    ))
    .mount_with(php_array! { "options" => arr(bluth(false)) })
    .user_updates_props(php_array! { "options.character" => "Buster Bluth" })
    .assert_object_after_hydration(assert_prop_same(
        php_array! { "show" => "Arrested development", "character" => "Buster Bluth" },
        "options",
    ))
}

/// A line item of the invoice case.
fn line_item(name: &str, quantity: i64, price: i64) -> Value {
    arr(php_array! { "name" => name, "quantity" => quantity, "price" => price })
}

fn associative_array_fully_writable_allows_deep_partial_changes() -> HydrationTest {
    let invoice = php_array! {
        "number" => "123",
        "lineItems" => arr(php_array![
            line_item("item1", 4, 100),
            line_item("item2", 2, 200),
            line_item("item3", 1, 1000),
        ]),
    };
    HydrationTest::create(array_class(
        "AssociativeArrayDeepPartial",
        "formData",
        live_prop(LivePropArgs {
            writable: Writable::Bool(true),
            field_name: Some("invoice".to_owned()),
            ..LivePropArgs::default()
        }),
    ))
    .mount_with(php_array! { "formData" => arr(invoice.clone()) })
    .assert_dehydrates_to(php_array! { "invoice" => arr(invoice) })
    .user_updates_props(php_array! {
        "invoice.lineItems.0.quantity" => 5,
        "invoice.lineItems.1.price" => 300,
        "invoice.number" => "456",
        "invoice.lineItems.2" => line_item("item3_updated", 2, 2000),
    })
    .assert_object_after_hydration(assert_prop_same(
        php_array! {
            "number" => "456",
            "lineItems" => arr(php_array![
                line_item("item1", 5, 100),
                line_item("item2", 2, 300),
                line_item("item3_updated", 2, 2000),
            ]),
        },
        "formData",
    ))
}

fn associative_array_writable_paths_allow_those_to_change() -> HydrationTest {
    HydrationTest::create(array_class(
        "AssociativeArrayWritablePaths",
        "options",
        writable_paths(&["character"]),
    ))
    .mount_with(php_array! { "options" => arr(bluth(false)) })
    .assert_dehydrates_to(php_array! {
        "options" => arr(bluth(false)),
        "options.character" => "Michael Bluth",
    })
    .user_updates_props(php_array! { "options.character" => "George Michael Bluth" })
    .assert_object_after_hydration(assert_prop_same(
        php_array! { "show" => "Arrested development", "character" => "George Michael Bluth" },
        "options",
    ))
}

fn associative_array_writable_paths_do_not_allow_other_keys_to_change() -> HydrationTest {
    HydrationTest::create(array_class(
        "AssociativeArrayOtherKeys",
        "options",
        writable_paths(&["character"]),
    ))
    .mount_with(php_array! { "options" => arr(bluth(false)) })
    .assert_dehydrates_to(php_array! {
        "options" => arr(bluth(false)),
        "options.character" => "Michael Bluth",
    })
    .user_changes_original_props_to(php_array! {
        "options" => arr(php_array! { "show" => "Simpsons", "character" => "Michael Bluth" }),
    })
    .expects_exception_during_hydration(is_bad_request, Some("/checksum/i"))
}

/// The `details` of the multiple-level cases.
fn details() -> PhpArray {
    php_array! { "key1" => "bar", "key2" => "baz" }
}

fn associative_array_support_for_multiple_levels_of_writable_path() -> HydrationTest {
    HydrationTest::create(array_class(
        "AssociativeArrayMultipleLevels",
        "stuff",
        writable_paths(&["details.key1"]),
    ))
    .mount_with(php_array! { "stuff" => arr(php_array! { "details" => arr(details()) }) })
    .assert_dehydrates_to(php_array! {
        "stuff" => arr(php_array! { "details" => arr(details()) }),
        "stuff.details.key1" => "bar",
    })
    .user_updates_props(php_array! { "stuff.details.key1" => "changed key1" })
    .assert_object_after_hydration(assert_prop_same(
        php_array! { "details" => arr(php_array! { "key1" => "changed key1", "key2" => "baz" }) },
        "stuff",
    ))
}

fn associative_array_a_writable_path_can_itself_be_an_array() -> HydrationTest {
    HydrationTest::create(array_class(
        "AssociativeArrayWritablePathArray",
        "stuff",
        writable_paths(&["details"]),
    ))
    .mount_with(php_array! { "stuff" => arr(php_array! { "details" => arr(details()) }) })
    .assert_dehydrates_to(php_array! {
        "stuff" => arr(php_array! { "details" => arr(details()) }),
        "stuff.details" => arr(details()),
    })
    .user_updates_props(php_array! {
        "stuff.details" => arr(php_array! { "key1" => "changed key1", "new_key" => "new value" }),
    })
    .assert_object_after_hydration(assert_prop_same(
        php_array! {
            "details" => arr(php_array! { "key1" => "changed key1", "new_key" => "new value" }),
        },
        "stuff",
    ))
}

fn empty_array_dehydrates_correctly() -> HydrationTest {
    HydrationTest::create(array_class("EmptyArray", "foods", read_only()))
        .mount_with(PhpArray::new())
        .assert_dehydrates_to(php_array! { "foods" => arr(PhpArray::new()) })
        .assert_object_after_hydration(assert_prop_same(PhpArray::new(), "foods"))
}

/// `$object->$name` of an entity or a fixture object.
fn prop(value: &Value, name: &str) -> Value {
    let Value::Object(object) = value else {
        panic!("not an object: {value:?}");
    };
    if let Some(entity) = object.downcast_ref::<EntityObject>() {
        return entity.read(name).expect("read").unwrap_or_default();
    }
    object
        .properties()
        .get(&Key::from(name))
        .cloned()
        .unwrap_or_default()
}

/// `$entity->$name = $value`.
fn set_entity_prop(entity: &Value, name: &str, value: Value) {
    let Value::Object(object) = entity else {
        panic!("not an entity: {entity:?}");
    };
    object
        .downcast_ref::<EntityObject>()
        .expect("an entity")
        .assign(name, value)
        .expect("assign");
}

/// `persist($class, $attributes)`.
fn persist_entity(class: &str, attributes: PhpArray) -> Value {
    Value::Object(persist(class, Attributes::Array(attributes)).expect("persist()"))
}

/// The type of a prop of entity class `class`.
fn class_type(class: &str) -> String {
    format!("\\{class}")
}

/// An anonymous class with one entity live prop.
fn entity_class(name: &str, prop: &str, class: &str, live_prop: LiveProp) -> FixtureClass {
    anonymous(
        name,
        vec![(prop, &class_type(class), None, Some(live_prop))],
        Vec::new(),
    )
}

/// `self::assertSame($expected->id, $object->$prop->id)`.
fn assert_same_id(expected: &Value, prop_name: &'static str) -> impl Fn(&Object) + 'static {
    let id = prop(expected, "id");
    move |object| {
        assert_same(&id, &prop(&FixtureClass::get(object, prop_name), "id"));
    }
}

fn on_updated_set_to_an_array() -> HydrationTest {
    let product = persist_entity(PRODUCT, php_array! { "name" => "Chicken" });
    let on_name_updated: Body = Arc::new(|store, arguments| {
        let product = store.get("product").unwrap_or_default();
        if prop(&product, "name") == Value::from("Rabbit") {
            let old_value = arguments.first().cloned().unwrap_or_default();
            let old_value = old_value.to_php_string().unwrap_or_default();
            set_entity_prop(
                &product,
                "name",
                Value::from(format!("Revert to {}", old_value.to_string_lossy())),
            );
        }
        Ok(Value::Null)
    });
    HydrationTest::create(anonymous(
        "OnUpdatedSetToAnArray",
        vec![(
            "product",
            &class_type(PRODUCT),
            None,
            Some(live_prop(LivePropArgs {
                writable: Writable::Paths(vec!["name".to_owned()]),
                on_updated: arr(php_array! { "name" => "onNameUpdated" }),
                ..LivePropArgs::default()
            })),
        )],
        vec![("onNameUpdated", on_name_updated)],
    ))
    .mount_with(php_array! { "product" => product })
    .user_updates_props(php_array! { "product.name" => "Rabbit" })
    .assert_object_after_hydration(|object| {
        assert_same(
            &Value::from("Revert to Chicken"),
            &prop(&FixtureClass::get(object, "product"), "name"),
        );
    })
}

fn on_updated_with_identity() -> HydrationTest {
    let entity_original = persist_entity(ENTITY1, PhpArray::new());
    let entity_next = persist_entity(ENTITY1, PhpArray::new());
    let on_entire_entity_updated: Body = Arc::new(|store, arguments| {
        let entity1 = store.get("entity1").unwrap_or_default();
        let old_value = arguments.first().cloned().unwrap_or_default();
        // Sanity check
        if let (Value::Object(a), Value::Object(b)) = (&entity1, &old_value)
            && same_object(a, b)
        {
            return Err(Thrown::new(
                "Exception",
                "Old value is the same entity?!",
                0,
            ));
        }
        if prop(&entity1, "id").identical(&Value::Int(2)) {
            // Revert the value
            store.set("entity1", old_value);
        }
        Ok(Value::Null)
    });
    HydrationTest::create(anonymous(
        "OnUpdatedWithIdentity",
        vec![(
            "entity1",
            &class_type(ENTITY1),
            None,
            Some(live_prop(LivePropArgs {
                writable: Writable::Paths(vec![LiveProp::IDENTITY.to_owned()]),
                on_updated: arr(php_array! { LiveProp::IDENTITY => "onEntireEntityUpdated" }),
                ..LivePropArgs::default()
            })),
        )],
        vec![("onEntireEntityUpdated", on_entire_entity_updated)],
    ))
    .mount_with(php_array! { "entity1" => entity_original.clone() })
    .user_updates_props(php_array! { "entity1" => prop(&entity_next, "id") })
    .assert_object_after_hydration(assert_same_id(&entity_original, "entity1"))
}

fn persisted_entity_dehydration_works_correctly_to_from_id() -> HydrationTest {
    let entity1 = persist_entity(ENTITY1, PhpArray::new());
    HydrationTest::create(entity_class(
        "PersistedEntity",
        "entity1",
        ENTITY1,
        read_only(),
    ))
    .mount_with(php_array! { "entity1" => entity1.clone() })
    .assert_dehydrates_to(php_array! { "entity1" => prop(&entity1, "id") })
    .assert_object_after_hydration(assert_same_id(&entity1, "entity1"))
}

fn persisted_entity_implementing_an_interface() -> HydrationTest {
    let user = persist_entity(USER, php_array! { "username" => "Fabien" });
    HydrationTest::create(entity_class("PersistedUser", "user", USER, read_only()))
        .mount_with(php_array! { "user" => user.clone() })
        .assert_dehydrates_to(php_array! { "user" => prop(&user, "id") })
        .assert_object_after_hydration(assert_same_id(&user, "user"))
}

fn persisted_entity_writable_can_be_changed_via_id() -> HydrationTest {
    let entity_original = persist_entity(ENTITY1, PhpArray::new());
    let entity_next = persist_entity(ENTITY1, PhpArray::new());
    HydrationTest::create(entity_class(
        "PersistedEntityWritable",
        "entity1",
        ENTITY1,
        writable(),
    ))
    .mount_with(php_array! { "entity1" => entity_original })
    .user_updates_props(php_array! { "entity1" => prop(&entity_next, "id") })
    .assert_object_after_hydration(assert_same_id(&entity_next, "entity1"))
}

fn persisted_entity_writable_via_identity_can_be_changed_via_id() -> HydrationTest {
    let entity_original = persist_entity(ENTITY1, PhpArray::new());
    let entity_next = persist_entity(ENTITY1, PhpArray::new());
    HydrationTest::create(entity_class(
        "PersistedEntityIdentity",
        "entity1",
        ENTITY1,
        writable_paths(&[LiveProp::IDENTITY]),
    ))
    .mount_with(php_array! { "entity1" => entity_original })
    .user_updates_props(php_array! { "entity1" => prop(&entity_next, "id") })
    .assert_object_after_hydration(assert_same_id(&entity_next, "entity1"))
}

fn persisted_entity_non_writable_identity_but_with_writable_paths() -> HydrationTest {
    let product = persist_entity(PRODUCT, php_array! { "name" => "Rubber Chicken" });
    let id = prop(&product, "id");
    HydrationTest::create(entity_class(
        "PersistedEntityWritablePaths",
        "product",
        PRODUCT,
        writable_paths(&["name"]),
    ))
    .mount_with(php_array! { "product" => product.clone() })
    .assert_dehydrates_to(php_array! {
        "product" => id.clone(),
        "product.name" => prop(&product, "name"),
    })
    .user_updates_props(php_array! { "product.name" => "real chicken" })
    .assert_object_after_hydration(move |object| {
        let product = FixtureClass::get(object, "product");
        assert_same(&id, &prop(&product, "id"));
        assert_same(&Value::from("real chicken"), &prop(&product, "name"));
    })
}

fn non_persisted_entity_non_writable_dehydrates_correctly() -> HydrationTest {
    let product = Value::Object(construct(PRODUCT, &[]).expect("new ProductFixtureEntity()"));
    // set props: but these will be lost
    set_entity_prop(&product, "name", Value::from("original name"));
    set_entity_prop(&product, "price", Value::Int(333));
    HydrationTest::create(entity_class(
        "NonPersistedEntity",
        "product",
        PRODUCT,
        // make a path writable, just to be tricky
        writable_paths(&["price"]),
    ))
    .mount_with(php_array! { "product" => product })
    .assert_dehydrates_to(php_array! {
        "product" => arr(PhpArray::new()),
        "product.price" => 333,
    })
    .user_updates_props(php_array! { "product.price" => 1000 })
    .assert_object_after_hydration(|object| {
        let product = FixtureClass::get(object, "product");
        assert_same(&Value::Null, &prop(&product, "id"));
        // set value is lost: we simply reinstantiate the entity
        assert_same(&Value::from(""), &prop(&product, "name"));
        // from the writable path sent by the user
        assert_same(&Value::Int(1000), &prop(&product, "price"));
    })
}

#[rstest]
#[case::on_updated_exception_if_method_not_exists(on_updated_exception_if_method_not_exists)]
#[case::on_updated_with_scalar_value(on_updated_with_scalar_value)]
#[case::string_dehydrates_correctly(string_dehydrates_correctly)]
#[case::string_changing_non_writable_causes_checksum_fail(
    string_changing_non_writable_causes_checksum_fail
)]
#[case::string_changing_writable_field_works(string_changing_writable_field_works)]
#[case::float_precision_change_to_the_frontend_works_ok(
    float_precision_change_to_the_frontend_works_ok
)]
#[case::date_time_dehydrates_correctly(date_time_dehydrates_correctly)]
#[case::index_array_dehydrates_correctly(index_array_dehydrates_correctly)]
#[case::index_array_writable_allows_all_keys_to_change(
    index_array_writable_allows_all_keys_to_change
)]
#[case::associative_array_dehydrates_correctly(associative_array_dehydrates_correctly)]
#[case::associative_array_fully_writable_allows_anything_to_change(
    associative_array_fully_writable_allows_anything_to_change
)]
#[case::associative_array_fully_writable_allows_partial_changes(
    associative_array_fully_writable_allows_partial_changes
)]
#[case::associative_array_fully_writable_allows_deep_partial_changes(
    associative_array_fully_writable_allows_deep_partial_changes
)]
#[case::associative_array_writable_paths_allow_those_to_change(
    associative_array_writable_paths_allow_those_to_change
)]
#[case::associative_array_writable_paths_do_not_allow_other_keys_to_change(
    associative_array_writable_paths_do_not_allow_other_keys_to_change
)]
#[case::associative_array_support_for_multiple_levels_of_writable_path(
    associative_array_support_for_multiple_levels_of_writable_path
)]
#[case::associative_array_a_writable_path_can_itself_be_an_array(
    associative_array_a_writable_path_can_itself_be_an_array
)]
#[case::empty_array_dehydrates_correctly(empty_array_dehydrates_correctly)]
#[case::on_updated_set_to_an_array(on_updated_set_to_an_array)]
#[case::on_updated_with_identity(on_updated_with_identity)]
#[case::persisted_entity_dehydration_works_correctly_to_from_id(
    persisted_entity_dehydration_works_correctly_to_from_id
)]
#[case::persisted_entity_implementing_an_interface(persisted_entity_implementing_an_interface)]
#[case::persisted_entity_writable_can_be_changed_via_id(
    persisted_entity_writable_can_be_changed_via_id
)]
#[case::persisted_entity_writable_via_identity_can_be_changed_via_id(
    persisted_entity_writable_via_identity_can_be_changed_via_id
)]
#[case::persisted_entity_non_writable_identity_but_with_writable_paths(
    persisted_entity_non_writable_identity_but_with_writable_paths
)]
#[case::non_persisted_entity_non_writable_dehydrates_correctly(
    non_persisted_entity_non_writable_dehydrates_correctly
)]
fn testCanDehydrateAndHydrateComponentWithTestCases(#[case] test_factory: fn() -> HydrationTest) {
    execute_hydration_test_case(test_factory);
}
