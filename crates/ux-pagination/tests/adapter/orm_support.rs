//! The Doctrine ORM side of the adapter tests: `EntityManagerFactory`
//! (an entity manager on a new in-memory `pdo_sqlite` database with the
//! schema of the fixture entities), the bodies of the fixture entities'
//! methods, and the `QueryCollector` logger of `DoctrineOrmAdapterTest`.
//!
//! The entities are declared from `tests/data/orm_classes.json`, which
//! `oracle/recorders/pagination_orm_classes.php` records through PHP's
//! reflection; the recorded classes declare the methods, not what they do.
//!
//! Upstream: symfony/ux-pagination tests/Fixtures/EntityManagerFactory.php tests/Fixtures/Entity/Author.php
//! Upstream: symfony/ux-pagination tests/Fixtures/Entity/Book.php tests/Fixtures/Entity/Category.php
//! Upstream: symfony/ux-pagination tests/Fixtures/Entity/Ticket.php

#![expect(
    clippy::disallowed_types,
    reason = "a source shares its entity manager (Arc), as PHP shares objects"
)]

use std::sync::{Arc, Mutex, MutexGuard, Once};

use php_value::date_create::date_create;
use php_value::datetime::DateTime;
use php_value::ops::to_int;
use php_value::{Key, Object, PhpArray, Thrown, Value};
use php2rust_doctrine_dbal::logging::Middleware;
use php2rust_doctrine_dbal::types::{Type, TypeArgument, add_type, has_type};
use php2rust_doctrine_dbal::{Configuration as DbalConfiguration, DriverManager};
use php2rust_doctrine_orm::collection_object::{self as collection, ArrayCollectionObject};
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::mapping::driver::AttributeDriver;
use php2rust_doctrine_orm::object::{
    Call, EntityObject, construct, invoke, method, register_method,
};
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use symfony_doctrine_bridge::form::values::QueryBuilderObject;
use symfony_doctrine_bridge::test::recorded_classes;
use symfony_doctrine_bridge::types::{ulid_type, uuid_type};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Ulid, Uuid};

use super::dbal_support::now;

/// `Author::class`.
pub const AUTHOR: &str = "Symfony\\UX\\Pagination\\Tests\\Fixtures\\Entity\\Author";
/// `Book::class`.
pub const BOOK: &str = "Symfony\\UX\\Pagination\\Tests\\Fixtures\\Entity\\Book";
/// `Category::class`.
pub const CATEGORY: &str = "Symfony\\UX\\Pagination\\Tests\\Fixtures\\Entity\\Category";
/// `Ticket::class`.
pub const TICKET: &str = "Symfony\\UX\\Pagination\\Tests\\Fixtures\\Entity\\Ticket";

/// The entity manager of a test.
pub type Em = Arc<dyn EntityManagerInterface>;

/// The `QueryCollector` of `DoctrineOrmAdapterTest`: the SQL of each
/// `Executing ...` message.
#[derive(Debug, Default)]
pub struct QueryCollector {
    queries: Mutex<Vec<String>>,
}

impl QueryCollector {
    /// `reset()`.
    pub fn reset(&self) {
        self.lock().clear();
    }

