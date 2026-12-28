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
    clippy::significant_drop_tightening,
    reason = "the test keeps the test kernel until the test ends, when PHPUnit's tearDown() runs"
)]
#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc and method bodies as Arc, as PHP shares them"
)]

use std::rc::Rc;
use std::sync::{Arc, MutexGuard};

use foundry::factory::{Attributes, Factory};
use foundry::persistence::functions::{delete, persist};
use php_date::object::DateTime;
use php_date::{DateTimeImmutable, DateTimeZone};
use php_pcre::Pcre;
use php_value::compare::loose_equals;
use php_value::json::{decode_assoc, encode};
use php_value::reflection::{ClassInfo, MethodInfo, PropertyInfo};
use php_value::value::same_object;
use php_value::{Key, Object, PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_orm::object::{EntityObject, construct};
use php2rust_doctrine_persistence::ObjectManager;
use php2rust_doctrine_persistence::php_reflection::{
    ClassInfo as ReflectionClassInfo, register_class,
};
use rstest::rstest;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_doctrine_bridge::form::values::ObjectManagerObject;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_framework_bundle::test::test_container::TestContainer;
use symfony_serializer::php::{self as serializer_php, attribute as serializer_attribute};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_uid::value::UidValue;
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::dependency_injection::service_objects::{
    hydrator_of, metadata_factory_of,
};
use symfony_ux_live_component::exception::{is_bad_request, is_hydration_exception};
use symfony_ux_live_component::live_component_hydrator::{
    CHECKSUM_SLOT_PROPS, LiveComponentHydrator, register_instantiator,
};
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_twig_component::component_attributes::ComponentAttributes;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;
use symfony_ux_twig_component::dependency_injection::service_objects::component_factory_of;
use twig::runtime::escaper::EscaperRuntime;

use crate::fixture_enums::enum_case;
use crate::foundry::{
    CATEGORY, ENTITY1, FoundryTest, PRODUCT, USER, UUID_ID, declare_entity_methods,
    product_fixture_entity_factory,
};
use crate::kernel_components::{class_info, recorded};
use crate::live_fixtures::{Body, FixtureClass, live_prop, writable};
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};
use crate::url_bound_props::{ADDRESS, declare_to_serializer, new_address, new_plain};

const CLASS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Integration\\LiveComponentHydratorTest";

/// Whether a thrown exception is the one a case expects
/// (`expectException()`: an instance of the class).
type ExceptionCheck = fn(&Thrown) -> bool;

/// `assertObjectAfterHydration()`'s callable.
type ObjectAssertion = Box<dyn Fn(&Object)>;

/// `HydrationTest`: a case of the provider.
pub struct HydrationTest {
    class: FixtureClass,
    input_props: PhpArray,
    expected_dehydrated_props: Option<PhpArray>,
    updated_props: PhpArray,
    changed_original_props: Option<PhpArray>,
    assert_object_after_hydration: Option<ObjectAssertion>,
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
#[expect(
    clippy::too_many_lines,
    reason = "upstream's executeHydrationTestCase() is one method"
)]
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
    anonymous_with_docs(name, props, methods, &[])
}

/// An anonymous class of a case, with its methods and the doc comments
/// of its properties.
fn anonymous_with_docs(
    name: &str,
    props: Vec<Prop<'_>>,
    methods: Vec<(&str, Body)>,
    docs: &[(&str, &str)],
) -> FixtureClass {
    let class_name = format!("class@anonymous/{name}");
    // `(new \ReflectionClass($component))->isAnonymous()` for Doctrine.
    register_class(ReflectionClassInfo::anonymous(class_name.clone()));
    component_class(
        &class_name,
        props,
        methods,
        ClassSource {
            property_doc_comments: docs
                .iter()
                .map(|(prop, doc)| ((*prop).to_owned(), (*doc).to_owned()))
                .collect(),
            ..ClassSource::default()
        },
    )
}

