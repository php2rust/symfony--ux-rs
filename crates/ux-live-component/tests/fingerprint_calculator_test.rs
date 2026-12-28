//! Port of tests/Unit/Util/FingerprintCalculatorTest.php and
//! tests/Integration/Util/FingerprintCalculatorTest.php: the calculator
//! is built as the container builds `ux.live_component.fingerprint_calculator`
//! (the test kernel's secret). The metadata mocks return the input props:
//! the props are live props that accept updates from the parent.
//!
//! Upstream: symfony/ux-live-component tests/Unit/Util/FingerprintCalculatorTest.php tests/Integration/Util/FingerprintCalculatorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel test case is shared as Rc, as PHPUnit shares the test case"
)]

use std::rc::Rc;
use std::sync::{Arc, MutexGuard};

use foundry::factory::Attributes;
use foundry::persistence::functions::persist;
use php_value::object::ArrayObject;
use php_value::value::{new_object, same_object};
use php_value::{Key, Object, PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_orm::collection_object::to_array;
use php2rust_doctrine_orm::entity_manager_interface::{EntityManagerInterface, object_manager_of};
use php2rust_doctrine_orm::object::{Call, EntityObject, clone_object, construct, find_method};
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::ObjectManager;
use rstest::rstest;
use symfony_framework_bundle::test::kernel_test_case::KernelTestCase;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs};
use symfony_ux_live_component::hydration::doctrine_entity_hydration_extension::{
    DoctrineEntityHydrationExtension, ManagerForClass,
};
use symfony_ux_live_component::metadata::live_component_metadata::LiveComponentMetadata;
use symfony_ux_live_component::metadata::live_prop_metadata::LivePropMetadata;
use symfony_ux_live_component::util::fingerprint_calculator::FingerprintCalculator;
use symfony_ux_twig_component::component_metadata::ComponentMetadata;

use crate::fixture_normalizers::{ENTITY2, MONEY};
use crate::form_components::blog_post_with;
use crate::foundry::{FoundryTest, TODO_ITEM, TODO_LIST, entity_manager};
use crate::live_fixtures::{class_with_plain, typed, update_from_parent};
use crate::test_kernel::{Hooks, kernel_test_case, one_at_a_time};

const INTEGRATION: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Integration\\Util\\FingerprintCalculatorTest";
const ENTITY1: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\Entity1";

/// The mock's `getOnlyPropsThatAcceptUpdatesFromParent([$entity])`
/// returning `[$entity]`: prop `0` accepts updates from the parent.
fn metadata_keeping_prop_0() -> LiveComponentMetadata {
    LiveComponentMetadata::new(
        ComponentMetadata::new(PhpArray::new()),
        vec![LivePropMetadata::new(
            "0",
            LiveProp::new(LivePropArgs {
                update_from_parent: true,
                ..LivePropArgs::default()
            })
            .unwrap(),
            None,
        )],
    )
}

#[test]
fn testFingerprintEqual() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(INTEGRATION));
    let _foundry = FoundryTest::kernel(INTEGRATION, &case);

    let fingerprint_calculator = FingerprintCalculator::new(b"S3CRET", Vec::new()).unwrap();
    let entity_one = persist(ENTITY1, Attributes::default()).unwrap();

    let entity_two = clone_object(&entity_one).unwrap();

    assert!(!same_object(&entity_one, &entity_two));

    let metadata1 = metadata_keeping_prop_0();
    let metadata2 = metadata_keeping_prop_0();

    assert_eq!(
        fingerprint_calculator
            .calculate_fingerprint(&PhpArray::list([Value::Object(entity_one)]), &metadata1)
            .unwrap(),
        fingerprint_calculator
            .calculate_fingerprint(&PhpArray::list([Value::Object(entity_two)]), &metadata2)
            .unwrap()
    );

    case.tear_down().unwrap();
}