    /// `queries()`.
    pub fn queries(&self) -> Vec<String> {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<String>> {
        self.queries.lock().unwrap()
    }
}

impl LoggerInterface for QueryCollector {
    fn log(&self, _level: LogLevel, message: &str, context: Context) {
        if !message.starts_with("Executing ") {
            return;
        }
        let sql = context.into_iter().find_map(|(key, value)| match value {
            ContextValue::String(sql) if key == "sql" => Some(sql),
            ContextValue::Value(Value::String(sql)) if key == "sql" => {
                Some(sql.to_string_lossy().into_owned())
            }
            _ => None,
        });
        if let Some(sql) = sql {
            self.lock().push(sql);
        }
    }
}

/// `EntityManagerFactory::create($entities, $configure)`: `collector`,
/// when given, is the logging middleware's logger (the `$configure` of
/// `DoctrineOrmAdapterTest`).
pub fn create(entities: &[&str], collector: Option<Arc<QueryCollector>>) -> Em {
    declare_entities();
    let mut dbal_configuration = DbalConfiguration::new();
    if let Some(collector) = collector {
        dbal_configuration.set_middlewares(vec![Arc::new(Middleware::new(collector))]);
    }
    let mut params = PhpArray::new();
    params.insert(Key::from("driver"), Value::from("pdo_sqlite"));
    params.insert(Key::from("memory"), Value::Bool(true));
    let connection =
        Arc::new(DriverManager::get_connection(params, Some(dbal_configuration)).unwrap());

    let configuration = Configuration::new();
    configuration.set_metadata_driver_impl(Arc::new(
        AttributeDriver::new(Vec::<String>::new(), true).unwrap(),
    ));
    configuration.enable_native_lazy_objects(true).unwrap();
    let em: Em = EntityManager::create(connection, configuration, None).unwrap();

    create_schema(&em, entities);
    em
}

/// `new SchemaTool($em)->createSchema(array_map($em->getClassMetadata(...), $entities))`.
pub fn create_schema(em: &Em, entities: &[&str]) {
    let metadata = entities
        .iter()
        .map(|class| em.get_class_metadata(class).unwrap())
        .collect::<Vec<_>>();
    now(SchemaTool::new(em).create_schema(&metadata)).unwrap();
}

/// `$em->persist($entity)`.
pub fn persist(em: &Em, entity: &Object) {
    em.persist(entity).unwrap();
}

/// `$em->flush()`.
pub fn flush(em: &Em) {
    now(em.flush()).unwrap();
}

/// A query builder source: `$em->createQueryBuilder()`, then `configure`.
pub fn source(
    em: &Em,
    configure: impl Fn(&mut QueryBuilder) -> Result<(), Thrown> + Send + Sync + 'static,
) -> Value {
    let em = Arc::clone(em);
    QueryBuilderObject::value(Arc::new(move || {
        let mut query_builder = em.create_query_builder();
        configure(&mut query_builder)?;
        Ok(query_builder)
    }))
}

/// `new $class()`.
pub fn new_entity(class: &str) -> Object {
    declare_entities();
    construct(class, &[]).unwrap()
}

/// `$entity->$method(...$arguments)`.
pub fn call(entity: &Object, name: &str, arguments: &[Value]) -> Value {
    invoke(entity, name, Call::with(arguments)).unwrap()
}

/// `$item->getId()`.
pub fn id_of(item: &Value) -> i64 {
    match item {
        Value::Object(entity) => to_int(&call(entity, "getId", &[])),
        other => panic!("not an entity: {other:?}"),
    }
}

/// `array_map(static fn ($item) => $item->getId(), $items)`.
pub fn ids_of(items: &[Value]) -> Vec<i64> {
    items.iter().map(id_of).collect()
}

/// `new Author()` with `setName($name)`.
pub fn author(name: &str) -> Object {
    let author = new_entity(AUTHOR);
    call(&author, "setName", &[Value::from(name)]);
    author
}

/// `new Book()` with `setTitle($title)`.
pub fn book(title: &str) -> Object {
    let book = new_entity(BOOK);
    call(&book, "setTitle", &[Value::from(title)]);
    book
}

/// `new Ticket($id, $reference)`.
pub fn ticket(id: Uuid, reference: Ulid) -> Object {
    declare_entities();
    let arguments = [Uid::Uuid(id), Uid::Ulid(reference)].map(UidValue::value);
    construct(TICKET, &arguments).unwrap()
}

/// `new \DateTime($text)`.
pub fn date_mutable(text: &str) -> Value {
    let date = date_create(text.as_bytes(), None).unwrap().unwrap();
    DateTime::object(date)
}

/// `$this->$name`.
fn get(this: &Object, name: &str) -> Result<Value, Thrown> {
    let entity = this
        .downcast_ref::<EntityObject>()
        .ok_or_else(|| Thrown::new("Error", "not an entity", 0))?;
    Ok(entity.read(name)?.unwrap_or_default())
}

/// `$this->$name = $value`.
fn set(this: &Object, name: &str, value: Value) -> Result<(), Thrown> {
    let entity = this
        .downcast_ref::<EntityObject>()
        .ok_or_else(|| Thrown::new("Error", "not an entity", 0))?;
    entity.assign(name, value).map(drop)
}

/// A getter: `return $this->$name;`.
fn getter(class: &str, name: &'static str, property: &'static str) {
    register_method(class, name, method(move |this, _call| get(this, property)));
}

/// A fluent setter: `$this->$name = $value; return $this;`.
fn setter(class: &str, name: &'static str, property: &'static str) {
    register_method(
        class,
        name,
        method(move |this, call| {
            set(this, property, call.argument(0))?;
            Ok(Value::Object(this.clone()))
        }),
    );
}

/// `new \DateTime(...)` / `new \DateTimeImmutable(...)` in a method body.
fn new_date(text: &str, mutable: bool) -> Result<Value, Thrown> {
    let date = date_create(text.as_bytes(), None)
        .ok()
        .and_then(Result::ok)
        .ok_or_else(|| {
            Thrown::new(
                "Exception",
                format!("Failed to parse time string ({text})"),
                0,
            )
        })?;
    Ok(if mutable {
        DateTime::object(date)
    } else {
        date.object()
    })
}

/// The bodies of the fixture entities' constructors and methods, once.
pub fn declare_entities() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        recorded_classes::declare(include_str!("../data/orm_classes.json")).unwrap();
        declare_author();
        declare_book();
        declare_category();
        declare_ticket();
        let types: [(&str, Arc<dyn Type>); 2] = [
            (uuid_type::NAME, Arc::new(uuid_type::uuid_type())),
            (ulid_type::NAME, Arc::new(ulid_type::ulid_type())),
        ];
        for (name, r#type) in types {
            if !has_type(name) {
                add_type(name, TypeArgument::Instance(r#type)).unwrap();
            }
        }
    });
}