/// A component class of a case: its props, methods and source (doc
/// comments, use statements).
fn component_class(
    class_name: &str,
    props: Vec<Prop<'_>>,
    methods: Vec<(&str, Body)>,
    source: ClassSource,
) -> FixtureClass {
    let mut info = ClassInfo::new(class_name);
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
    let class = methods
        .into_iter()
        .fold(FixtureClass::declare(class), |class, (method, body)| {
            class.with_body(method, body)
        });
    if source != ClassSource::default() {
        class_table::declare_with_source(class.info.clone(), ClassKind::Class, source);
    }
    class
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
const fn arr(array: PhpArray) -> Value {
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

fn associative_array_fully_writable_ignores_the_paths_that_go_through_a_scalar() -> HydrationTest {
    let options = |main: &str| {
        php_array! {
            "show" => "Arrested development",
            "characters" => arr(php_array! { "main" => main }),
        }
    };
    HydrationTest::create(array_class(
        "AssociativeArrayThroughScalar",
        "options",
        writable(),
    ))
    .mount_with(php_array! { "options" => arr(options("Michael Bluth")) })
    .user_updates_props(php_array! {
        "options.show.title" => "Simpsons",
        "options.show.title.original" => "Simpsons",
        "options.characters.main" => "Buster Bluth",
    })
    .assert_object_after_hydration(assert_prop_same(options("Buster Bluth"), "options"))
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

fn persisted_entity_writable_is_not_changed_via_a_list_of_ids() -> HydrationTest {
    let entity_original = persist_entity(ENTITY1, PhpArray::new());
    let entity_next = persist_entity(ENTITY1, PhpArray::new());
    let ids = php_array![prop(&entity_next, "id"), prop(&entity_original, "id")];
    HydrationTest::create(entity_class(
        "PersistedEntityListOfIds",
        "entity1",
        ENTITY1,
        writable(),
    ))
    .mount_with(php_array! { "entity1" => entity_original.clone() })
    .user_updates_props(php_array! { "entity1" => arr(php_array! { "id" => arr(ids) }) })
    .assert_object_after_hydration(assert_same_id(&entity_original, "entity1"))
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

const CUSTOMER_DETAILS: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\CustomerDetails";
const HOLDS_ARRAY_OF_DTOS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\HoldsArrayOfDtos";

/// A DTO class of tests/Fixtures/Dto: its typed public properties.
fn dto_class(class: &str, props: &[(&str, &str)]) -> ClassInfo {
    let mut info = ClassInfo::new(class);
    for (name, ty) in props {
        let mut property = PropertyInfo::new(name).typed(ty);
        class.clone_into(&mut property.class);
        info.properties.push(property);
    }
    info
}

/// tests/Fixtures/Dto/CustomerDetails.php.
fn customer_details_class() -> ClassInfo {
    dto_class(
        CUSTOMER_DETAILS,
        &[
            ("firstName", "string"),
            ("lastName", "string"),
            (
                "address",
                "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Address",
            ),
        ],
    )
}

/// tests/Fixtures/Dto/HoldsArrayOfDtos.php.
fn holds_array_of_dtos_class() -> ClassInfo {
    dto_class(HOLDS_ARRAY_OF_DTOS, &[("addresses", "array")])
}

fn new_customer_details() -> Object {
    new_plain(customer_details_class())
}

fn new_holds_array_of_dtos() -> Object {
    new_plain(holds_array_of_dtos_class())
}

/// Declares the DTOs of tests/Fixtures/Dto the cases use: to the class
/// table (with the doc comments), `new $class()` for the hydrator and
/// the serializer.
fn declare_dtos() {
    declare_to_serializer();
    class_table::declare_class(customer_details_class());
    register_instantiator(CUSTOMER_DETAILS, new_customer_details);
    serializer_php::register_class(CUSTOMER_DETAILS, Arc::new(new_customer_details));
    class_table::declare_with_source(
        holds_array_of_dtos_class(),
        ClassKind::Class,
        ClassSource {
            property_doc_comments: vec![(
                "addresses".to_owned(),
                "/**\n     * @var Address[]\n     */".to_owned(),
            )],
            ..ClassSource::default()
        },
    );
    register_instantiator(HOLDS_ARRAY_OF_DTOS, new_holds_array_of_dtos);
    serializer_php::register_class(HOLDS_ARRAY_OF_DTOS, Arc::new(new_holds_array_of_dtos));
}

/// `object($class, $attributes)` (Foundry): `new $class()` with the
/// properties set.
fn object(class: &str, attributes: Vec<(&str, Value)>) -> Value {
    declare_dtos();
    let object = match class {
        ADDRESS => new_address(),
        CUSTOMER_DETAILS => new_customer_details(),
        HOLDS_ARRAY_OF_DTOS => new_holds_array_of_dtos(),
        other => panic!("no DTO {other}"),
    };
    let store = object.property_store().expect("properties");
    for (name, value) in attributes {
        store.set(name, value);
    }
    Value::Object(object)
}

/// `object(Address::class, ['address' => $address, 'city' => $city])`.
fn address(address: &str, city: &str) -> Value {
    object(
        ADDRESS,
        vec![
            ("address", Value::from(address)),
            ("city", Value::from(city)),
        ],
    )
}

/// `self::assertEquals($expected, $actual)`.
fn assert_equals(expected: &Value, actual: &Value) {
    assert!(loose_equals(expected, actual), "{expected:?} != {actual:?}");
}

/// `?Address $address = null`, writable, whose `mount()` sets a new
/// `Address` with '1 rue du Bac', 'Paris'.
fn address_component(name: &str) -> FixtureClass {
    declare_dtos();
    let mount: Body = Arc::new(|store, _| {
        store.set("address", address("1 rue du Bac", "Paris"));
        Ok(Value::Null)
    });
    anonymous(
        name,
        vec![(
            "address",
            &format!("?\\{ADDRESS}"),
            Some(Value::Null),
            Some(writable()),
        )],
        vec![("mount", mount)],
    )
}

fn object_dehydrates_dto_correctly() -> HydrationTest {
    HydrationTest::create(address_component("ObjectDto"))
        .mount_with(PhpArray::new())
        .assert_dehydrates_to(php_array! {
            "address" => arr(php_array! { "address" => "1 rue du Bac", "city" => "Paris" }),
        })
        .user_updates_props(php_array! {
            "address" => arr(php_array! { "address" => "4 rue des lilas", "city" => "Asnieres" }),
        })
        .assert_object_after_hydration(|object| {
            let address = FixtureClass::get(object, "address");
            assert_same(&prop(&address, "address"), &Value::from("4 rue des lilas"));
            assert_same(&prop(&address, "city"), &Value::from("Asnieres"));
        })
}

fn object_an_unknown_property_in_an_updated_object_is_ignored() -> HydrationTest {
    HydrationTest::create(address_component("ObjectUnknownProperty"))
        .mount_with(PhpArray::new())
        // a tampered payload sending an unknown property used to trigger a
        // ReflectionException (500) instead of being ignored
        .user_updates_props(php_array! {
            "address" => arr(php_array! { "address" => "4 rue des lilas", "unknownProperty" => "x" }),
        })
        .assert_object_after_hydration(|object| {
            let address = FixtureClass::get(object, "address");
            assert_same(&Value::from("1 rue du Bac"), &prop(&address, "address"));
            assert_same(&Value::from("Paris"), &prop(&address, "city"));
        })
}

/// The `CustomerDetails` the multidimensional cases mount.
fn customer_details() -> Value {
    object(
        CUSTOMER_DETAILS,
        vec![
            ("lastName", Value::from("Matheo")),
            ("firstName", Value::from("Daninos")),
            ("address", address("1 rue du Bac", "Paris")),
        ],
    )
}

/// The dehydrated `CustomerDetails` with `$street`.
fn customer_details_array(street: &str) -> Value {
    arr(php_array! {
        "lastName" => "Matheo",
        "firstName" => "Daninos",
        "address" => arr(php_array! { "address" => street, "city" => "Paris" }),
    })
}

fn object_dehydrates_correctly_multidimensional_dto() -> HydrationTest {
    declare_dtos();
    let mount: Body = Arc::new(|store, _| {
        store.set("customerDetails", customer_details());
        Ok(Value::Null)
    });
    HydrationTest::create(anonymous(
        "MultidimensionalDto",
        vec![(
            "customerDetails",
            &format!("?\\{CUSTOMER_DETAILS}"),
            Some(Value::Null),
            Some(writable()),
        )],
        vec![("mount", mount)],
    ))
    .mount_with(PhpArray::new())
    .assert_dehydrates_to(
        php_array! { "customerDetails" => customer_details_array("1 rue du Bac") },
    )
    .user_updates_props(php_array! { "customerDetails" => customer_details_array("3 rue du Bac") })
    .assert_object_after_hydration(|object| {
        let address = prop(&FixtureClass::get(object, "customerDetails"), "address");
        assert_same(&prop(&address, "address"), &Value::from("3 rue du Bac"));
        assert_same(&prop(&address, "city"), &Value::from("Paris"));
    })
}

fn object_dehydrates_correctly_array_of_dto() -> HydrationTest {
    declare_dtos();
    let mount: Body = Arc::new(|store, _| {
        let mut collection = match store.get("customerDetailsCollection") {
            Some(Value::Array(array)) => array,
            _ => PhpArray::new(),
        };
        collection
            .push(customer_details())
            .map_err(|e| Thrown::new("Error", e.to_string(), 0))?;
        store.set("customerDetailsCollection", arr(collection));
        Ok(Value::Null)
    });
    HydrationTest::create(anonymous_with_docs(
        "ArrayOfDto",
        vec![(
            "customerDetailsCollection",
            "array",
            Some(arr(PhpArray::new())),
            Some(writable()),
        )],
        vec![("mount", mount)],
        &[(
            "customerDetailsCollection",
            "/**\n                 * @var Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\CustomerDetails[] $customerDetailsCollection\n                 */",
        )],
    ))
    .mount_with(PhpArray::new())
    .assert_dehydrates_to(php_array! {
        "customerDetailsCollection" => arr(php_array![customer_details_array("1 rue du Bac")]),
    })
    .user_updates_props(php_array! {
        "customerDetailsCollection" => arr(php_array![customer_details_array("3 rue du Bac")]),
    })
    .assert_object_after_hydration(|object| {
        let Value::Array(collection) = FixtureClass::get(object, "customerDetailsCollection")
        else {
            panic!("not an array");
        };
        let address = prop(collection.get(&Key::Int(0)).expect("[0]"), "address");
        assert_same(&prop(&address, "address"), &Value::from("3 rue du Bac"));
        assert_same(&prop(&address, "city"), &Value::from("Paris"));
    })
}

fn array_of_dtos_a_null_item_dehydrates_correctly() -> HydrationTest {
    declare_dtos();
    let mount: Body = Arc::new(|store, _| {
        // an item added by LiveCollectionTrait is null until its form
        // entry has been filled in
        store.set(
            "customerDetailsCollection",
            arr(php_array![customer_details(), Value::Null]),
        );
        Ok(Value::Null)
    });
    HydrationTest::create(anonymous_with_docs(
        "ArrayOfDtoNullItem",
        vec![(
            "customerDetailsCollection",
            "array",
            Some(arr(PhpArray::new())),
            Some(read_only()),
        )],
        vec![("mount", mount)],
        &[(
            "customerDetailsCollection",
            "/**\n                 * @var Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\CustomerDetails[] $customerDetailsCollection\n                 */",
        )],
    ))
    .mount_with(PhpArray::new())
    .assert_dehydrates_to(php_array! {
        "customerDetailsCollection" => arr(php_array![
            customer_details_array("1 rue du Bac"),
            Value::Null,
        ]),
    })
    .assert_object_after_hydration(|object| {
        let Value::Array(collection) = FixtureClass::get(object, "customerDetailsCollection")
        else {
            panic!("not an array");
        };
        assert_eq!(2, collection.len());
        assert!(
            collection
                .get(&Key::Int(0))
                .and_then(Value::as_object)
                .is_some_and(|item| item.class() == CUSTOMER_DETAILS)
        );
        assert_eq!(Some(&Value::Null), collection.get(&Key::Int(1)));
    })
}

/// `@var \...\Address[]` on `$addresses`.
const ADDRESSES_DOC: &str = "/**\n                 * @var \\Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Address[]\n                 */";

/// `array $addresses = []` with `#[LiveProp(writable: true,
/// useSerializerForHydration: $serializer)]`.
fn addresses_component(name: &str, serializer: bool) -> FixtureClass {
    declare_dtos();
    anonymous_with_docs(
        name,
        vec![(
            "addresses",
            "array",
            Some(arr(PhpArray::new())),
            Some(live_prop(LivePropArgs {
                writable: Writable::Bool(true),
                use_serializer_for_hydration: serializer,
                ..LivePropArgs::default()
            })),
        )],
        Vec::new(),
        &[("addresses", ADDRESSES_DOC)],
    )
}

/// A dehydrated address; `city_key` is `c` through the serializer.
fn address_array(city_key: &str, street: &str, city: &str) -> Value {
    let mut array = php_array! { "address" => street };
    array.insert(Key::from(city_key), Value::from(city));
    arr(array)
}

fn array_with_dtos_using_serializer_fully_writable_allows_anything_to_change() -> HydrationTest {
    HydrationTest::create(addresses_component("DtosSerializerAnything", true))
        .mount_with(php_array! {
            "addresses" => arr(php_array![
                address("17 Arcadia Road", "London"),
                address("4 Privet Drive", "Little Whinging"),
            ]),
        })
        .assert_dehydrates_to(php_array! {
            "addresses" => arr(php_array![
                address_array("c", "17 Arcadia Road", "London"),
                address_array("c", "4 Privet Drive", "Little Whinging"),
            ]),
        })
        .user_updates_props(php_array! {
            "addresses" => arr(php_array![
                address("124 Conch St.", "Bikini Bottom"),
                address("32 Windsor Gardens", "London"),
            ]),
        })
        .assert_object_after_hydration(|object| {
            assert_equals(
                &arr(php_array![
                    address("124 Conch St.", "Bikini Bottom"),
                    address("32 Windsor Gardens", "London"),
                ]),
                &FixtureClass::get(object, "addresses"),
            );
        })
}

/// The partial-change cases, with or without the serializer.
fn array_with_dtos_partial_changes(name: &str, serializer: bool) -> HydrationTest {
    let city_key = if serializer { "c" } else { "city" };
    HydrationTest::create(addresses_component(name, serializer))
        .mount_with(php_array! {
            "addresses" => arr(php_array![
                address("1600 Pennsylvania Avenue", "Washington DC"),
                address("221 B Baker St", "Birmingham"),
            ]),
        })
        .assert_dehydrates_to(php_array! {
            "addresses" => arr(php_array![
                address_array(city_key, "1600 Pennsylvania Avenue", "Washington DC"),
                address_array(city_key, "221 B Baker St", "Birmingham"),
            ]),
        })
        .user_updates_props(php_array! { "addresses.1.city" => "London" })
        .assert_object_after_hydration(|object| {
            assert_equals(
                &arr(php_array![
                    address("1600 Pennsylvania Avenue", "Washington DC"),
                    address("221 B Baker St", "London"),
                ]),
                &FixtureClass::get(object, "addresses"),
            );
        })
}

fn array_with_dtos_fully_writable_allows_partial_changes() -> HydrationTest {
    array_with_dtos_partial_changes("DtosPartial", false)
}

fn array_with_dtos_using_serializer_fully_writable_allows_partial_changes() -> HydrationTest {
    array_with_dtos_partial_changes("DtosSerializerPartial", true)
}

/// `object(HoldsArrayOfDtos::class, ['addresses' => $addresses])`.
fn holds(addresses: PhpArray) -> Value {
    object(HOLDS_ARRAY_OF_DTOS, vec![("addresses", arr(addresses))])
}

/// The deep partial-change cases, with or without the serializer.
fn array_with_dtos_deep_partial_changes(name: &str, serializer: bool) -> HydrationTest {
    declare_dtos();
    let city_key = if serializer { "c" } else { "city" };
    HydrationTest::create(anonymous_with_docs(
        name,
        vec![(
            "dtos",
            "array",
            Some(arr(PhpArray::new())),
            Some(live_prop(LivePropArgs {
                writable: Writable::Bool(true),
                use_serializer_for_hydration: serializer,
                ..LivePropArgs::default()
            })),
        )],
        Vec::new(),
        &[(
            "dtos",
            "/**\n                 * @var \\Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\HoldsArrayOfDtos[] $dtos\n                 */",
        )],
    ))
    .mount_with(php_array! {
        "dtos" => arr(php_array![
            holds(php_array![
                address("742 Evergreen Terrace", "Boston"),
                address("Apartment 5A, 129 West 81st Street", "New York"),
                address("52 Festive Road", "London"),
            ]),
            holds(php_array![
                address("698 Sycamore Road", "San Pueblo"),
                address("Madison Square Garden", "Chicago"),
            ]),
        ]),
    })
    .assert_dehydrates_to(php_array! {
        "dtos" => arr(php_array![
            arr(php_array! { "addresses" => arr(php_array![
                address_array(city_key, "742 Evergreen Terrace", "Boston"),
                address_array(city_key, "Apartment 5A, 129 West 81st Street", "New York"),
                address_array(city_key, "52 Festive Road", "London"),
            ]) }),
            arr(php_array! { "addresses" => arr(php_array![
                address_array(city_key, "698 Sycamore Road", "San Pueblo"),
                address_array(city_key, "Madison Square Garden", "Chicago"),
            ]) }),
        ]),
    })
    .user_updates_props(php_array! {
        "dtos.0.addresses.0.city" => "Springfield",
        "dtos.1.addresses.1.address" => "1060 West Addison Street",
        "dtos.1.addresses.1" => address("10 Downing Street", "London"),
    })
    .assert_object_after_hydration(|object| {
        assert_equals(
            &arr(php_array![
                holds(php_array![
                    address("742 Evergreen Terrace", "Springfield"),
                    address("Apartment 5A, 129 West 81st Street", "New York"),
                    address("52 Festive Road", "London"),
                ]),
                holds(php_array![
                    address("698 Sycamore Road", "San Pueblo"),
                    address("10 Downing Street", "London"),
                ]),
            ]),
            &FixtureClass::get(object, "dtos"),
        );
    })
}

fn array_with_dtos_fully_writable_allows_deep_partial_changes() -> HydrationTest {
    array_with_dtos_deep_partial_changes("DtosDeepPartial", false)
}

fn array_with_dtos_using_serializer_fully_writable_allows_deep_partial_changes() -> HydrationTest {
    array_with_dtos_deep_partial_changes("DtosSerializerDeepPartial", true)
}

const TEMPERATURE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Temperature";
const MONEY: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Money";
const PARENT_DTO: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\ParentDTO";
const CHILD_DTO: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\ChildDTO";
const BLOG_POST_WITH_SERIALIZATION_CONTEXT: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\BlogPostWithSerializationContext";
const PRODUCT_LINE: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\ProductLine";
const HOLDS_ARRAY_OF_ENTITIES: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\HoldsArrayOfEntities";
const GROUPS: &str = "Symfony\\Component\\Serializer\\Attribute\\Groups";

/// A DTO of tests/Fixtures/Dto as the kernel recorded it, with its
/// promoted constructor; not declared.
fn recorded_dto(class: &str) -> FixtureClass {
    let info = class_info(recorded(class));
    let parameters = info
        .constructor()
        .map_or_else(Vec::new, |constructor| constructor.parameters.clone());
    let construct: Body = Arc::new(move |store, arguments| {
        for (position, parameter) in parameters.iter().enumerate() {
            let value = arguments
                .get(position)
                .cloned()
                .or_else(|| parameter.default.clone())
                .unwrap_or_default();
            store.set(&parameter.name, value);
        }
        Ok(Value::Null)
    });
    FixtureClass::plain(info).with_body("__construct", construct)
}

fn new_product_line() -> Object {
    recorded_dto(PRODUCT_LINE).create()
}

fn new_holds_array_of_entities() -> Object {
    recorded_dto(HOLDS_ARRAY_OF_ENTITIES).create()
}

fn new_temperature() -> Object {
    recorded_dto(TEMPERATURE).create()
}

fn new_money() -> Object {
    recorded_dto(MONEY).create()
}

fn new_parent_dto() -> Object {
    recorded_dto(PARENT_DTO).create()
}

fn new_child_dto() -> Object {
    recorded_dto(CHILD_DTO).create()
}

fn new_blog_post_with_serialization_context() -> Object {
    recorded_dto(BLOG_POST_WITH_SERIALIZATION_CONTEXT).create()
}

/// Declares a recorded DTO with the doc comments of its properties (the
/// recording has none): to the class table, `new $class()` for the
/// hydrator and the serializer.
fn declare_dto(class: &str, docs: &[(&str, &str)], instantiate: fn() -> Object) {
    let info = class_info(recorded(class));
    let promoted_properties = info.constructor().map_or_else(Vec::new, |constructor| {
        constructor
            .parameters
            .iter()
            .map(|parameter| parameter.name.clone())
            .collect()
    });
    class_table::declare_with_source(
        info,
        ClassKind::Class,
        ClassSource {
            property_doc_comments: docs
                .iter()
                .map(|(prop, doc)| ((*prop).to_owned(), (*doc).to_owned()))
                .collect(),
            promoted_properties,
            ..ClassSource::default()
        },
    );
    register_instantiator(class, instantiate);
    serializer_php::register_class(class, Arc::new(instantiate));
}

/// Declares the DTOs of these cases.
fn declare_more_dtos() {
    declare_dto(TEMPERATURE, &[], new_temperature);
    declare_dto(MONEY, &[], new_money);
    declare_dto(
        PARENT_DTO,
        &[
            ("name", "/**\n     * @var string\n     */"),
            ("child", "/**\n     * @var ChildDTO|null\n     */"),
        ],
        new_parent_dto,
    );
    declare_dto(
        CHILD_DTO,
        &[("age", "/**\n     * @var int|null\n     */")],
        new_child_dto,
    );
    declare_dto(
        BLOG_POST_WITH_SERIALIZATION_CONTEXT,
        &[],
        new_blog_post_with_serialization_context,
    );
    let groups = || {
        vec![serializer_attribute::Attribute::new(
            GROUPS,
            php_array! { "groups" => arr(php_array!["the_serialization_group"]) },
        )]
    };
    serializer_attribute::declare(
        BLOG_POST_WITH_SERIALIZATION_CONTEXT,
        serializer_attribute::ClassAttributes {
            class: Vec::new(),
            properties: vec![
                ("title".to_owned(), groups()),
                ("body".to_owned(), groups()),
                ("price".to_owned(), Vec::new()),
            ],
            methods: Vec::new(),
        },
    );
}

/// `new $class(...)`: a declared DTO with `attributes` set.
fn dto(class: &str, attributes: Vec<(&str, Value)>) -> Value {
    declare_more_dtos();
    let object = recorded_dto(class).create();
    let store = object.property_store().expect("properties");
    for (name, value) in attributes {
        store.set(name, value);
    }
    Value::Object(object)
}

/// `new Temperature($degrees, $uom)`.
fn temperature(degrees: i64, uom: &str) -> Value {
    dto(
        TEMPERATURE,
        vec![("degrees", Value::Int(degrees)), ("uom", Value::from(uom))],
    )
}

/// `#[LiveProp(useSerializerForHydration: true)]`.
fn using_serializer() -> LiveProp {
    live_prop(LivePropArgs {
        use_serializer_for_hydration: true,
        ..LivePropArgs::default()
    })
}

/// `/** @var $class[] */ public array $$prop = [];` with `$live_prop`.
fn objects_component(name: &str, prop: &str, class: &str, live_prop: LiveProp) -> FixtureClass {
    anonymous_with_docs(
        name,
        vec![(prop, "array", Some(arr(PhpArray::new())), Some(live_prop))],
        Vec::new(),
        &[(
            prop,
            &format!("/**\n                 * @var \\{class}[]\n                 */"),
        )],
    )
}

/// `self::assertSame($expected, $object->$prop)`: the same objects.
fn assert_same_objects(expected: Vec<Value>, prop: &'static str) -> impl Fn(&Object) + 'static {
    move |object| {
        let Value::Array(actual) = FixtureClass::get(object, prop) else {
            panic!("{prop} is not an array");
        };
        assert_eq!(expected.len(), actual.len());
        for (expected, actual) in expected.iter().zip(actual.values()) {
            assert_same(expected, actual);
        }
    }
}

fn array_with_objects_dehydrates_correctly() -> HydrationTest {
    let prod1 = persist_entity(PRODUCT, php_array! { "name" => "item1" });
    let prod2 = Value::Object(construct(PRODUCT, &[]).expect("new ProductFixtureEntity()"));
    let prod3 = persist_entity(PRODUCT, php_array! { "name" => "item3" });
    let (id1, id3) = (prop(&prod1, "id"), prop(&prod3, "id"));
    HydrationTest::create(component_class(
        "Symfony\\UX\\LiveComponent\\Tests\\Integration\\DummyObjectWithObjects",
        vec![(
            "products",
            "array",
            Some(arr(PhpArray::new())),
            Some(read_only()),
        )],
        Vec::new(),
        ClassSource {
            file_name: Some("tests/Integration/LiveComponentHydratorTest.php".to_owned()),
            uses: vec![("ProductFixtureEntity".to_owned(), PRODUCT.to_owned())],
            property_doc_comments: vec![(
                "products".to_owned(),
                "/**\n     * @var ProductFixtureEntity[]\n     */".to_owned(),
            )],
            ..ClassSource::default()
        },
    ))
    .mount_with(php_array! { "products" => arr(php_array![prod1, prod2, prod3]) })
    .assert_dehydrates_to(php_array! {
        "products" => arr(php_array![id1, arr(PhpArray::new()), id3]),
    })
    .assert_object_after_hydration(|object| {
        let Value::Array(products) = FixtureClass::get(object, "products") else {
            panic!("products is not an array");
        };
        let product = |i: i64| products.get(&Key::Int(i)).cloned().unwrap_or_default();
        assert_same(&Value::from("item1"), &prop(&product(0), "name"));
        // the non-persisted one is simply reinstantiated
        assert!(
            product(1)
                .as_object()
                .is_some_and(|o| o.class().eq_ignore_ascii_case(PRODUCT)),
            "a ProductFixtureEntity"
        );
        assert_same(&Value::Null, &prop(&product(1), "id"));
        assert_same(&Value::from("item3"), &prop(&product(2), "name"));
    })
}

fn array_with_objects_dehydrates_entities_with_a_uuid_identifier() -> HydrationTest {
    declare_entity_methods();
    let entity1 = persist_entity(UUID_ID, PhpArray::new());
    let entity2 = persist_entity(UUID_ID, PhpArray::new());
    let rfc4122 = |entity: &Value| {
        let id = UidValue::of(&prop(entity, "id")).expect("a uid");
        Value::from(id.as_abstract().to_rfc4122())
    };
    HydrationTest::create(objects_component(
        "EntitiesWithAUuid",
        "entities",
        UUID_ID,
        read_only(),
    ))
    .mount_with(php_array! {
        "entities" => arr(php_array![entity1.clone(), entity2.clone()]),
    })
    .assert_dehydrates_to(php_array! {
        "entities" => arr(php_array![rfc4122(&entity1), rfc4122(&entity2)]),
    })
    .assert_object_after_hydration(assert_same_objects(vec![entity1, entity2], "entities"))
}

fn object_dehydrates_nested_objects_with_phpdoc_typehints() -> HydrationTest {
    declare_more_dtos();
    let mount: Body = Arc::new(|store, _| {
        store.set(
            "parent",
            dto(PARENT_DTO, vec![("name", Value::from("Mozart"))]),
        );
        Ok(Value::Null)
    });
    HydrationTest::create(anonymous(
        "NestedObjectsWithPhpdoc",
        vec![(
            "parent",
            &format!("?\\{PARENT_DTO}"),
            Some(Value::Null),
            Some(writable()),
        )],
        vec![("mount", mount)],
    ))
    .mount_with(PhpArray::new())
    .assert_dehydrates_to(php_array! {
        "parent" => arr(php_array! { "name" => "Mozart", "child" => Value::Null }),
    })
    .user_updates_props(php_array! {
        "parent" => arr(php_array! {
            "name" => "Wolfgang",
            "child" => arr(php_array! { "age" => 2 }),
        }),
    })
    .assert_object_after_hydration(|object| {
        let parent = FixtureClass::get(object, "parent");
        assert_same(&prop(&parent, "name"), &Value::from("Wolfgang"));
        assert_same(&prop(&prop(&parent, "child"), "age"), &Value::Int(2));
    })
    .user_updates_props(php_array! {
        "parent" => arr(php_array! { "name" => "Wolfgang", "child" => Value::Null }),
    })
    .assert_object_after_hydration(|object| {
        let parent = FixtureClass::get(object, "parent");
        assert_same(&Value::Null, &prop(&parent, "child"));
    })
}

/// `ProductFixtureEntity[] $products`, fully writable, mounted with a
/// product named 'original name'.
fn products_component(name: &str, updated: fn(Value) -> PhpArray) -> HydrationTest {
    let product = persist_entity(PRODUCT, php_array! { "name" => "original name" });
    let id = Value::String(prop(&product, "id").to_php_string().expect("an id"));
    HydrationTest::create(objects_component(name, "products", PRODUCT, writable()))
        .mount_with(php_array! { "products" => arr(php_array![product]) })
        .user_updates_props(updated(id))
}

fn array_of_entities_fully_writable_allows_changing_the_entities() -> HydrationTest {
    let product1 = persist_entity(PRODUCT, php_array! { "name" => "product1" });
    let product2 = persist_entity(PRODUCT, php_array! { "name" => "product2" });
    let id = |product: &Value| Value::String(prop(product, "id").to_php_string().expect("an id"));
    HydrationTest::create(objects_component(
        "EntitiesFullyWritable",
        "products",
        PRODUCT,
        writable(),
    ))
    .mount_with(php_array! { "products" => arr(php_array![product1.clone()]) })
    .assert_dehydrates_to(php_array! { "products" => arr(php_array![prop(&product1, "id")]) })
    .user_updates_props(php_array! {
        "products" => arr(php_array![id(&product2), id(&product1)]),
    })
    .assert_object_after_hydration(assert_same_objects(vec![product2, product1], "products"))
}

fn array_of_entities_fully_writable_does_not_allow_changing_their_properties() -> HydrationTest {
    products_component("EntitiesProperties", |id| {
        php_array! { "products" => arr(php_array![id]), "products.0.name" => "changed name" }
    })
    .expects_exception_during_hydration(
        is_hydration_exception,
        Some("/The model \"products\\.0\\.name\" was sent for update, but it is not writable/"),
    )
}

fn array_of_entities_fully_writable_does_not_allow_a_nullsafe_index() -> HydrationTest {
    products_component("EntitiesNullsafeIndex", |id| {
        php_array! { "products" => arr(php_array![id]), "products.0?.name" => "changed name" }
    })
    .expects_exception_during_hydration(
        is_hydration_exception,
        Some("/The model \"products\\.0\\?\\.name\" was sent for update, but it is not writable/"),
    )
}

/// `ProductLine[] $lines`, fully writable, mounted with one line.
fn lines_component(name: &str) -> (HydrationTest, Value) {
    declare_dto(PRODUCT_LINE, &[], new_product_line);
    let product = persist_entity(PRODUCT, php_array! { "name" => "original name" });
    let id = prop(&product, "id");
    let line = new_product_line();
    let store = line.property_store().expect("properties");
    store.set("product", product);
    store.set("quantity", Value::Int(1));
    let test = HydrationTest::create(objects_component(name, "lines", PRODUCT_LINE, writable()))
        .mount_with(php_array! { "lines" => arr(php_array![Value::Object(line)]) });
    (test, id)
}

fn array_with_dtos_fully_writable_does_not_allow_a_nullsafe_index() -> HydrationTest {
    let (test, _) = lines_component("DtosNullsafeIndex");
    test.user_updates_props(php_array! { "lines.0?.product.name" => "changed name" })
        .expects_exception_during_hydration(
            is_hydration_exception,
            Some("/The model \"lines\\.0\\?\\.product\\.name\" was sent for update, but it is not writable/"),
        )
}

fn array_with_dtos_fully_writable_does_not_allow_changing_their_entities() -> HydrationTest {
    let (test, id) = lines_component("DtosEntities");
    test.assert_dehydrates_to(php_array! {
        "lines" => arr(php_array![arr(php_array! { "product" => id, "quantity" => 1 })]),
    })
    .user_updates_props(php_array! {
        "lines.0.quantity" => 2,
        "lines.0.product.name" => "changed name",
    })
    .expects_exception_during_hydration(
        is_hydration_exception,
        Some("/The model \"lines\\.0\\.product\\.name\" was sent for update, but it is not writable/"),
    )
}

fn object_using_serializer_using_custom_normalizer() -> HydrationTest {
    let money = dto(
        MONEY,
        vec![
            ("amount", Value::Int(500)),
            ("currency", Value::from("CAD")),
        ],
    );
    HydrationTest::create(anonymous(
        "UsingCustomNormalizer",
        vec![("money", &class_type(MONEY), None, Some(using_serializer()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "money" => money })
    .assert_dehydrates_to(php_array! { "money" => "500|CAD" })
    .assert_object_after_hydration(|object| {
        let money = FixtureClass::get(object, "money");
        assert_same(&Value::Int(500), &prop(&money, "amount"));
        assert_same(&Value::from("CAD"), &prop(&money, "currency"));
    })
}

fn object_using_serializer_dehydrates_to_array() -> HydrationTest {
    HydrationTest::create(anonymous(
        "SerializerDehydratesToArray",
        vec![(
            "temperature",
            &class_type(TEMPERATURE),
            None,
            Some(using_serializer()),
        )],
        Vec::new(),
    ))
    .mount_with(php_array! { "temperature" => temperature(30, "C") })
    .assert_dehydrates_to(php_array! {
        "temperature" => arr(php_array! { "degrees" => 30, "uom" => "C" }),
    })
    .assert_object_after_hydration(|object| {
        let temperature = FixtureClass::get(object, "temperature");
        assert_same(&Value::Int(30), &prop(&temperature, "degrees"));
        assert_same(&Value::from("C"), &prop(&temperature, "uom"));
    })
}

/// `self::assertSame($degrees, $object->temperatures[$i]->degrees)` and
/// the unit.
fn assert_temperature(temperatures: &Value, i: i64, degrees: i64, uom: &str) {
    let Value::Array(temperatures) = temperatures else {
        panic!("temperatures is not an array: {temperatures:?}");
    };
    let temperature = temperatures.get(&Key::Int(i)).cloned().unwrap_or_default();
    assert_same(&Value::Int(degrees), &prop(&temperature, "degrees"));
    assert_same(&Value::from(uom), &prop(&temperature, "uom"));
}

const TEMPERATURES_DOC: &str =
    "/** @var \\Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Temperature[] */";

fn collection_using_serializer_dehydrates_correctly() -> HydrationTest {
    declare_more_dtos();
    HydrationTest::create(anonymous_with_docs(
        "CollectionUsingSerializer",
        vec![
            (
                "temperatures",
                "array",
                Some(arr(PhpArray::new())),
                Some(using_serializer()),
            ),
            (
                "tags",
                "array",
                Some(arr(PhpArray::new())),
                Some(using_serializer()),
            ),
        ],
        Vec::new(),
        &[
            ("temperatures", TEMPERATURES_DOC),
            (
                "tags",
                "/**\n                 * @var string[]\n                 */",
            ),
        ],
    ))
    .mount_with(php_array! {
        "temperatures" => arr(php_array![temperature(10, "C"), temperature(20, "C")]),
        "tags" => arr(php_array!["foo", "bar"]),
    })
    .assert_dehydrates_to(php_array! {
        "temperatures" => arr(php_array![
            arr(php_array! { "degrees" => 10, "uom" => "C" }),
            arr(php_array! { "degrees" => 20, "uom" => "C" }),
        ]),
        "tags" => arr(php_array!["foo", "bar"]),
    })
    .assert_object_after_hydration(|object| {
        let temperatures = FixtureClass::get(object, "temperatures");
        assert_temperature(&temperatures, 0, 10, "C");
        assert_temperature(&temperatures, 1, 20, "C");
        assert_same(
            &arr(php_array!["foo", "bar"]),
            &FixtureClass::get(object, "tags"),
        );
    })
}

fn nullable_collection_using_serializer_dehydrates_correctly() -> HydrationTest {
    declare_more_dtos();
    HydrationTest::create(anonymous_with_docs(
        "NullableCollectionUsingSerializer",
        vec![
            (
                "temperatures",
                "?array",
                Some(arr(PhpArray::new())),
                Some(using_serializer()),
            ),
            ("tags", "?array", Some(Value::Null), Some(using_serializer())),
        ],
        Vec::new(),
        &[
            (
                "temperatures",
                "/** @var \\Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Temperature[]|null */",
            ),
            (
                "tags",
                "/**\n                 * @var string[]|null\n                 */",
            ),
        ],
    ))
    .mount_with(php_array! {
        "temperatures" => arr(php_array![temperature(10, "C")]),
        "tags" => Value::Null,
    })
    .assert_dehydrates_to(php_array! {
        "temperatures" => arr(php_array![arr(php_array! { "degrees" => 10, "uom" => "C" })]),
        "tags" => Value::Null,
    })
    .assert_object_after_hydration(|object| {
        assert_temperature(&FixtureClass::get(object, "temperatures"), 0, 10, "C");
        assert_same(&Value::Null, &FixtureClass::get(object, "tags"));
    })
}

fn updating_non_writable_path_is_rejected() -> HydrationTest {
    let product = Value::Object(construct(PRODUCT, &[]).expect("new ProductFixtureEntity()"));
    set_entity_prop(&product, "name", Value::from("original name"));
    set_entity_prop(&product, "price", Value::Int(333));
    HydrationTest::create(entity_class(
        "NonWritablePathRejected",
        "product",
        PRODUCT,
        writable_paths(&["price"]),
    ))
    .mount_with(php_array! { "product" => product })
    .user_updates_props(php_array! { "product.name" => "will cause an explosion" })
    .expects_exception_during_hydration(
        is_hydration_exception,
        Some(
            "/The model \"product\\.name\" was sent for update, but it is not writable\\. Try adding \"writable\\: \\[\\'name\\'\\]\" to the \\$product property in/",
        ),
    )
}

fn updating_non_writable_property_is_rejected() -> HydrationTest {
    HydrationTest::create(anonymous(
        "NonWritablePropertyRejected",
        vec![("name", "string", None, Some(read_only()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "name" => "Ryan" })
    .user_updates_props(php_array! { "name" => "will cause an explosion" })
    .expects_exception_during_hydration(
        is_hydration_exception,
        Some(
            "/The model \"name\" was sent for update, but it is not writable\\. Try adding \"writable\\: true\" to the \\$name property in/",
        ),
    )
}

/// `#[LiveProp(useSerializerForHydration: $serializer, serializationContext: ['groups' => $group])]`.
fn with_groups(serializer: bool, group: &str) -> LiveProp {
    live_prop(LivePropArgs {
        use_serializer_for_hydration: serializer,
        serialization_context: php_array! { "groups" => group },
        ..LivePropArgs::default()
    })
}

fn context_using_serializer_pass_serialization_context() -> HydrationTest {
    let zone = DateTimeZone::new("America/New_York").expect("zone");
    let created_at =
        DateTime::object(DateTimeImmutable::new("2023-03-05 9:23", Some(&zone)).expect("date"));
    let blog_post = dto(
        BLOG_POST_WITH_SERIALIZATION_CONTEXT,
        vec![
            ("title", Value::from("the_title")),
            ("body", Value::from("the_body")),
            ("price", Value::Int(2500)),
        ],
    );
    HydrationTest::create(anonymous(
        "SerializationContext",
        vec![
            ("name", "string", None, Some(with_groups(false, "foo"))),
            (
                "createdAt",
                "\\DateTimeInterface",
                None,
                Some(with_groups(true, "foo")),
            ),
            (
                "blogPost",
                &class_type(BLOG_POST_WITH_SERIALIZATION_CONTEXT),
                None,
                Some(with_groups(true, "the_serialization_group")),
            ),
        ],
        Vec::new(),
    ))
    .mount_with(php_array! {
        "name" => "Ryan",
        "createdAt" => created_at,
        "blogPost" => blog_post,
    })
    .assert_dehydrates_to(php_array! {
        "name" => "Ryan",
        "createdAt" => "2023-03-05T09:23:00-05:00",
        "blogPost" => arr(php_array! {
            // price is not in the normalization groups
            "title" => "the_title",
            "body" => "the_body",
        }),
    })
    .assert_object_after_hydration(|object| {
        assert_same(&Value::from("Ryan"), &FixtureClass::get(object, "name"));
        let Value::Object(created_at) = FixtureClass::get(object, "createdAt") else {
            panic!("createdAt is not an object");
        };
        assert_same(
            &Value::from("2023-03-05 09:23:00"),
            &created_at
                .call_method("format", &[Value::from("Y-m-d H:i:s")])
                .expect("format()")
                .expect("format()"),
        );
        let blog_post = FixtureClass::get(object, "blogPost");
        assert_same(&Value::from("the_title"), &prop(&blog_post, "title"));
        assert_same(&Value::from("the_body"), &prop(&blog_post, "body"));
        // price wasn't even sent, so it's null
        assert_same(&Value::Int(0), &prop(&blog_post, "price"));
    })
}

/// `new \DateTime($date, new \DateTimeZone($zone))`.
fn date_time(date: &str, zone: &str) -> Value {
    let zone = DateTimeZone::new(zone).expect("zone");
    DateTime::object(DateTimeImmutable::new(date, Some(&zone)).expect("date"))
}

/// `$date->format($format)`.
fn format(date: &Value, format: &str) -> Value {
    let Value::Object(object) = date else {
        panic!("not a date: {date:?}");
    };
    object
        .call_method("format", &[Value::from(format)])
        .expect("format()")
        .expect("format()")
}

/// A component with `#[LiveProp(writable: true)] public $ty $createdAt`.
fn created_at_component(name: &str, ty: &str, live_prop: LiveProp) -> FixtureClass {
    anonymous(
        name,
        vec![("createdAt", ty, None, Some(live_prop))],
        Vec::new(),
    )
}

/// `self::assertSame($expected, $object->createdAt->format(\DateTimeInterface::RFC3339))`.
fn assert_created_at_rfc3339(expected: &'static str) -> impl Fn(&Object) + 'static {
    move |object| {
        assert_same(
            &Value::from(expected),
            &format(&FixtureClass::get(object, "createdAt"), "Y-m-d\\TH:i:sP"),
        );
    }
}

fn format_less_date_prop_accepts_rfc3339_round_trip() -> HydrationTest {
    HydrationTest::create(created_at_component(
        "FormatLessRfc3339",
        "\\DateTime",
        writable(),
    ))
    .mount_with(php_array! { "createdAt" => date_time("2024-04-05 10:00:00", "UTC") })
    .assert_dehydrates_to(php_array! { "createdAt" => "2024-04-05T10:00:00+00:00" })
    .user_updates_props(php_array! { "createdAt" => "2025-06-15T14:30:00+00:00" })
    .assert_object_after_hydration(assert_created_at_rfc3339("2025-06-15T14:30:00+00:00"))
}

fn format_less_date_rejects(name: &str, input: &str) -> HydrationTest {
    HydrationTest::create(created_at_component(name, "\\DateTime", writable()))
        .mount_with(php_array! { "createdAt" => date_time("2024-04-05 10:00:00", "UTC") })
        .user_updates_props(php_array! { "createdAt" => input })
        .expects_exception_during_hydration(is_bad_request, Some("/invalid date data/i"))
}

fn format_less_date_prop_rejects_permissive_relative_date_input() -> HydrationTest {
    format_less_date_rejects("FormatLessRejectsRelative", "+10 years")
}

fn format_less_date_prop_rejects_tomorrow_relative_keyword() -> HydrationTest {
    format_less_date_rejects("FormatLessRejectsTomorrow", "tomorrow")
}

fn format_less_date_prop_rejects_overflown_day() -> HydrationTest {
    format_less_date_rejects("FormatLessRejectsOverflownDay", "2026-02-31T12:00:00+00:00")
}

fn format_less_date_prop_rejects_overflown_time() -> HydrationTest {
    format_less_date_rejects(
        "FormatLessRejectsOverflownTime",
        "2026-01-01T25:61:00+00:00",
    )
}

fn date_prop_with_custom_format_rejects_overflown_day() -> HydrationTest {
    HydrationTest::create(created_at_component(
        "CustomFormatRejectsOverflownDay",
        "\\DateTime",
        live_prop(LivePropArgs {
            writable: Writable::Bool(true),
            format: Some("Y-m-d".to_owned()),
            ..LivePropArgs::default()
        }),
    ))
    .mount_with(php_array! { "createdAt" => date_time("2024-04-05 10:00:00", "UTC") })
    .user_updates_props(php_array! { "createdAt" => "2026-02-31" })
    .expects_exception_during_hydration(is_bad_request, Some("/invalid date data/i"))
}

fn format_less_date_time_immutable_prop_accepts_rfc3339_round_trip() -> HydrationTest {
    let zone = DateTimeZone::new("UTC").expect("zone");
    let date = Value::new_object(
        DateTimeImmutable::new("2024-04-05 10:00:00", Some(&zone)).expect("date"),
    );
    HydrationTest::create(created_at_component(
        "FormatLessImmutableRfc3339",
        "\\DateTimeImmutable",
        writable(),
    ))
    .mount_with(php_array! { "createdAt" => date })
    .assert_dehydrates_to(php_array! { "createdAt" => "2024-04-05T10:00:00+00:00" })
    .user_updates_props(php_array! { "createdAt" => "2025-06-15T14:30:00+00:00" })
    .assert_object_after_hydration(|object| {
        let created_at = FixtureClass::get(object, "createdAt");
        assert!(
            created_at
                .as_object()
                .is_some_and(|o| o.class() == "DateTimeImmutable"),
            "a DateTimeImmutable: {created_at:?}"
        );
        assert_created_at_rfc3339("2025-06-15T14:30:00+00:00")(object);
    })
}

fn format_less_date_prop_preserves_non_utc_offset_on_round_trip() -> HydrationTest {
    HydrationTest::create(created_at_component(
        "FormatLessNonUtcOffset",
        "\\DateTime",
        writable(),
    ))
    .mount_with(php_array! { "createdAt" => date_time("2024-04-05 12:00:00", "+02:00") })
    .assert_dehydrates_to(php_array! { "createdAt" => "2024-04-05T12:00:00+02:00" })
    .user_updates_props(php_array! { "createdAt" => "2025-06-15T09:30:00-05:00" })
    .assert_object_after_hydration(assert_created_at_rfc3339("2025-06-15T09:30:00-05:00"))
}

fn it_is_valid_to_dehydrate_to_a_fully_writable_array() -> HydrationTest {
    let dehydrate_date: Body = Arc::new(|store, _| {
        let created_at = store.get("createdAt").unwrap_or_default();
        Ok(arr(php_array! {
            "year" => format(&created_at, "Y"),
            "month" => format(&created_at, "m"),
            "day" => format(&created_at, "d"),
        }))
    });
    let hydrate_date: Body = Arc::new(|_, arguments| {
        let data = arguments.first().cloned().unwrap_or_default();
        let part = |key: &str| {
            let Value::Array(data) = &data else {
                return String::new();
            };
            data.get(&Key::from(key))
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        };
        let ymd = format!("{}-{}-{}", part("year"), part("month"), part("day"));
        Ok(DateTimeImmutable::create_from_format("Y-m-d", &ymd, None)
            .map_or(Value::Bool(false), DateTime::object))
    });
    HydrationTest::create(anonymous(
        "FullyWritableArrayDate",
        vec![(
            "createdAt",
            "\\DateTime",
            None,
            Some(live_prop(LivePropArgs {
                writable: Writable::Bool(true),
                hydrate_with: Some("hydrateDate".to_owned()),
                dehydrate_with: Some("dehydrateDate".to_owned()),
                ..LivePropArgs::default()
            })),
        )],
        vec![
            ("dehydrateDate", dehydrate_date),
            ("hydrateDate", hydrate_date),
        ],
    ))
    .mount_with(php_array! { "createdAt" => date_time("2023-03-05 9:23", "America/New_York") })
    .assert_dehydrates_to(php_array! {
        "createdAt" => arr(php_array! { "year" => 2023, "month" => 3, "day" => 5 }),
    })
    .user_updates_props(php_array! {
        "createdAt" => arr(php_array! { "year" => 2024, "month" => 4, "day" => 5 }),
    })
    .assert_object_after_hydration(|object| {
        assert_same(
            &Value::from("2024-04-05"),
            &format(&FixtureClass::get(object, "createdAt"), "Y-m-d"),
        );
    })
}

fn use_the_format_option_to_control_the_date_format() -> HydrationTest {
    HydrationTest::create(created_at_component(
        "FormatOption",
        "\\DateTime",
        live_prop(LivePropArgs {
            writable: Writable::Bool(true),
            format: Some("Y. m. d.".to_owned()),
            ..LivePropArgs::default()
        }),
    ))
    .mount_with(php_array! { "createdAt" => date_time("2023-03-05 9:23", "America/New_York") })
    .assert_dehydrates_to(php_array! { "createdAt" => "2023. 03. 05." })
    .user_updates_props(php_array! { "createdAt" => "2024. 04. 06." })
    .assert_object_after_hydration(|object| {
        assert_same(
            &Value::from("2024. 04. 06."),
            &format(&FixtureClass::get(object, "createdAt"), "Y. m. d."),
        );
    })
}

/// `#[LiveProp(writable: true, modifier: $modifier)]`.
fn with_modifier(modifier: &str) -> LiveProp {
    live_prop(LivePropArgs {
        writable: Writable::Bool(true),
        modifier: Some(modifier.to_owned()),
        ..LivePropArgs::default()
    })
}

/// The `LiveProp` a modifier gets.
fn modified_prop(arguments: &[Value]) -> Result<LiveProp, Thrown> {
    arguments
        .first()
        .and_then(Value::as_object)
        .and_then(|object| object.downcast_ref::<LiveProp>().cloned())
        .ok_or_else(|| Thrown::new("TypeError", "not a LiveProp", 0))
}

fn uses_live_prop_modifiers_on_component_dehydration() -> HydrationTest {
    let modify_search_prop: Body = Arc::new(|store, arguments| {
        let field_name = store
            .get("fieldName")
            .and_then(|v| v.to_php_string())
            .map(|s| s.to_string_lossy().into_owned());
        Ok(Value::new_object(
            modified_prop(arguments)?.with_field_name(field_name.as_deref()),
        ))
    });
    let modify_date_prop: Body = Arc::new(|store, arguments| {
        let date_format = store
            .get("dateFormat")
            .and_then(|v| v.to_php_string())
            .map(|s| s.to_string_lossy().into_owned());
        Ok(Value::new_object(
            modified_prop(arguments)?.with_format(date_format.as_deref()),
        ))
    });
    HydrationTest::create(anonymous(
        "LivePropModifiers",
        vec![
            (
                "search",
                "?string",
                Some(Value::Null),
                Some(with_modifier("modifySearchProp")),
            ),
            ("fieldName", "?string", Some(Value::Null), Some(read_only())),
            (
                "date",
                "?\\DateTimeImmutable",
                Some(Value::Null),
                Some(with_modifier("modifyDateProp")),
            ),
            (
                "dateFormat",
                "string",
                Some(Value::from("Y-m-d")),
                Some(read_only()),
            ),
        ],
        vec![
            ("modifySearchProp", modify_search_prop),
            ("modifyDateProp", modify_date_prop),
        ],
    ))
    .mount_with(php_array! {
        "search" => "foo",
        "fieldName" => "query",
        "date" => Value::Null,
        "dateFormat" => "d/m/Y",
    })
    .assert_dehydrates_to(php_array! {
        "query" => "foo",
        "fieldName" => "query",
        "date" => Value::Null,
        "dateFormat" => "d/m/Y",
    })
    .user_updates_props(php_array! { "query" => "bar", "date" => "25/02/2024" })
    .assert_object_after_hydration(|object| {
        assert_equals(&Value::from("bar"), &FixtureClass::get(object, "search"));
        assert_equals(
            &Value::from("2024-02-25"),
            &format(&FixtureClass::get(object, "date"), "Y-m-d"),
        );
    })
}

const DUMMY_USING_PHP_DOC: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\DummyUsingPhpDoc";

fn new_dummy_using_php_doc() -> Object {
    recorded_dto(DUMMY_USING_PHP_DOC).create()
}

fn dehydrates_correctly_with_phpdoc_typehint() -> HydrationTest {
    let green = enum_case("ColorEnum", 0);
    class_table::declare_with_source(
        class_info(recorded(DUMMY_USING_PHP_DOC)),
        ClassKind::Class,
        ClassSource {
            file_name: Some("tests/Fixtures/Dto/DummyUsingPhpDoc.php".to_owned()),
            uses: vec![
                (
                    "LiveProp".to_owned(),
                    "Symfony\\UX\\LiveComponent\\Attribute\\LiveProp".to_owned(),
                ),
                (
                    "ColorEnum".to_owned(),
                    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Enum\\ColorEnum".to_owned(),
                ),
            ],
            property_doc_comments: vec![(
                "color".to_owned(),
                "/**\n     * @var ColorEnum|null\n     */".to_owned(),
            )],
            ..ClassSource::default()
        },
    );
    register_instantiator(DUMMY_USING_PHP_DOC, new_dummy_using_php_doc);
    serializer_php::register_class(DUMMY_USING_PHP_DOC, Arc::new(new_dummy_using_php_doc));
    let input = new_dummy_using_php_doc();
    input
        .property_store()
        .expect("properties")
        .set("color", green.clone());
    HydrationTest::create(anonymous(
        "PhpdocTypehint",
        vec![(
            "input",
            &class_type(DUMMY_USING_PHP_DOC),
            None,
            Some(read_only()),
        )],
        Vec::new(),
    ))
    .mount_with(php_array! { "input" => Value::Object(input) })
    .assert_dehydrates_to(php_array! { "input" => arr(php_array! { "color" => "green" }) })
    .assert_object_after_hydration(move |object| {
        assert_equals(&green, &prop(&FixtureClass::get(object, "input"), "color"));
    })
}

fn persisted_entity_deleting_entity_between_dehydration_and_hydration() -> HydrationTest {
    let product = Factory::create_one(product_fixture_entity_factory(), Attributes::default())
        .expect("ProductFixtureEntityFactory::createOne()");
    let to_delete = product.clone();
    HydrationTest::create(anonymous(
        "DeletingEntity",
        vec![(
            "product",
            &format!("?\\{PRODUCT}"),
            None,
            // test that event the writable path doesn't cause problems
            Some(writable_paths(&["name"])),
        )],
        Vec::new(),
    ))
    .mount_with(php_array! { "product" => product })
    .before_hydration(move || {
        let Value::Object(object) = &to_delete else {
            panic!("not an entity");
        };
        delete(object).expect("delete()");
    })
    .assert_object_after_hydration(|object| {
        assert_same(&Value::Null, &FixtureClass::get(object, "product"));
    })
}

const ENTITY2: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\Entity2";
const EMBEDDABLE1: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\Embeddable1";
const EMBEDDABLE2: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Embeddable2";

/// `new $class($name)`: both constructors set `$this->name` (the ORM
/// port creates the object; it does not run a constructor body).
fn embeddable(class: &str, name: &str) -> Value {
    let embeddable =
        Value::Object(construct(class, &[Value::from(name)]).expect("new Embeddable()"));
    set_entity_prop(&embeddable, "name", Value::from(name));
    embeddable
}

fn persisted_entity_using_serializer_with_custom_normalizer_and_embeddable() -> HydrationTest {
    let entity2 = persist_entity(
        ENTITY2,
        php_array! {
            "embedded1" => embeddable(EMBEDDABLE1, "bar"),
            "embedded2" => embeddable(EMBEDDABLE2, "baz"),
        },
    );
    let id = prop(&entity2, "id");
    let mut expected = b"entity2:".to_vec();
    expected.extend(id.to_php_string().expect("id").as_bytes());
    HydrationTest::create(anonymous(
        "Entity2CustomNormalizer",
        vec![(
            "entity2",
            &class_type(ENTITY2),
            None,
            Some(using_serializer()),
        )],
        Vec::new(),
    ))
    .mount_with(php_array! { "entity2" => entity2 })
    .assert_dehydrates_to(php_array! {
        // Entity2 has a custom normalizer
        "entity2" => Value::String(expected.into()),
    })
    .assert_object_after_hydration(move |object| {
        let entity2 = FixtureClass::get(object, "entity2");
        assert_same(&id, &prop(&entity2, "id"));
        assert_same(
            &Value::from("bar"),
            &prop(&prop(&entity2, "embedded1"), "name"),
        );
        assert_same(
            &Value::from("baz"),
            &prop(&prop(&entity2, "embedded2"), "name"),
        );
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
#[case::associative_array_fully_writable_ignores_the_paths_that_go_through_a_scalar(
    associative_array_fully_writable_ignores_the_paths_that_go_through_a_scalar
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
#[case::persisted_entity_writable_is_not_changed_via_a_list_of_ids(
    persisted_entity_writable_is_not_changed_via_a_list_of_ids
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
#[case::object_dehydrates_dto_correctly(object_dehydrates_dto_correctly)]
#[case::object_an_unknown_property_in_an_updated_object_is_ignored(
    object_an_unknown_property_in_an_updated_object_is_ignored
)]
#[case::object_dehydrates_correctly_multidimensional_dto(
    object_dehydrates_correctly_multidimensional_dto
)]
#[case::object_dehydrates_correctly_array_of_dto(object_dehydrates_correctly_array_of_dto)]
#[case::array_of_dtos_a_null_item_dehydrates_correctly(
    array_of_dtos_a_null_item_dehydrates_correctly
)]
#[case::array_with_dtos_using_serializer_fully_writable_allows_anything_to_change(
    array_with_dtos_using_serializer_fully_writable_allows_anything_to_change
)]
#[case::array_with_dtos_fully_writable_allows_partial_changes(
    array_with_dtos_fully_writable_allows_partial_changes
)]
#[case::array_with_dtos_using_serializer_fully_writable_allows_partial_changes(
    array_with_dtos_using_serializer_fully_writable_allows_partial_changes
)]
#[case::array_with_dtos_fully_writable_allows_deep_partial_changes(
    array_with_dtos_fully_writable_allows_deep_partial_changes
)]
#[case::array_with_dtos_using_serializer_fully_writable_allows_deep_partial_changes(
    array_with_dtos_using_serializer_fully_writable_allows_deep_partial_changes
)]
#[case::array_with_objects_dehydrates_correctly(array_with_objects_dehydrates_correctly)]
#[case::array_with_objects_dehydrates_entities_with_a_uuid_identifier(
    array_with_objects_dehydrates_entities_with_a_uuid_identifier
)]
#[case::array_of_entities_fully_writable_allows_changing_the_entities(
    array_of_entities_fully_writable_allows_changing_the_entities
)]
#[case::array_of_entities_fully_writable_does_not_allow_changing_their_properties(
    array_of_entities_fully_writable_does_not_allow_changing_their_properties
)]
#[case::array_of_entities_fully_writable_does_not_allow_a_nullsafe_index(
    array_of_entities_fully_writable_does_not_allow_a_nullsafe_index
)]
#[case::array_with_dtos_fully_writable_does_not_allow_a_nullsafe_index(
    array_with_dtos_fully_writable_does_not_allow_a_nullsafe_index
)]
#[case::array_with_dtos_fully_writable_does_not_allow_changing_their_entities(
    array_with_dtos_fully_writable_does_not_allow_changing_their_entities
)]
#[case::object_dehydrates_nested_objects_with_phpdoc_typehints(
    object_dehydrates_nested_objects_with_phpdoc_typehints
)]
#[case::object_using_serializer_using_custom_normalizer(
    object_using_serializer_using_custom_normalizer
)]
#[case::object_using_serializer_dehydrates_to_array(object_using_serializer_dehydrates_to_array)]
#[case::collection_using_serializer_dehydrates_correctly(
    collection_using_serializer_dehydrates_correctly
)]
#[case::nullable_collection_using_serializer_dehydrates_correctly(
    nullable_collection_using_serializer_dehydrates_correctly
)]
#[case::updating_non_writable_path_is_rejected(updating_non_writable_path_is_rejected)]
#[case::updating_non_writable_property_is_rejected(updating_non_writable_property_is_rejected)]
#[case::context_using_serializer_pass_serialization_context(
    context_using_serializer_pass_serialization_context
)]
#[case::format_less_date_prop_accepts_rfc3339_round_trip(
    format_less_date_prop_accepts_rfc3339_round_trip
)]
#[case::format_less_date_prop_rejects_permissive_relative_date_input(
    format_less_date_prop_rejects_permissive_relative_date_input
)]
#[case::format_less_date_prop_rejects_tomorrow_relative_keyword(
    format_less_date_prop_rejects_tomorrow_relative_keyword
)]
#[case::format_less_date_prop_rejects_overflown_day(format_less_date_prop_rejects_overflown_day)]
#[case::format_less_date_prop_rejects_overflown_time(format_less_date_prop_rejects_overflown_time)]
#[case::date_prop_with_custom_format_rejects_overflown_day(
    date_prop_with_custom_format_rejects_overflown_day
)]
#[case::format_less_date_time_immutable_prop_accepts_rfc3339_round_trip(
    format_less_date_time_immutable_prop_accepts_rfc3339_round_trip
)]
#[case::format_less_date_prop_preserves_non_utc_offset_on_round_trip(
    format_less_date_prop_preserves_non_utc_offset_on_round_trip
)]
#[case::it_is_valid_to_dehydrate_to_a_fully_writable_array(
    it_is_valid_to_dehydrate_to_a_fully_writable_array
)]
#[case::use_the_format_option_to_control_the_date_format(
    use_the_format_option_to_control_the_date_format
)]
#[case::uses_live_prop_modifiers_on_component_dehydration(
    uses_live_prop_modifiers_on_component_dehydration
)]
#[case::dehydrates_correctly_with_phpdoc_typehint(dehydrates_correctly_with_phpdoc_typehint)]
#[case::persisted_entity_deleting_entity_between_dehydration_and_hydration(
    persisted_entity_deleting_entity_between_dehydration_and_hydration
)]
#[case::persisted_entity_using_serializer_with_custom_normalizer_and_embeddable(
    persisted_entity_using_serializer_with_custom_normalizer_and_embeddable
)]
fn testCanDehydrateAndHydrateComponentWithTestCases(#[case] test_factory: fn() -> HydrationTest) {
    execute_hydration_test_case(test_factory);
}