#[test]
fn testFingerprintNotEqual() {
    let _one = one_at_a_time();
    let case = Rc::new(kernel_test_case(INTEGRATION));
    let _foundry = FoundryTest::kernel(INTEGRATION, &case);

    let fingerprint_calculator = FingerprintCalculator::new(b"S3CRET", Vec::new()).unwrap();

    let entity_one = persist(ENTITY1, Attributes::default()).unwrap();

    let entity_two = persist(ENTITY1, Attributes::default()).unwrap();

    let metadata1 = metadata_keeping_prop_0();
    let metadata2 = metadata_keeping_prop_0();

    assert_ne!(
        fingerprint_calculator
            .calculate_fingerprint(&PhpArray::list([Value::Object(entity_one)]), &metadata1)
            .unwrap(),
        fingerprint_calculator
            .calculate_fingerprint(&PhpArray::list([Value::Object(entity_two)]), &metadata2)
            .unwrap()
    );

    case.tear_down().unwrap();
}

#[rstest]
fn testConstructWithEmptySecret() {
    let error = FingerprintCalculator::new(b"", Vec::new()).unwrap_err();

    assert_eq!("InvalidArgumentException", error.class);
    assert_eq!(
        "A non-empty secret is required.",
        error.message.to_string_lossy()
    );
}

/// The integration test, its metadata mock returning `foo` only: with
/// `foo` the one prop that accepts updates from the parent.
#[rstest]
fn testFingerprintOnlyUsesPropsThatAcceptUpdates() {
    let calculator = FingerprintCalculator::new(b"S3CRET", Vec::new()).unwrap();
    let metadata = LiveComponentMetadata::new(
        ComponentMetadata::new(PhpArray::new()),
        vec![
            LivePropMetadata::new(
                "foo",
                LiveProp::new(LivePropArgs {
                    update_from_parent: true,
                    ..LivePropArgs::default()
                })
                .unwrap(),
                None,
            ),
            LivePropMetadata::new("bar", LiveProp::default(), None),
        ],
    );
    let input_props = php_array!["foo" => "fooValue", "bar" => "barValue"];

    assert_eq!(
        "SRfLHaj7eA9qpiz5/qR32jTsdsmbDit4ejkMigdisGY=",
        calculator
            .calculate_fingerprint(&input_props, &metadata)
            .unwrap()
    );
}

/// No prop accepts updates from the parent: an empty fingerprint.
#[rstest]
fn empty_fingerprint_without_props_from_the_parent() {
    let calculator = FingerprintCalculator::new(b"S3CRET", Vec::new()).unwrap();
    let metadata = LiveComponentMetadata::new(ComponentMetadata::new(PhpArray::new()), Vec::new());

    assert_eq!(
        "",
        calculator
            .calculate_fingerprint(&php_array!["foo" => "fooValue"], &metadata)
            .unwrap()
    );
}

const EMBEDDABLE1: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Entity\\Embeddable1";
const EMBEDDABLE2: &str = "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Dto\\Embeddable2";

/// `$object->$name = $value`.
fn set(object: &Object, name: &str, value: Value) {
    object
        .downcast_ref::<EntityObject>()
        .expect("an object of the ORM port")
        .assign(name, value)
        .unwrap();
}

/// `new $class($name)`: both constructors set `$this->name`.
fn embeddable(class: &str, name: &str) -> Object {
    let embeddable = construct(class, &[Value::from(name)]).unwrap();
    set(&embeddable, "name", Value::from(name));
    embeddable
}

/// `new Money(500, $currency)`.
fn money(currency: &str) -> Value {
    let properties = vec![
        typed(MONEY, "amount", "int", Value::Int(500)),
        typed(MONEY, "currency", "string", Value::from(currency)),
    ];
    Value::Object(class_with_plain(MONEY, Vec::new(), properties).create())
}

/// `$object->$method(...$arguments)`.
fn call(object: &Object, method: &str, arguments: &[Value]) -> Value {
    find_method(object.class(), method).expect("a method of the fixture")(
        object,
        Call::with(arguments),
    )
    .expect(method)
}

fn id_of(object: &Object) -> Value {
    object
        .properties()
        .get(&Key::from("id"))
        .cloned()
        .expect("an id")
}

/// The kernel of an integration test, its entity manager and
/// `getFingerprintCalculator()`: the calculator with the kernel's Doctrine
/// extension.
struct Entities {
    case: Rc<KernelTestCase<Hooks>>,
    em: Arc<dyn EntityManagerInterface>,
    calculator: FingerprintCalculator,
    _foundry: FoundryTest,
    _one: MutexGuard<'static, ()>,
}