/// `Author`'s constructor and methods.
fn declare_author() {
    register_method(
        AUTHOR,
        "__construct",
        method(|this, _call| {
            set(this, "books", ArrayCollectionObject::value(PhpArray::new()))?;
            Ok(Value::Null)
        }),
    );
    getter(AUTHOR, "getId", "id");
    getter(AUTHOR, "getName", "name");
    setter(AUTHOR, "setName", "name");
    getter(AUTHOR, "isActive", "active");
    setter(AUTHOR, "setActive", "active");
    getter(AUTHOR, "getBooks", "books");
    register_method(
        AUTHOR,
        "addBook",
        method(|this, call| {
            let books = get(this, "books")?;
            let book = call.argument(0);
            if !run_now(collection::contains(&books, &book))? {
                collection::add(&books, book.clone())?;
                if let Value::Object(book) = &book {
                    invoke(
                        book,
                        "setAuthor",
                        Call::with(&[Value::Object(this.clone())]),
                    )?;
                }
            }
            Ok(Value::Object(this.clone()))
        }),
    );
    register_method(
        AUTHOR,
        "removeBook",
        method(|this, call| {
            let books = get(this, "books")?;
            let book = call.argument(0);
            if run_now(collection::remove_element(&books, &book))?
                && let Value::Object(book) = &book
                && matches!(
                    invoke(book, "getAuthor", Call::default())?,
                    Value::Object(author) if Arc::ptr_eq(&author, this)
                )
            {
                invoke(book, "setAuthor", Call::with(&[Value::Null]))?;
            }
            Ok(Value::Object(this.clone()))
        }),
    );
}

/// `Book`'s constructor and methods.
fn declare_book() {
    register_method(
        BOOK,
        "__construct",
        method(|this, _call| {
            set(
                this,
                "categories",
                ArrayCollectionObject::value(PhpArray::new()),
            )?;
            set(
                this,
                "publishedAt",
                new_date("2000-01-01T00:00:00+00:00", false)?,
            )?;
            set(
                this,
                "updatedAt",
                new_date("2000-01-01T00:00:00+00:00", true)?,
            )?;
            set(this, "releasedOn", new_date("2000-01-01", false)?)?;
            set(this, "printedOn", new_date("2000-01-01", true)?)?;
            Ok(Value::Null)
        }),
    );
    getter(BOOK, "getId", "id");
    getter(BOOK, "getTitle", "title");
    setter(BOOK, "setTitle", "title");
    getter(BOOK, "getPrice", "price");
    setter(BOOK, "setPrice", "price");
    getter(BOOK, "getRating", "rating");
    setter(BOOK, "setRating", "rating");
    getter(BOOK, "getReviewCount", "reviewCount");
    setter(BOOK, "setReviewCount", "reviewCount");
    getter(BOOK, "getPublishedAt", "publishedAt");
    setter(BOOK, "setPublishedAt", "publishedAt");
    getter(BOOK, "getUpdatedAt", "updatedAt");
    setter(BOOK, "setUpdatedAt", "updatedAt");
    getter(BOOK, "getReleasedOn", "releasedOn");
    setter(BOOK, "setReleasedOn", "releasedOn");
    getter(BOOK, "getPrintedOn", "printedOn");
    setter(BOOK, "setPrintedOn", "printedOn");
    getter(BOOK, "getMetadata", "metadata");
    getter(BOOK, "getAuthor", "author");
    setter(BOOK, "setAuthor", "author");
    getter(BOOK, "getCategories", "categories");
    register_method(
        BOOK,
        "addCategory",
        method(|this, call| {
            let categories = get(this, "categories")?;
            let category = call.argument(0);
            if !run_now(collection::contains(&categories, &category))? {
                collection::add(&categories, category)?;
            }
            Ok(Value::Object(this.clone()))
        }),
    );
    register_method(
        BOOK,
        "removeCategory",
        method(|this, call| {
            let categories = get(this, "categories")?;
            run_now(collection::remove_element(&categories, &call.argument(0)))?;
            Ok(Value::Object(this.clone()))
        }),
    );
}

/// `Category`'s constructor and methods.
fn declare_category() {
    register_method(
        CATEGORY,
        "__construct",
        method(|this, _call| {
            set(this, "books", ArrayCollectionObject::value(PhpArray::new()))?;
            Ok(Value::Null)
        }),
    );
    getter(CATEGORY, "getId", "id");
    getter(CATEGORY, "getName", "name");
    setter(CATEGORY, "setName", "name");
    getter(CATEGORY, "getBooks", "books");
}

/// `Ticket`'s constructor and methods.
fn declare_ticket() {
    register_method(
        TICKET,
        "__construct",
        method(|this, call| {
            set(this, "id", call.argument(0))?;
            set(this, "reference", call.argument(1))?;
            Ok(Value::Null)
        }),
    );
    getter(TICKET, "getId", "id");
    getter(TICKET, "getReference", "reference");
}