fn invalid_types_string_to_number_uses_coerced() -> HydrationTest {
    HydrationTest::create(anonymous(
        "InvalidStringToNumber",
        vec![("count", "int", None, Some(writable()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "count" => 1 })
    .user_updates_props(php_array! { "count" => "pretzels" })
    .assert_object_after_hydration(|object| {
        // pretzels is coerced to 0
        assert_same(&Value::Int(0), &FixtureClass::get(object, "count"));
    })
}

fn invalid_types_array_to_string_is_rejected() -> HydrationTest {
    HydrationTest::create(anonymous(
        "InvalidArrayToString",
        vec![("name", "string", None, Some(writable()))],
        Vec::new(),
    ))
    .mount_with(php_array! { "name" => "Ryan" })
    .user_updates_props(php_array! { "name" => arr(php_array!["pretzels", "nonsense"]) })
    .assert_object_after_hydration(|object| {
        assert_same(&Value::from("Ryan"), &FixtureClass::get(object, "name"));
    })
}

fn invalid_types_writable_path_values_not_accepted() -> HydrationTest {
    let product = persist_entity(PRODUCT, php_array! { "name" => "oranges", "price" => 199 });
    HydrationTest::create(entity_class(
        "InvalidWritablePathValues",
        "product",
        PRODUCT,
        writable_paths(&["name", "price"]),
    ))
    .mount_with(php_array! { "product" => product })
    .user_updates_props(php_array! {
        "product.name" => arr(php_array!["pretzels", "nonsense"]),
        "product.price" => "bananas",
    })
    .assert_object_after_hydration(|object| {
        // changes rejected
        let product = FixtureClass::get(object, "product");
        assert_same(&Value::from("oranges"), &prop(&product, "name"));
        assert_same(&Value::Int(199), &prop(&product, "price"));
    })
}

fn invalid_types_enum_with_an_invalid_value() -> HydrationTest {
    let low = enum_case("IntEnum", 1);
    let int_enum = "?\\Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Enum\\IntEnum";
    HydrationTest::create(anonymous(
        "InvalidEnumValue",
        vec![
            ("nullableInt", int_enum, Some(Value::Null), Some(writable())),
            ("nonNullableInt", &int_enum[1..], None, Some(writable())),
        ],
        Vec::new(),
    ))
    .mount_with(php_array! { "nullableInt" => low.clone(), "nonNullableInt" => low })
    .assert_dehydrates_to(php_array! { "nullableInt" => 1, "nonNullableInt" => 1 })
    .user_updates_props(php_array! {
        // not a real option
        "nullableInt" => 500,
        "nonNullableInt" => 500,
    })
    .assert_object_after_hydration(|object| {
        // nullable int becomes null
        assert_same(&Value::Null, &FixtureClass::get(object, "nullableInt"));
        // non-nullable change is rejected (1=LOW)
        assert_same(
            &Value::Int(1),
            &prop(&FixtureClass::get(object, "nonNullableInt"), "value"),
        );
    })
}

fn writable_path_with_type_problem_ignored() -> HydrationTest {
    let category = Value::Object(construct(CATEGORY, &[]).expect("new CategoryFixtureEntity()"));
    HydrationTest::create(entity_class(
        "WritablePathTypeProblem",
        "category",
        CATEGORY,
        writable_paths(&["name"]),
    ))
    .mount_with(php_array! { "category" => category })
    .assert_object_after_hydration(|object| {
        // dehydrating category.name=null does not cause issues
        // even though setName() does not allow null
        let category = FixtureClass::get(object, "category");
        assert_same(&Value::Null, &prop(&category, "name"));
    })
}

#[rstest]
#[case::invalid_types_string_to_number_uses_coerced(invalid_types_string_to_number_uses_coerced)]
#[case::invalid_types_array_to_string_is_rejected(invalid_types_array_to_string_is_rejected)]
#[case::invalid_types_writable_path_values_not_accepted(
    invalid_types_writable_path_values_not_accepted
)]
#[case::invalid_types_enum_with_an_invalid_value(invalid_types_enum_with_an_invalid_value)]
#[case::writable_path_with_type_problem_ignored(writable_path_with_type_problem_ignored)]
fn testInvalidTypeHydration(#[case] test_factory: fn() -> HydrationTest) {
    execute_hydration_test_case(test_factory);
}

/// A booted kernel with the database, its hydrator and the
/// `__testing` metadata of a class.
struct HydratorTest {
    _foundry: FoundryTest,
    case: Rc<KernelTestCase<Hooks>>,
    hydrator: Rc<LiveComponentHydrator>,
    live_metadata: LiveComponentMetadata,
    class: FixtureClass,
    _one: MutexGuard<'static, ()>,
}

impl HydratorTest {
    fn new(class: FixtureClass) -> Self {
        let one = one_at_a_time();
        let case = Rc::new(kernel_test_case(CLASS));
        let foundry = FoundryTest::kernel(CLASS, &case);
        let metadata_factory =
            metadata_factory_of(&service(&case, "ux.live_component.metadata_factory"))
                .expect("metadata factory");
        let hydrator =
            hydrator_of(&service(&case, "ux.live_component.component_hydrator")).expect("hydrator");
        let live_metadata = LiveComponentMetadata::new(
            ComponentMetadata::new(php_array! { "key" => "__testing" }),
            metadata_factory
                .create_prop_metadatas(&class.info)
                .expect("createPropMetadatas()"),
        );
        Self {
            _foundry: foundry,
            case,
            hydrator,
            live_metadata,
            class,
            _one: one,
        }
    }

    /// `addChecksumToData($props, '__testing', CHECKSUM_SLOT_PROPS)`.
    fn signed(&self, props: PhpArray) -> PhpArray {
        self.hydrator
            .add_checksum_to_data(props, "__testing", CHECKSUM_SLOT_PROPS, "")
            .expect("addChecksumToData()")
    }

    /// A new component hydrated from `props` and `updated_props`.
    fn hydrate(&self, props: PhpArray, updated_props: &PhpArray) -> Result<Object, Thrown> {
        let component = self.class.create();
        self.hydrator
            .hydrate(
                &component,
                props,
                updated_props,
                &self.live_metadata,
                PhpArray::new(),
            )
            .map(|_| component)
    }

    /// `self::getContainer()->get('doctrine')->getManager()`.
    fn manager(&self) -> Arc<dyn ObjectManager> {
        let manager = service(&self.case, "doctrine")
            .as_object()
            .and_then(|doctrine| doctrine.call_method("getManager", &[]))
            .expect("getManager()")
            .expect("getManager()");
        ObjectManagerObject::manager_of(&manager).expect("an ObjectManager")
    }

    /// `$entityManager->clear()`.
    fn clear(&self) {
        self.manager().clear().expect("clear()");
    }

    /// `$entityManager->find(ProductFixtureEntity::class, $id)->price`.
    fn price(&self, id: &Value) -> Value {
        let product = self.manager().find(PRODUCT, id).expect("find()");
        prop(&Value::Object(product.expect("the product")), "price")
    }
}

/// `range(1, $end)`.
fn range(end: i64) -> Value {
    arr(PhpArray::list((1..=end).map(Value::Int)))
}

/// `array_fill(0, $count, ['products' => range(1, 100)])`.
fn holders(count: usize) -> Value {
    arr(PhpArray::list(vec![
        arr(
            php_array! { "products" => range(100) }
        );
        count
    ]))
}

/// `ProductFixtureEntity[] $products` and `HoldsArrayOfEntities[]
/// $holders`, both fully writable.
fn products_and_holders(name: &str) -> FixtureClass {
    declare_dto(
        HOLDS_ARRAY_OF_ENTITIES,
        &[(
            "products",
            "/**\n     * @var \\Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\ProductFixtureEntity[]\n     */",
        )],
        new_holds_array_of_entities,
    );
    anonymous_with_docs(
        name,
        vec![
            (
                "products",
                "array",
                Some(arr(PhpArray::new())),
                Some(writable()),
            ),
            (
                "holders",
                "array",
                Some(arr(PhpArray::new())),
                Some(writable()),
            ),
        ],
        Vec::new(),
        &[
            ("products", &format!("/** @var \\{PRODUCT}[] */")),
            (
                "holders",
                &format!("/** @var \\{HOLDS_ARRAY_OF_ENTITIES}[] */"),
            ),
        ],
    )
}

#[rstest]
#[case::one_collection(php_array! { "products" => range(1001) })]
#[case::collections_in_objects(php_array! { "holders" => holders(11) })]
#[case::two_props(php_array! { "products" => range(600), "holders" => holders(5) })]
fn testTooManyUpdatedObjectsAreRejected(#[case] updated_props: PhpArray) {
    let test = HydratorTest::new(products_and_holders("TooManyUpdatedObjects"));
    let props = test.signed(php_array! {
        "products" => arr(PhpArray::new()),
        "holders" => arr(PhpArray::new()),
    });

    let error = test.hydrate(props, &updated_props).unwrap_err();

    assert!(is_bad_request(&error), "{error:?}");
    let message = error.message.to_string_lossy();
    assert!(
        message.contains("was sent too many objects to load"),
        "{message}"
    );
}

/// `assertCount($count, $component->products)`.
fn assert_product_count(count: usize, component: &Object) {
    let Value::Array(products) = FixtureClass::get(component, "products") else {
        panic!("products is not an array");
    };
    assert_eq!(count, products.len());
}

#[rstest]
fn testUpdatedObjectsAreLoadedUpToTheLimit() {
    let test = HydratorTest::new(objects_component(
        "UpToTheLimit",
        "products",
        PRODUCT,
        writable(),
    ));
    let props = test.signed(php_array! { "products" => arr(PhpArray::new()) });

    let component = test
        .hydrate(props, &php_array! { "products" => range(1000) })
        .unwrap();

    assert_product_count(1000, &component);
}

#[rstest]
fn testObjectsOfSignedPropsAreNotLimited() {
    let test = HydratorTest::new(objects_component(
        "SignedPropsAreNotLimited",
        "products",
        PRODUCT,
        writable(),
    ));
    let props = test.signed(php_array! { "products" => range(1001) });

    let component = test.hydrate(props, &PhpArray::new()).unwrap();

    assert_product_count(1001, &component);
}

#[rstest]
fn testWritablePathsOfThePreviousEntityAreNotSetWhenItsIdentityChanges() {
    let test = HydratorTest::new(entity_class(
        "WritablePathsOfThePreviousEntity",
        "product",
        PRODUCT,
        writable_paths(&[LiveProp::IDENTITY, "price"]),
    ));
    let product1 = persist_entity(PRODUCT, php_array! { "name" => "product1", "price" => 100 });
    let product2 = persist_entity(PRODUCT, php_array! { "name" => "product2", "price" => 200 });
    let (id1, id2) = (prop(&product1, "id"), prop(&product2, "id"));
    set_entity_prop(&product2, "price", Value::Int(1));
    let component = test.class.create();
    component.property_store().unwrap().set("product", product2);
    let props = test
        .hydrator
        .dehydrate(&component, &attributes(), &test.live_metadata)
        .unwrap()
        .get_props()
        .clone();
    let as_string = |id: &Value| Value::String(id.to_php_string().unwrap());

    // the other product by its id, also when it is sent as `true`
    for updated in [as_string(&id1), Value::Bool(true)] {
        test.clear();
        let component = test
            .hydrate(props.clone(), &php_array! { "product" => updated })
            .unwrap();
        let product = FixtureClass::get(&component, "product");
        assert_same(&id1, &prop(&product, "id"));
        assert_same(&Value::Int(100), &prop(&product, "price"));
        assert_same(&Value::Int(200), &test.price(&id2));
    }

    test.clear();
    let component = test
        .hydrate(props, &php_array! { "product" => as_string(&id2) })
        .unwrap();
    let product = FixtureClass::get(&component, "product");
    assert_same(&id2, &prop(&product, "id"));
    assert_same(&Value::Int(1), &prop(&product, "price"));
}