impl Entities {
    fn new() -> Self {
        let one = one_at_a_time();
        let case = Rc::new(kernel_test_case(INTEGRATION));
        let foundry = FoundryTest::kernel(INTEGRATION, &case);
        let em = entity_manager(&case);
        let manager = object_manager_of(Arc::clone(&em));
        let extension = DoctrineEntityHydrationExtension::new(Box::new(move || {
            Ok(vec![
                Arc::new(OneManager(Arc::clone(&manager))) as Arc<dyn ManagerForClass>
            ])
        }));
        Self {
            case,
            em,
            calculator: FingerprintCalculator::new(b"S3CRET", vec![Box::new(extension)]).unwrap(),
            _foundry: foundry,
            _one: one,
        }
    }

    /// `calculateFingerprint(['prop' => $value])`.
    fn fingerprint(&self, value: &Value) -> String {
        let metadata = LiveComponentMetadata::new(
            ComponentMetadata::new(PhpArray::new()),
            vec![LivePropMetadata::new("prop", update_from_parent(), None)],
        );
        self.calculator
            .calculate_fingerprint(&php_array! { "prop" => value.clone() }, &metadata)
            .unwrap()
    }

    fn fingerprints(&self, props: &[Value]) -> Vec<String> {
        props.iter().map(|value| self.fingerprint(value)).collect()
    }

    fn save(&self, entities: &[&Object]) {
        for entity in entities {
            self.em.persist(entity).unwrap();
        }
        run_now(self.em.flush()).unwrap();
    }

    fn find(&self, class: &str, id: &Value) -> Object {
        self.em
            .as_object_manager()
            .find(class, id)
            .unwrap()
            .expect("the entity")
    }

    fn reference(&self, class: &str, id: &Value) -> Object {
        run_now(self.em.get_reference(class, id.clone()))
            .unwrap()
            .expect("the reference")
    }

    fn finish(self) {
        self.case.tear_down().unwrap();
    }
}

/// The registry of one manager, as the kernel's.
struct OneManager(Arc<dyn ObjectManager>);

impl ManagerForClass for OneManager {
    fn get_manager_for_class(&self, class: &str) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
        let managed = !self.0.get_metadata_factory().is_transient(class)?;
        Ok(managed.then(|| Arc::clone(&self.0)))
    }

    fn get_managers(&self) -> Result<Vec<Arc<dyn ObjectManager>>, Thrown> {
        Ok(vec![Arc::clone(&self.0)])
    }
}

/// `new TodoItemFixtureEntity('Milk')` on the list 'Groceries'.
fn item_and_list() -> (Object, Object) {
    let item = construct(TODO_ITEM, &[Value::from("Milk")]).unwrap();
    let list = construct(TODO_LIST, &[Value::from("Groceries")]).unwrap();
    call(&item, "setTodoList", &[Value::Object(Arc::clone(&list))]);
    (item, list)
}

/// `$inputProps`: the item itself, in an array, in an object and in an
/// `ArrayObject`.
fn input_props(item: &Object, post: Value) -> [Value; 4] {
    let array = php_array![Value::Object(Arc::clone(item))];
    [
        Value::Object(Arc::clone(item)),
        Value::Array(array.clone()),
        post,
        Value::Object(new_object(ArrayObject::new(array))),
    ]
}

#[test]
fn testFingerprintDoesNotDependOnTheAssociationsOfEntities() {
    let test = Entities::new();
    let (item, list) = item_and_list();
    test.save(&[&list, &item]);
    test.em.clear().unwrap();

    let item = test.find(TODO_ITEM, &id_of(&item));
    let value = Value::Object(Arc::clone(&item));
    let post = blog_post_with(Value::Null, value.clone(), php_array![value]);
    // $post->title = $post
    post.as_object()
        .and_then(|object| object.property_store())
        .expect("the properties")
        .set("title", post.clone());
    let input_props = input_props(&item, post);

    let fingerprints = test.fingerprints(&input_props);

    // loads the list of the item
    let Value::Object(list) = call(&item, "getTodoList", &[]) else {
        panic!("no list");
    };
    test.em
        .as_object_manager()
        .initialize_object(&list)
        .unwrap();
    assert_eq!(
        Some(&Value::from("Groceries")),
        list.properties().get(&Key::from("listTitle"))
    );

    assert_eq!(fingerprints, test.fingerprints(&input_props));
    test.finish();
}

#[test]
fn testFingerprintDependsOnTheFieldsOfEntities() {
    let test = Entities::new();
    let (item, list) = item_and_list();
    test.save(&[&list, &item]);

    let post = blog_post_with(
        Value::Null,
        Value::Object(Arc::clone(&item)),
        PhpArray::new(),
    );
    let input_props = input_props(&item, post);

    let fingerprints = test.fingerprints(&input_props);

    call(&item, "setName", &[Value::from("Bread")]);

    for (fingerprint, value) in fingerprints.iter().zip(&input_props) {
        assert_ne!(fingerprint, &test.fingerprint(value), "{value:?}");
    }
    test.finish();
}

#[test]
fn testFingerprintDoesNotDependOnWhetherEntitiesAreLoaded() {
    let test = Entities::new();
    let (item, list) = item_and_list();
    test.save(&[&list, &item]);
    test.em.clear().unwrap();

    let id = id_of(&item);
    let fingerprint = test.fingerprint(&Value::Object(test.reference(TODO_ITEM, &id)));
    test.em.clear().unwrap();

    assert_eq!(
        fingerprint,
        test.fingerprint(&Value::Object(test.find(TODO_ITEM, &id)))
    );
    test.finish();
}

#[test]
fn testFingerprintDependsOnTheIdentifierOfToOneAssociations() {
    let test = Entities::new();
    let (item, list) = item_and_list();
    let other_list = construct(TODO_LIST, &[Value::from("Chores")]).unwrap();
    test.save(&[&other_list, &list, &item]);
    test.em.clear().unwrap();

    let item = test.find(TODO_ITEM, &id_of(&item));
    let item_value = Value::Object(Arc::clone(&item));
    let list = test.reference(TODO_LIST, &id_of(&list));
    let list_value = Value::Object(Arc::clone(&list));
    let fingerprint = test.fingerprint(&item_value);
    let list_fingerprint = test.fingerprint(&list_value);

    // loads the list and its items
    test.em
        .as_object_manager()
        .initialize_object(&list)
        .unwrap();
    let items = run_now(to_array(&call(&list, "getTodoItems", &[]))).unwrap();
    assert_eq!(php_array![item_value.clone()], items);

    assert_eq!(fingerprint, test.fingerprint(&item_value));
    assert_eq!(list_fingerprint, test.fingerprint(&list_value));

    let other_list = test.find(TODO_LIST, &id_of(&other_list));
    call(&item, "setTodoList", &[Value::Object(other_list)]);

    assert_ne!(fingerprint, test.fingerprint(&item_value));
    test.finish();
}

#[test]
fn testFingerprintDependsOnTheFieldsOfEmbeddables() {
    let test = Entities::new();
    let entity = construct(ENTITY2, &[]).unwrap();
    let embedded1 = embeddable(EMBEDDABLE1, "foo");
    set(&entity, "embedded1", Value::Object(Arc::clone(&embedded1)));
    set(
        &entity,
        "embedded2",
        Value::Object(embeddable(EMBEDDABLE2, "bar")),
    );
    test.save(&[&entity]);

    let value = Value::Object(Arc::clone(&entity));
    let first = test.fingerprint(&value);

    set(&embedded1, "name", Value::from("baz"));
    let second = test.fingerprint(&value);
    assert_ne!(first, second);

    set(
        &entity,
        "embedded2",
        Value::Object(embeddable(EMBEDDABLE2, "baz")),
    );
    assert_ne!(second, test.fingerprint(&value));
    test.finish();
}

#[test]
fn testFingerprintDependsOnThePropertiesOfObjects() {
    let test = Entities::new();

    let fingerprint = test.fingerprint(&money("CAD"));

    assert_eq!(fingerprint, test.fingerprint(&money("CAD")));
    assert_ne!(fingerprint, test.fingerprint(&money("USD")));
    test.finish();
}
