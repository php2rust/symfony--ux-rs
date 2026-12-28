//! Port of tests/Adapter/DoctrineOrmAdapterTest.php.
//!
//! A source is a query builder object (what makes the builder, see
//! [`source`]); the entities are the recorded fixture entities of
//! [`orm_support`](super::orm_support).
//!
//! Upstream: symfony/ux-pagination tests/Adapter/DoctrineOrmAdapterTest.php

#![expect(
    clippy::disallowed_types,
    reason = "a source shares its entity manager (Arc), as PHP shares objects"
)]

use std::collections::HashSet;
use std::sync::Arc;

use php_value::json::decode_assoc;
use php_value::object::EnumCase;
use php_value::stream::{fclose, fopen};
use php_value::{Key, Object, PhpArray, Thrown, Value};
use php2rs_doctrine_deprecations::Deprecation;
use php2rust_doctrine_orm::query::expr::Join;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use rstest::{fixture, rstest};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Ulid, Uuid};
use symfony_ux_pagination::adapter::cursor_values::uid_string;
use symfony_ux_pagination::adapter::{
    CursorAdapterInterface as _, DoctrineOrmAdapter, LookaheadAdapterInterface as _,
    OffsetAdapterInterface as _, PaginationAdapterInterface as _,
};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorOrder};
use symfony_ux_pagination::exception::{
    INVALID_ARGUMENT_EXCEPTION, RUNTIME_EXCEPTION, UNSUPPORTED_DOCTRINE_QUERY_EXCEPTION,
};

use super::orm_support::{
    AUTHOR, BOOK, CATEGORY, Em, QueryCollector, TICKET, author, book, call, create, date_mutable,
    flush, id_of, ids_of, new_entity, persist, source, ticket,
};
use crate::support::{assert_error, date, list, std_class};

/// `setUp()`'s adapter.
const ADAPTER: DoctrineOrmAdapter = DoctrineOrmAdapter;

/// `Doctrine\ORM\Query\QueryException`.
const QUERY_EXCEPTION: &str = "Doctrine\\ORM\\Query\\QueryException";

/// PHP's `\InvalidArgumentException`.
const PHP_INVALID_ARGUMENT: &str = "InvalidArgumentException";

/// `setUp()`: the entity manager (all four entities) and its query
/// collector.
struct Setup {
    em: Em,
    query_collector: Arc<QueryCollector>,
}

#[fixture]
fn setup() -> Setup {
    let query_collector = Arc::new(QueryCollector::default());
    let em = create(
        &[AUTHOR, BOOK, CATEGORY, TICKET],
        Some(Arc::clone(&query_collector)),
    );
    Setup {
        em,
        query_collector,
    }
}

/// `->select('a')->from(Author::class, 'a')`.
fn authors(query_builder: &mut QueryBuilder) -> Result<&mut QueryBuilder, Thrown> {
    query_builder
        .select(vec![Value::from("a")])?
        .from(AUTHOR, "a", None)
}

/// `->select('b')->from(Book::class, 'b')`.
fn books(query_builder: &mut QueryBuilder) -> Result<&mut QueryBuilder, Thrown> {
    query_builder
        .select(vec![Value::from("b")])?
        .from(BOOK, "b", None)
}

/// `createQueryBuilder()->select('a')->from(Author::class, 'a')`.
fn author_source(em: &Em) -> Value {
    source(em, |query_builder| authors(query_builder).map(drop))
}

/// `createQueryBuilder()->select('b')->from(Book::class, 'b')`.
fn book_source(em: &Em) -> Value {
    source(em, |query_builder| books(query_builder).map(drop))
}

/// `resolveCursorOrder($source, $fields, $direction)`.
fn order(source: &Value, fields: &[&str], direction: &str) -> CursorOrder {
    let fields: Vec<String> = fields.iter().map(|field| (*field).to_owned()).collect();
    ADAPTER
        .resolve_cursor_order(source, Some(&fields), Some(direction))
        .unwrap()
}

/// `$value[$key]`.
fn at(value: &Value, key: &str) -> Value {
    match value {
        Value::Array(array) => array.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `array_keys($value)`.
fn keys(value: &Value) -> Vec<String> {
    match value {
        Value::Array(array) => array
            .keys()
            .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
            .collect(),
        _ => Vec::new(),
    }
}

/// `array_unique($ids)` (in order).
fn unique(ids: &[i64]) -> Vec<i64> {
    let mut seen = HashSet::new();
    ids.iter().copied().filter(|id| seen.insert(*id)).collect()
}

/// `array_intersect($a, $b)` is empty.
fn disjoint(a: &[i64], b: &[i64]) -> bool {
    a.iter().all(|id| !b.contains(id))
}

/// Authors `Author 1` to `Author $count`, flushed.
fn create_authors(em: &Em, count: i64) {
    for i in 1..=count {
        persist(em, &author(&format!("Author {i}")));
    }
    flush(em);
}

/// `$count` authors, each with `$books` books (`Book $j by Author $i`),
/// flushed.
fn create_authors_with_books(em: &Em, count: i64, books: i64) {
    for i in 1..=count {
        let author = author(&format!("Author {i}"));
        for j in 1..=books {
            let book = book(&format!("Book {j} by Author {i}"));
            call(&book, "setAuthor", &[Value::Object(author.clone())]);
            persist(em, &book);
        }
        persist(em, &author);
    }
    flush(em);
}

/// `$item->getTitle()` for each item.
fn titles(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .map(|item| match item {
            Value::Object(book) => call(book, "getTitle", &[]),
            other => panic!("not a book: {other:?}"),
        })
        .collect()
}

#[rstest]
fn testCountUsesDistinctForArbitraryClassJoins(setup: Setup) {
    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?.join(
            BOOK,
            "b",
            Some("WITH"),
            Some(Value::from("b.author = a")),
            None,
        )?;
        Ok(())
    });

    assert_eq!(0, ADAPTER.count(&qb).unwrap());
}

#[rstest]
fn testCountFallsBackToDistinctForNonAssociationJoins(setup: Setup) {
    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?.join("a.name", "x", None, None, None)?;
        Ok(())
    });

    // The join analysis must not block: it falls back to COUNT(DISTINCT)
    // and lets Doctrine reject the invalid DQL itself.
    assert_error(ADAPTER.count(&qb), QUERY_EXCEPTION, "");
}

#[rstest]
fn testCountFallsBackToDistinctForUnresolvableJoinAliases(setup: Setup) {
    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?.join("x.books", "b", None, None, None)?;
        Ok(())
    });

    assert_error(ADAPTER.count(&qb), QUERY_EXCEPTION, "");
}

#[rstest]
fn testSupportsQueryBuilder(setup: Setup) {
    let qb = author_source(&setup.em);

    assert!(ADAPTER.supports(&qb));
    assert!(!ADAPTER.supports(&Value::from("string")));
    assert!(!ADAPTER.supports(&list([])));
    assert!(!ADAPTER.supports(&std_class()));
}

#[rstest]
fn testCursorContextFingerprintsDqlParametersAndApplicationContext(setup: Setup) {
    let query_builder = source(&setup.em, |query_builder| {
        let mut filters = PhpArray::new();
        filters.insert(Key::from("date"), date("2026-07-28 12:34:56.123456+02:00"));
        filters.insert(
            Key::from("backed"),
            Value::Object(
                EnumCase::new(
                    "Symfony\\UX\\Pagination\\Tests\\Adapter\\OrmBackedContext",
                    "Books",
                    Some(Value::from("books")),
                )
                .object(),
            ),
        );
        filters.insert(
            Key::from("unit"),
            Value::Object(
                EnumCase::new(
                    "Symfony\\UX\\Pagination\\Tests\\Adapter\\OrmUnitContext",
                    "Catalog",
                    None,
                )
                .object(),
            ),
        );
        filters.insert(Key::from("scalar"), Value::Bool(true));
        filters.insert(Key::from("null"), Value::Null);
        authors(query_builder)?
            .r#where(vec![Value::from("a.name = :name")])?
            .and_where(vec![Value::from("a.active = :filters")])?
            .set_parameter("name", "Alice", Some("string".into()))
            .set_parameter("filters", Value::Array(filters), None);
        Ok(())
    });

    let context = decode_assoc(
        ADAPTER
            .get_cursor_context(&query_builder, Some("tenant-a"))
            .unwrap()
            .as_bytes(),
        512,
        false,
    )
    .unwrap();

    assert_eq!(
        Value::from(DoctrineOrmAdapter::CLASS),
        at(&context, "adapter")
    );
    assert_eq!(Value::from(AUTHOR), at(&context, "entity"));
    assert_eq!(Value::from("tenant-a"), at(&context, "context"));
    let parameters = at(&context, "parameters");
    assert_eq!(vec!["filters", "name"], keys(&parameters));
    let filters = at(&at(&parameters, "filters"), "value");
    assert_eq!(
        Value::from("2026-07-28 12:34:56.123456+02:00"),
        at(&at(&filters, "date"), "value")
    );
    assert_eq!(Value::from("books"), at(&at(&filters, "backed"), "value"));
    assert_eq!(Value::from("Catalog"), at(&at(&filters, "unit"), "name"));
    assert_eq!(Value::from("string"), at(&at(&parameters, "name"), "type"));

    assert_ne!(
        ADAPTER
            .get_cursor_context(&query_builder, Some("tenant-a"))
            .unwrap(),
        ADAPTER
            .get_cursor_context(&query_builder, Some("tenant-b"))
            .unwrap(),
    );
}

#[rstest]
fn testCursorContextNormalizesMappedEntityIdentifiers(setup: Setup) {
    let author = author("Alice");
    persist(&setup.em, &author);
    flush(&setup.em);

    let parameter = Value::Object(author.clone());
    let query_builder = source(&setup.em, move |query_builder| {
        authors(query_builder)?
            .r#where(vec![Value::from("a = :author")])?
            .set_parameter("author", parameter.clone(), None);
        Ok(())
    });
    let context = decode_assoc(
        ADAPTER
            .get_cursor_context(&query_builder, None)
            .unwrap()
            .as_bytes(),
        512,
        false,
    )
    .unwrap();

    let mut expected = PhpArray::new();
    expected.insert(Key::from("id"), Value::Int(id_of(&Value::Object(author))));
    assert_eq!(
        Value::Array(expected),
        at(
            &at(&at(&at(&context, "parameters"), "author"), "value"),
            "identifier"
        ),
    );
}

#[rstest]
fn testCursorContextRejectsAnUnsavedMappedEntity(setup: Setup) {
    let unsaved = Value::Object(author("Unsaved"));
    let query_builder = source(&setup.em, move |query_builder| {
        authors(query_builder)?.set_parameter("author", unsaved.clone(), None);
        Ok(())
    });

    assert_error(
        ADAPTER.get_cursor_context(&query_builder, None),
        RUNTIME_EXCEPTION,
        "unsaved Doctrine object",
    );
}

#[rstest]
fn testCursorContextRejectsATransientObject(setup: Setup) {
    let query_builder = source(&setup.em, |query_builder| {
        authors(query_builder)?.set_parameter("object", std_class(), None);
        Ok(())
    });

    assert_error(
        ADAPTER.get_cursor_context(&query_builder, None),
        RUNTIME_EXCEPTION,
        "parameter object",
    );
}

#[rstest]
fn testCursorContextRejectsAnUnsupportedParameterType(setup: Setup) {
    let resource = fopen(b"php://memory", b"r").unwrap().unwrap();
    let parameter = Value::Resource(resource.clone());
    let query_builder = source(&setup.em, move |query_builder| {
        authors(query_builder)?.set_parameter("resource", parameter.clone(), None);
        Ok(())
    });

    let result = ADAPTER.get_cursor_context(&query_builder, None);
    fclose(&resource).unwrap();
    assert_error(result, RUNTIME_EXCEPTION, "resource (stream)");
}

#[rstest]
fn testCursorContextRejectsUnsupportedSourcesAndMultipleRoots(setup: Setup) {
    assert_error(
        ADAPTER.get_cursor_context(&list([]), None),
        INVALID_ARGUMENT_EXCEPTION,
        "",
    );

    let query_builder = source(&setup.em, |query_builder| {
        query_builder
            .select(vec![Value::from("a"), Value::from("c")])?
            .from(AUTHOR, "a", None)?
            .from(CATEGORY, "c", None)?;
        Ok(())
    });

    assert_error(
        ADAPTER.get_cursor_context(&query_builder, None),
        RUNTIME_EXCEPTION,
        "one Doctrine root entity",
    );
}

#[rstest]
fn testBasicCountWithoutJoin(setup: Setup) {
    // Create test data
    create_authors(&setup.em, 5);

    let qb = author_source(&setup.em);

    assert_eq!(5, ADAPTER.count(&qb).unwrap());
}

#[rstest]
fn testCountRejectsGroupByWithActionableAlternative(setup: Setup) {
    let qb = source(&setup.em, |query_builder| {
        query_builder
            .select(vec![Value::from("a.name")])?
            .from(AUTHOR, "a", None)?
            .group_by(&["a.name"])?;
        Ok(())
    });

    assert_error(
        ADAPTER.count(&qb),
        UNSUPPORTED_DOCTRINE_QUERY_EXCEPTION,
        "Use total(), lookahead(), or a custom pagination adapter.",
    );
}

#[rstest]
fn testCountRejectsHavingWithActionableAlternative(setup: Setup) {
    let qb = source(&setup.em, |query_builder| {
        query_builder
            .select(vec![Value::from("a.name")])?
            .from(AUTHOR, "a", None)?
            .group_by(&["a.name"])?
            .having(vec![Value::from("COUNT(a.id) > 1")])?;
        Ok(())
    });

    assert_error(ADAPTER.count(&qb), UNSUPPORTED_DOCTRINE_QUERY_EXCEPTION, "");
}

#[rstest]
fn testBasicSlice(setup: Setup) {
    // Create test data
    create_authors(&setup.em, 20);

    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?.order_by("a.id", Some("ASC".into()))?;
        Ok(())
    });

    let results = ADAPTER.slice(&qb, 0, 5).unwrap();
    assert_eq!(5, results.len());

    let results = ADAPTER.slice(&qb, 5, 5).unwrap();
    assert_eq!(5, results.len());

    let results = ADAPTER.slice(&qb, 15, 10).unwrap();
    assert_eq!(5, results.len()); // Only 5 left
}

#[rstest]
fn testCursorOrderUsesSortDirectionWhereDoctrineDeprecatesAString(setup: Setup) {
    create_authors(&setup.em, 3);

    let qb = author_source(&setup.em);
    let order = CursorOrder::by_fields(&["id"], "DESC").unwrap();

    Deprecation::enable_tracking_deprecations();

    let forward = ADAPTER.slice_with_cursor(&qb, None, 2, &order).unwrap();
    let backward = ADAPTER
        .slice_with_cursor(
            &qb,
            Some(&CursorBoundary::backward(vec![Value::Int(1)])),
            2,
            &order,
        )
        .unwrap();

    assert_eq!(
        0,
        Deprecation::count("https://github.com/doctrine/orm/issues/11313")
    );
    Deprecation::disable();

    assert_eq!(vec![3, 2], ids_of(&forward.items));
    assert_eq!(vec![3, 2], ids_of(&backward.items));
}

#[rstest]
fn testSliceWithToOneJoinExecutesOneQuery(setup: Setup) {
    let author = author("Author");
    persist(&setup.em, &author);

    for i in 1..=8 {
        let book = book(&format!("Book {i}"));
        call(&book, "setAuthor", &[Value::Object(author.clone())]);
        persist(&setup.em, &book);
    }
    flush(&setup.em);

    let qb = source(&setup.em, |query_builder| {
        query_builder
            .select(vec![Value::from("b"), Value::from("a")])?
            .from(BOOK, "b", None)?
            .left_join("b.author", "a", None, None, None)?
            .order_by("b.id", Some("ASC".into()))?;
        Ok(())
    });

    setup.query_collector.reset();
    let results = ADAPTER.slice(&qb, 0, 5).unwrap();

    assert_eq!(5, results.len());
    assert_eq!(1, setup.query_collector.queries().len());
}

#[rstest]
fn testCountWithToOneJoinDoesNotUseDistinct(setup: Setup) {
    let author = author("Author");
    persist(&setup.em, &author);

    for i in 1..=5 {
        let book = book(&format!("Book {i}"));
        call(&book, "setAuthor", &[Value::Object(author.clone())]);
        persist(&setup.em, &book);
    }
    flush(&setup.em);

    let qb = source(&setup.em, |query_builder| {
        books(query_builder)?.left_join("b.author", "a", None, None, None)?;
        Ok(())
    });

    setup.query_collector.reset();

    assert_eq!(5, ADAPTER.count(&qb).unwrap());
    let queries = setup.query_collector.queries();
    assert_eq!(1, queries.len());
    assert!(!queries[0].to_uppercase().contains("DISTINCT"));
}

/// Persists an active Alice and Bob and an inactive Carol.
fn persist_active_authors(em: &Em) -> Vec<Object> {
    [("Alice", true), ("Bob", true), ("Carol", false)]
        .into_iter()
        .map(|(name, active)| {
            let author = author(name);
            call(&author, "setActive", &[Value::Bool(active)]);
            persist(em, &author);
            author
        })
        .collect()
}

#[rstest]
fn testCountUnbindsParametersOnlyUsedBySelect(setup: Setup) {
    for author in persist_active_authors(&setup.em) {
        for (title, price) in [("Cheap book", 5.0), ("Expensive book", 50.0)] {
            let book = book(title);
            call(&book, "setPrice", &[Value::Float(price)]);
            call(&book, "setAuthor", &[Value::Object(author.clone())]);
            persist(&setup.em, &book);
        }
    }
    flush(&setup.em);

    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?
            .add_select(vec![Value::from(
                format!("(SELECT COUNT(b.id) FROM {BOOK} b WHERE b.author = a AND b.price > :minPrice) AS expensiveBooks").as_str(),
            )])
            ?.r#where(vec![Value::from("a.active = :active")])?
            .set_parameter("minPrice", 10, None)
            .set_parameter("active", true, None);
        Ok(())
    });

    assert_eq!(2, ADAPTER.count(&qb).unwrap());
}

#[rstest]
fn testCountUnbindsParametersOnlyUsedByOrderBy(setup: Setup) {
    create_authors(&setup.em, 3);

    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?
            .order_by("CASE WHEN a.name = :pinned THEN 0 ELSE 1 END", None)?
            .add_order_by("a.id", None)?
            .set_parameter("pinned", "Bob", None);
        Ok(())
    });

    assert_eq!(3, ADAPTER.count(&qb).unwrap());
}

#[rstest]
fn testCountUnbindsPositionalParametersOnlyUsedBySelect(setup: Setup) {
    persist_active_authors(&setup.em);
    flush(&setup.em);

    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?
            .add_select(vec![Value::from(
                "CASE WHEN a.name = ?1 THEN 0 ELSE 1 END AS HIDDEN pinnedFirst",
            )])?
            .r#where(vec![Value::from("a.active = ?2")])?
            .set_parameter(1, "Bob", None)
            .set_parameter(2, true, None);
        Ok(())
    });

    assert_eq!(2, ADAPTER.count(&qb).unwrap());
}

/// Test COUNT with one-to-many JOIN.
///
/// This is a tricky case because:
/// - An author with 3 books appears 3 times in the result set after JOIN
/// - Without DISTINCT, COUNT would return 15 (5 authors × 3 books each)
/// - With DISTINCT, COUNT correctly returns 5 (unique authors)
#[rstest]
fn testCountWithOneToManyJoin(setup: Setup) {
    // Create 5 authors, each with 3 books
    create_authors_with_books(&setup.em, 5, 3);

    // Query authors with JOIN to books
    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?.join("a.books", "b", None, None, None)?;
        Ok(())
    });

    // Should count distinct authors, not the joined result rows
    // Expected: 5 authors (not 15 which would be the joined rows)
    setup.query_collector.reset();

    assert_eq!(5, ADAPTER.count(&qb).unwrap());
    let queries = setup.query_collector.queries();
    assert_eq!(1, queries.len());
    assert!(queries[0].to_uppercase().contains("DISTINCT"));
}

/// Test COUNT with many-to-many JOIN.
///
/// This tests the scenario where books have multiple categories and
/// categories have multiple books.
#[rstest]
fn testCountWithManyToManyJoin(setup: Setup) {
    // Create categories
    let fiction = new_entity(CATEGORY);
    call(&fiction, "setName", &[Value::from("Fiction")]);
    persist(&setup.em, &fiction);

    let sci_fi = new_entity(CATEGORY);
    call(&sci_fi, "setName", &[Value::from("Sci-Fi")]);
    persist(&setup.em, &sci_fi);

    // Create books with multiple categories
    for i in 1..=10 {
        let author = author(&format!("Author {i}"));
        persist(&setup.em, &author);

        let book = book(&format!("Book {i}"));
        call(&book, "setAuthor", &[Value::Object(author)]);
        call(&book, "addCategory", &[Value::Object(fiction.clone())]);

        if i % 2 == 0 {
            call(&book, "addCategory", &[Value::Object(sci_fi.clone())]); // Even books are also Sci-Fi
        }

        persist(&setup.em, &book);
    }
    flush(&setup.em);

    // Query books with JOIN to categories
    let qb = source(&setup.em, |query_builder| {
        books(query_builder)?.join("b.categories", "c", None, None, None)?;
        Ok(())
    });

    // Should count distinct books, not the joined result rows
    // Expected: 10 books (not 15 which would be 10 + 5 with double category)
    assert_eq!(10, ADAPTER.count(&qb).unwrap());
}

/// Test slice with JOIN to ensure data integrity.
///
/// When slicing with JOINs, we need to ensure that:
/// - Pagination works correctly
/// - The same entity doesn't appear multiple times due to JOIN
#[rstest]
fn testSliceWithJoin(setup: Setup) {
    // Create authors with books
    create_authors_with_books(&setup.em, 10, 3);

    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?
            .join("a.books", "b", None, None, None)?
            .order_by("a.id", Some("ASC".into()))?;
        Ok(())
    });

    // First page: should get first 5 authors (not duplicate rows)
    let results = ADAPTER.slice(&qb, 0, 5);

    // Note: Without DISTINCT in the select, we might get duplicate authors
    // This is a known issue with Doctrine pagination
    // The actual behavior depends on Doctrine's result handling
    assert!(results.is_ok());
}

#[rstest]
fn testSliceWithFetchJoinCollectionReturnsCompleteRootEntities(setup: Setup) {
    create_authors_with_books(&setup.em, 8, 3);

    let qb = source(&setup.em, |query_builder| {
        query_builder
            .select(vec![Value::from("a"), Value::from("b")])?
            .from(AUTHOR, "a", None)?
            .left_join("a.books", "b", None, None, None)?
            .order_by("a.id", Some("ASC".into()))?;
        Ok(())
    });

    setup.query_collector.reset();
    let results = ADAPTER.slice(&qb, 0, 5).unwrap();

    assert_eq!(5, results.len());
    assert_eq!(5, unique(&ids_of(&results)).len());
    assert_eq!(2, setup.query_collector.queries().len());
}

/// Test lookahead pagination with JOINs.
#[rstest]
fn testLookaheadWithJoin(setup: Setup) {
    // Create test data
    create_authors_with_books(&setup.em, 25, 2);

    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?
            .join("a.books", "b", None, None, None)?
            .order_by("a.id", Some("ASC".into()))?;
        Ok(())
    });

    // `assertIsArray($items)` and `assertIsBool($hasMore)` hold by type.
    assert!(ADAPTER.slice_with_lookahead(&qb, 0, 10).is_ok());
}

/// Test cursor-based pagination.
#[rstest]
fn testCursorPagination(setup: Setup) {
    // Create test data
    create_authors(&setup.em, 20);

    let qb = author_source(&setup.em);
    let order = order(&qb, &["id"], "ASC");

    // First page (no cursor)
    let result = ADAPTER.slice_with_cursor(&qb, None, 10, &order).unwrap();

    assert_eq!(10, result.items.len());
    assert!(result.has_next);
    assert!(result.next.is_some());
}

#[rstest]
fn testCursorDoesNotOverwriteApplicationParameters(setup: Setup) {
    create_authors(&setup.em, 12);

    let query_builder = source(&setup.em, |query_builder| {
        authors(query_builder)?
            .r#where(vec![Value::from("a.id > :ux_pagination_cursor_0")])?
            .set_parameter("ux_pagination_cursor_0", 8, None);
        Ok(())
    });
    let order = order(&query_builder, &["id"], "ASC");

    let result = ADAPTER
        .slice_with_cursor(
            &query_builder,
            Some(&CursorBoundary::new(vec![Value::Int(3)])),
            2,
            &order,
        )
        .unwrap();

    assert_eq!(vec![9, 10], ids_of(&result.items));
}

/// Test cursor pagination with JOINs.
///
/// Note: JOIN queries with cursor pagination can have tricky behavior due to
/// duplicate rows. This test verifies basic functionality works without errors.
/// For precise pagination with JOINs, consider using DISTINCT in your query
/// or using lookahead pagination.
#[rstest]
fn testCursorPaginationWithJoin(setup: Setup) {
    // Create authors with books
    create_authors_with_books(&setup.em, 15, 2);

    let qb = source(&setup.em, |query_builder| {
        query_builder
            .select(vec![Value::from("DISTINCT a")])?
            .from(AUTHOR, "a", None)?
            .join("a.books", "b", None, None, None)?;
        Ok(())
    });
    let order = order(&qb, &["id"], "ASC");

    let result = ADAPTER.slice_with_cursor(&qb, None, 5, &order).unwrap();

    assert_eq!(5, result.items.len());
}

#[rstest]
fn testCountThrowsForNonQueryBuilder() {
    assert_error(
        ADAPTER.count(&Value::from("not a query builder")),
        PHP_INVALID_ARGUMENT,
        "Source must be a Doctrine ORM QueryBuilder.",
    );
}

#[rstest]
fn testCountRejectsMultipleRootEntities(setup: Setup) {
    let query_builder = source(&setup.em, |query_builder| {
        query_builder
            .select(vec![Value::from("a"), Value::from("c")])?
            .from(AUTHOR, "a", None)?
            .from(CATEGORY, "c", None)?;
        Ok(())
    });

    assert_error(
        ADAPTER.count(&query_builder),
        UNSUPPORTED_DOCTRINE_QUERY_EXCEPTION,
        "multiple root aliases",
    );
}

#[rstest]
fn testSliceThrowsForNonQueryBuilder() {
    assert_error(
        ADAPTER.slice(&Value::from("not a query builder"), 0, 10),
        PHP_INVALID_ARGUMENT,
        "Source must be a Doctrine ORM QueryBuilder.",
    );
}

#[rstest]
fn testLookaheadThrowsForNonQueryBuilder() {
    assert_error(
        ADAPTER.slice_with_lookahead(&Value::from("not a query builder"), 0, 10),
        INVALID_ARGUMENT_EXCEPTION,
        "Source must be a Doctrine ORM QueryBuilder.",
    );
}

#[rstest]
fn testCursorThrowsForNonQueryBuilder() {
    assert_error(
        ADAPTER.slice_with_cursor(
            &Value::from("not a query builder"),
            None,
            10,
            &CursorOrder::by_fields(&["id"], "ASC").unwrap(),
        ),
        INVALID_ARGUMENT_EXCEPTION,
        "Source must be a Doctrine ORM QueryBuilder.",
    );
}

#[rstest]
fn testCursorFieldResolutionRejectsNonQueryBuilders() {
    assert_error(
        ADAPTER.resolve_cursor_fields(&list([]), &Value::from("id")),
        INVALID_ARGUMENT_EXCEPTION,
        "Source must be a Doctrine ORM QueryBuilder.",
    );
}

#[rstest]
fn testCursorFieldsMustBeNonEmptyStrings(setup: Setup) {
    let query_builder = author_source(&setup.em);

    assert_error(
        ADAPTER.resolve_cursor_fields(&query_builder, &list([])),
        INVALID_ARGUMENT_EXCEPTION,
        "Cursor fields must be non-empty strings.",
    );
}

#[rstest]
fn testCursorOrderMustBeExplicit(setup: Setup) {
    let query_builder = author_source(&setup.em);

    assert_error(
        ADAPTER.resolve_cursor_order(&query_builder, None, None),
        INVALID_ARGUMENT_EXCEPTION,
        "requires an explicit orderBy()",
    );
}

#[rstest]
fn testCursorRejectsAnOpaqueOrder(setup: Setup) {
    let query_builder = author_source(&setup.em);

    assert_error(
        ADAPTER.slice_with_cursor(
            &query_builder,
            None,
            10,
            &CursorOrder::by_identity("remote-order").unwrap(),
        ),
        INVALID_ARGUMENT_EXCEPTION,
        "requires a field-based cursor order",
    );
}

#[rstest]
fn testCursorRejectsInvalidDirection(setup: Setup) {
    let query_builder = author_source(&setup.em);

    assert_error(
        ADAPTER.resolve_cursor_order(&query_builder, Some(&["id".to_owned()]), Some("sideways")),
        INVALID_ARGUMENT_EXCEPTION,
        "direction must be \"ASC\" or \"DESC\"",
    );
}

#[rstest]
fn testCursorRejectsMissingFromClause(setup: Setup) {
    let query_builder = source(&setup.em, |query_builder| {
        query_builder.select(vec![Value::from("1")])?;
        Ok(())
    });

    assert_error(
        ADAPTER.resolve_cursor_order(&query_builder, Some(&["id".to_owned()]), Some("ASC")),
        RUNTIME_EXCEPTION,
        "QueryBuilder has no FROM clause.",
    );
}

#[rstest]
fn testCursorRejectsUnknownField(setup: Setup) {
    let query_builder = author_source(&setup.em);

    assert_error(
        ADAPTER.resolve_cursor_order(&query_builder, Some(&["unknown".to_owned()]), Some("ASC")),
        INVALID_ARGUMENT_EXCEPTION,
        "Invalid cursor field \"unknown\"",
    );
}

/// Test that COUNT works with WHERE clauses.
#[rstest]
fn testCountWithWhereClause(setup: Setup) {
    // Create test data
    for i in 1..=10 {
        let author = author(&format!("Author {i}"));
        call(&author, "setActive", &[Value::Bool(i <= 5)]); // Only first 5 are active
        persist(&setup.em, &author);
    }
    flush(&setup.em);

    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?
            .r#where(vec![Value::from("a.active = :active")])?
            .set_parameter("active", true, None);
        Ok(())
    });

    assert_eq!(5, ADAPTER.count(&qb).unwrap());
}

/// Test COUNT with complex WHERE and JOIN.
#[rstest]
fn testCountWithWhereAndJoin(setup: Setup) {
    // Create authors, some active and some not
    for i in 1..=10 {
        let author = author(&format!("Author {i}"));
        call(&author, "setActive", &[Value::Bool(i <= 5)]); // Only first 5 are active

        // Each author has 2 books
        for j in 1..=2 {
            let book = book(&format!("Book {j} by Author {i}"));
            call(&book, "setAuthor", &[Value::Object(author.clone())]);
            persist(&setup.em, &book);
        }

        persist(&setup.em, &author);
    }
    flush(&setup.em);

    let qb = source(&setup.em, |query_builder| {
        authors(query_builder)?
            .join("a.books", "b", None, None, None)?
            .r#where(vec![Value::from("a.active = :active")])?
            .set_parameter("active", true, None);
        Ok(())
    });

    // Should count 5 active authors (with DISTINCT)
    assert_eq!(5, ADAPTER.count(&qb).unwrap());
}

/// Test single-field cursor pagination (backward compatibility).
#[rstest]
fn testSingleFieldCursorPagination(setup: Setup) {
    // Create test data with sequential IDs
    create_authors(&setup.em, 20);

    let qb = author_source(&setup.em);
    let order = order(&qb, &["id"], "ASC");

    // First page (no cursor)
    let result = ADAPTER.slice_with_cursor(&qb, None, 5, &order).unwrap();

    assert_eq!(5, result.items.len());
    assert!(result.has_next);
    assert!(result.next.is_some());
    assert!(result.previous.is_none());

    // Second page using nextCursor
    let result2 = ADAPTER
        .slice_with_cursor(&qb, result.next.as_ref(), 5, &order)
        .unwrap();

    assert_eq!(5, result2.items.len());
    assert!(result2.has_next);
    assert!(result2.next.is_some());

    // Verify no overlaps between pages
    assert!(
        disjoint(&ids_of(&result.items), &ids_of(&result2.items)),
        "Pages should not have overlapping items"
    );
}

/// Test backward navigation: the previousCursor of page 2 must
/// return the items of page 1, in display order.
#[rstest]
fn testCursorBackwardNavigationReturnsPreviousPage(setup: Setup) {
    create_authors(&setup.em, 20);

    let qb = author_source(&setup.em);
    let order = order(&qb, &["id"], "ASC");

    let page1 = ADAPTER.slice_with_cursor(&qb, None, 5, &order).unwrap();
    let page2 = ADAPTER
        .slice_with_cursor(&qb, page1.next.as_ref(), 5, &order)
        .unwrap();

    assert!(page2.previous.is_some());

    let back = ADAPTER
        .slice_with_cursor(&qb, page2.previous.as_ref(), 5, &order)
        .unwrap();

    assert_eq!(
        ids_of(&page1.items),
        ids_of(&back.items),
        "Backward navigation must return the previous page in display order"
    );
    assert!(back.previous.is_none(), "First page has no previous page");
    assert!(back.next.is_some());

    // Going forward again returns page 2
    let forward_again = ADAPTER
        .slice_with_cursor(&qb, back.next.as_ref(), 5, &order)
        .unwrap();
    assert_eq!(ids_of(&page2.items), ids_of(&forward_again.items));
}

/// Test backward navigation from a middle page keeps a previousCursor.
#[rstest]
fn testCursorBackwardNavigationFromMiddlePage(setup: Setup) {
    create_authors(&setup.em, 20);

    let qb = author_source(&setup.em);
    let order = order(&qb, &["id"], "ASC");

    let page1 = ADAPTER.slice_with_cursor(&qb, None, 5, &order).unwrap();
    let page2 = ADAPTER
        .slice_with_cursor(&qb, page1.next.as_ref(), 5, &order)
        .unwrap();
    let page3 = ADAPTER
        .slice_with_cursor(&qb, page2.next.as_ref(), 5, &order)
        .unwrap();

    let back = ADAPTER
        .slice_with_cursor(&qb, page3.previous.as_ref(), 5, &order)
        .unwrap();

    assert_eq!(ids_of(&page2.items), ids_of(&back.items));
    assert!(back.previous.is_some(), "Page 1 still exists before page 2");
}

/// Books priced `$prices`, each with its own author, flushed.
fn create_priced_books(em: &Em, prices: &[f64]) {
    for (i, price) in prices.iter().enumerate() {
        let author = author(&format!("Author {}", i + 1));
        persist(em, &author);

        let book = book(&format!("Book {}", i + 1));
        call(&book, "setPrice", &[Value::Float(*price)]);
        call(&book, "setAuthor", &[Value::Object(author)]);
        persist(em, &book);
    }
    flush(em);
}

/// Test composite cursor with 2 fields (price, id).
///
/// This tests the critical case where sorting by a non-unique field
/// (price) could cause duplicates or skips. Using a composite cursor
/// with ID as tie-breaker ensures deterministic ordering.
#[rstest]
fn testCompositeCursorWithTwoFields(setup: Setup) {
    // Create books with duplicate prices
    create_priced_books(
        &setup.em,
        &[10.0, 10.0, 10.0, 20.0, 20.0, 30.0, 30.0, 30.0, 40.0, 50.0],
    );

    let qb = book_source(&setup.em);
    let order = order(&qb, &["price", "id"], "ASC");

    // First page with composite cursor
    let result = ADAPTER.slice_with_cursor(&qb, None, 3, &order).unwrap();

    assert_eq!(3, result.items.len());
    assert!(result.has_next);
    assert!(result.next.is_some());

    // Verify first page has books with price 10.0
    for book in &result.items {
        let Value::Object(book) = book else {
            panic!("not a book: {book:?}");
        };
        assert_eq!(Value::Float(10.0), call(book, "getPrice", &[]));
    }

    // Second page
    let result2 = ADAPTER
        .slice_with_cursor(&qb, result.next.as_ref(), 3, &order)
        .unwrap();

    assert_eq!(3, result2.items.len());
    assert!(result2.has_next);

    // Verify ordering and no duplicates
    let first_ids = ids_of(&result.items);
    let second_ids = ids_of(&result2.items);
    assert!(
        disjoint(&first_ids, &second_ids),
        "Pages should not have overlapping items"
    );

    // Third page
    let result3 = ADAPTER
        .slice_with_cursor(&qb, result2.next.as_ref(), 3, &order)
        .unwrap();

    assert_eq!(3, result3.items.len());
    assert!(result3.has_next);

    // Collect all IDs across all pages
    let all_ids = [first_ids, second_ids, ids_of(&result3.items)].concat();

    // Verify no duplicates across all pages
    assert_eq!(9, all_ids.len());
    assert_eq!(9, unique(&all_ids).len());
}

#[rstest]
fn testSingleNonUniqueCursorFieldAutomaticallyUsesIdentifierTieBreaker(setup: Setup) {
    for name in [
        "Alice", "Alice", "Alice", "Bob", "Bob", "Charlie", "Charlie", "Charlie",
    ] {
        persist(&setup.em, &author(name));
    }
    flush(&setup.em);

    let qb = author_source(&setup.em);
    let order = order(&qb, &["name"], "ASC");

    let mut seen_ids = Vec::new();
    let mut cursor: Option<CursorBoundary> = None;

    loop {
        let result = ADAPTER
            .slice_with_cursor(&qb, cursor.as_ref(), 2, &order)
            .unwrap();
        seen_ids.extend(ids_of(&result.items));
        cursor = result.next;
        if cursor.is_none() {
            break;
        }
    }

    assert_eq!(8, seen_ids.len());
    assert_eq!(8, unique(&seen_ids).len());
}

/// Test composite cursor with DESC direction.
#[rstest]
fn testCompositeCursorWithDescDirection(setup: Setup) {
    // Create books with prices in ascending order
    let prices: Vec<f64> = (1..=10).map(|i| f64::from(i * 10)).collect();
    create_priced_books(&setup.em, &prices);

    let qb = book_source(&setup.em);
    let order = order(&qb, &["price", "id"], "DESC");

    // First page with DESC order
    let result = ADAPTER.slice_with_cursor(&qb, None, 3, &order).unwrap();

    assert_eq!(3, result.items.len());
    assert!(result.has_next);

    // Verify DESC ordering - highest prices first
    let Value::Object(first_book) = &result.items[0] else {
        panic!("not a book");
    };
    assert_eq!(Value::Float(100.0), call(first_book, "getPrice", &[]));

    // Second page
    let result2 = ADAPTER
        .slice_with_cursor(&qb, result.next.as_ref(), 3, &order)
        .unwrap();

    assert_eq!(3, result2.items.len());
    assert!(result2.has_next);

    // Verify no overlaps
    assert!(disjoint(&ids_of(&result.items), &ids_of(&result2.items)));
}

/// Test composite cursor with 3 fields.
#[rstest]
fn testCompositeCursorWithThreeFields(setup: Setup) {
    // Create authors with duplicate names for testing
    for name in ["Alice", "Alice", "Alice", "Bob", "Bob", "Charlie"] {
        persist(&setup.em, &author(name));
    }
    flush(&setup.em);

    let qb = author_source(&setup.em);
    let order = order(&qb, &["name", "active", "id"], "ASC");

    // Use composite cursor with 3 fields: [name, active, id]
    let result = ADAPTER.slice_with_cursor(&qb, None, 2, &order).unwrap();

    assert_eq!(2, result.items.len());
    assert!(result.has_next);
    assert!(result.next.is_some());

    // Second page
    let result2 = ADAPTER
        .slice_with_cursor(&qb, result.next.as_ref(), 2, &order)
        .unwrap();

    assert_eq!(2, result2.items.len());
    assert!(result2.has_next);

    // Verify no duplicates
    assert!(disjoint(&ids_of(&result.items), &ids_of(&result2.items)));
}

/// Test encoding and decoding of composite cursors.
#[rstest]
fn testCompositeCursorBoundaryRoundTrip(setup: Setup) {
    // Create test data
    let prices: Vec<f64> = (1..=5).map(|i| f64::from(i * 10)).collect();
    create_priced_books(&setup.em, &prices);

    let qb = book_source(&setup.em);
    let order = order(&qb, &["price", "id"], "ASC");

    // Get first page
    let result = ADAPTER.slice_with_cursor(&qb, None, 2, &order).unwrap();

    let next = result.next.expect("a next cursor");

    assert_eq!(2, next.values.len());

    // Use the cursor for next page - should work without errors
    let result2 = ADAPTER
        .slice_with_cursor(&qb, Some(&next), 2, &order)
        .unwrap();
    assert_ne!(0, result2.items.len());
}

#[rstest]
fn testCursorAcceptsNullableScalarField(setup: Setup) {
    let order = order(&book_source(&setup.em), &["rating"], "ASC");

    assert_eq!(["rating", "id"], order.get_fields().unwrap()[..]);
}

#[rstest]
fn testCursorAcceptsFieldOfSingleValuedAssociation(setup: Setup) {
    let order = order(&book_source(&setup.em), &["author.name"], "ASC");

    assert_eq!(["author.name", "id"], order.get_fields().unwrap()[..]);
}

#[rstest]
#[case::collection_valued_association(
    "categories.name",
    "\"categories\" is not a single-valued association of \"Symfony\\UX\\Pagination\\Tests\\Fixtures\\Entity\\Book\""
)]
#[case::unknown_association(
    "publisher.name",
    "\"publisher\" is not a single-valued association of \"Symfony\\UX\\Pagination\\Tests\\Fixtures\\Entity\\Book\""
)]
#[case::unmapped_field_of_the_association(
    "author.missing",
    "Invalid cursor field \"author.missing\""
)]
#[case::association_itself("author", "Invalid cursor field \"author\"")]
fn testCursorRejectsInvalidAssociationPath(
    setup: Setup,
    #[case] field: &str,
    #[case] message: &str,
) {
    assert_error(
        ADAPTER.resolve_cursor_order(
            &book_source(&setup.em),
            Some(&[field.to_owned()]),
            Some("ASC"),
        ),
        INVALID_ARGUMENT_EXCEPTION,
        message,
    );
}

/// `new Book()->setTitle($title)->setAuthor($author)`, persisted.
fn persist_book(em: &Em, title: &str, author: &Object) {
    let book = book(title);
    call(&book, "setAuthor", &[Value::Object(author.clone())]);
    persist(em, &book);
}

#[rstest]
fn testCursorFieldReusesTheJoinOfTheQuery(setup: Setup) {
    let author = author("Ann");
    persist(&setup.em, &author);
    persist_book(&setup.em, "Book", &author);
    flush(&setup.em);

    let qb = source(&setup.em, |query_builder| {
        books(query_builder)?.inner_join("b.author", "a", None, None, None)?;
        Ok(())
    });
    let order = order(&qb, &["author.name"], "ASC");

    setup.query_collector.reset();
    ADAPTER.slice_with_cursor(&qb, None, 10, &order).unwrap();

    let queries = setup.query_collector.queries();
    assert_eq!(1, queries.len());
    assert_eq!(1, queries[0].to_uppercase().matches(" JOIN ").count());
}

#[rstest]
fn testCursorFieldDoesNotReuseAJoinWithACondition(setup: Setup) {
    let [zed, ann] = ["Zed", "Ann"].map(author);
    persist(&setup.em, &zed);
    persist(&setup.em, &ann);
    persist_book(&setup.em, "Book 1", &zed);
    persist_book(&setup.em, "Book 2", &ann);
    flush(&setup.em);

    let qb = source(&setup.em, |query_builder| {
        books(query_builder)?.left_join(
            "b.author",
            "a",
            Some(Join::WITH),
            Some(Value::from("a.name LIKE 'A%'")),
            None,
        )?;
        Ok(())
    });
    let order = order(&qb, &["author.name"], "ASC");

    let mut ids = Vec::new();
    let mut boundary = None;
    loop {
        let slice = ADAPTER
            .slice_with_cursor(&qb, boundary.as_ref(), 1, &order)
            .unwrap();
        ids.extend(ids_of(&slice.items));
        boundary = slice.next;
        if !slice.has_next || boundary.is_none() {
            break;
        }
    }

    assert_eq!(vec![2, 1], ids);
}

#[rstest]
fn testCursorRejectsUnsupportedDoctrineFieldTypes(setup: Setup) {
    let query_builder = book_source(&setup.em);
    let order = order(&query_builder, &["metadata"], "ASC");

    assert_error(
        ADAPTER.slice_with_cursor(
            &query_builder,
            Some(&CursorBoundary::new(vec![Value::from("{}"), Value::Int(1)])),
            10,
            &order,
        ),
        INVALID_ARGUMENT_EXCEPTION,
        "Doctrine type \"json\" of cursor field \"metadata\" is not supported.",
    );
}

#[rstest]
fn testCursorNormalizesValidDateValues(setup: Setup) {
    let query_builder = book_source(&setup.em);
    let order = order(&query_builder, &["publishedAt"], "ASC");

    let result = ADAPTER
        .slice_with_cursor(
            &query_builder,
            Some(&CursorBoundary::new(vec![
                Value::from("1999-01-01T00:00:00+00:00"),
                Value::Int(0),
            ])),
            10,
            &order,
        )
        .unwrap();

    assert_eq!(0, result.items.len());
}

/// Non-regression test for cursor pagination on a Doctrine
/// `DATETIMETZ_MUTABLE` column.
///
/// Doctrine's built-in `DateTimeTzType` only accepts `\DateTime` instances,
/// so the cursor value must not be normalized to `\DateTimeImmutable` for
/// this type, otherwise binding the parameter fails with: "Could not
/// convert PHP value of type `DateTimeImmutable` to type
/// `Doctrine\DBAL\Types\DateTimeTzType`".
#[rstest]
fn testCursorPaginationWithMutableDatetimeTzField(setup: Setup) {
    for i in 1..=6 {
        let book = book(&format!("Book {i}"));
        call(&book, "setPrice", &[Value::Float(10.0)]);
        call(
            &book,
            "setUpdatedAt",
            &[date_mutable(&format!("2020-01-0{i}T00:00:00+00:00"))],
        );
        persist(&setup.em, &book);
    }
    flush(&setup.em);

    let qb = book_source(&setup.em);
    let order = order(&qb, &["updatedAt"], "ASC");

    let page1 = ADAPTER.slice_with_cursor(&qb, None, 3, &order).unwrap();

    assert_eq!(3, page1.items.len());
    assert!(page1.has_next);
    assert!(page1.next.is_some());

    // This second call exercises the DATETIMETZ_MUTABLE cursor value normalization:
    // it fails before the fix, because the value is bound as a \DateTimeImmutable.
    let page2 = ADAPTER
        .slice_with_cursor(&qb, page1.next.as_ref(), 3, &order)
        .unwrap();

    assert_eq!(3, page2.items.len());

    let first_titles = titles(&page1.items);
    let second_titles = titles(&page2.items);
    assert!(
        first_titles
            .iter()
            .all(|title| !second_titles.contains(title)),
        "Pages should not have overlapping items"
    );
}

#[rstest]
fn testCursorRejectsInvalidDateValues(setup: Setup) {
    let query_builder = book_source(&setup.em);
    let order = order(&query_builder, &["publishedAt"], "ASC");

    assert_error(
        ADAPTER.slice_with_cursor(
            &query_builder,
            Some(&CursorBoundary::new(vec![
                Value::from("not-a-date"),
                Value::Int(1),
            ])),
            10,
            &order,
        ),
        INVALID_ARGUMENT_EXCEPTION,
        "Invalid date cursor value for field \"publishedAt\".",
    );
}

/// `createQueryBuilder()->select('t')->from(Ticket::class, 't')`.
fn ticket_source(em: &Em) -> Value {
    source(em, |query_builder| {
        query_builder
            .select(vec![Value::from("t")])?
            .from(TICKET, "t", None)?;
        Ok(())
    })
}

/// `persistTickets($count)`: their ids.
fn persist_tickets(em: &Em, count: usize) -> Vec<String> {
    let ids = (0..count)
        .map(|_| {
            let id = Uuid::v7().unwrap();
            persist(em, &ticket(id.clone(), Ulid::new(None).unwrap()));
            id.to_string()
        })
        .collect();
    flush(em);
    em.clear().unwrap();

    ids
}

/// `$ticket->$getter()->toString()` of each ticket.
fn ticket_uids(tickets: &[Value], getter: &str) -> Vec<String> {
    tickets
        .iter()
        .map(|ticket| {
            let uid = call(ticket.as_object().unwrap(), getter, &[]);
            uid_string(uid.as_object().unwrap())
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[rstest]
fn testCursorPaginationWithUuidIdentifier(setup: Setup) {
    let mut ids = persist_tickets(&setup.em, 7);
    ids.sort_unstable();

    let qb = ticket_source(&setup.em);
    let order = order(&qb, &["id"], "ASC");
    let slice = |boundary: Option<&CursorBoundary>| {
        ADAPTER.slice_with_cursor(&qb, boundary, 3, &order).unwrap()
    };

    let page1 = slice(None);
    let page2 = slice(page1.next.as_ref());
    let page3 = slice(page2.next.as_ref());

    assert_eq!(ids[..3], ticket_uids(&page1.items, "getId"));
    assert_eq!(ids[3..6], ticket_uids(&page2.items, "getId"));
    assert_eq!(ids[6..], ticket_uids(&page3.items, "getId"));
    assert!(!page3.has_next);
    assert!(matches!(page1.next.unwrap().values[0], Value::String(_)));

    let back = slice(page2.previous.as_ref());
    assert_eq!(ids[..3], ticket_uids(&back.items, "getId"));
}

#[rstest]
fn testCursorPaginationWithUlidField(setup: Setup) {
    persist_tickets(&setup.em, 5);

    let qb = ticket_source(&setup.em);
    let order = order(&qb, &["reference"], "DESC");
    let slice = |boundary: Option<&CursorBoundary>| {
        ADAPTER.slice_with_cursor(&qb, boundary, 2, &order).unwrap()
    };

    let page1 = slice(None);
    let page2 = slice(page1.next.as_ref());
    let page3 = slice(page2.next.as_ref());

    let references = [&page1, &page2, &page3]
        .iter()
        .flat_map(|page| ticket_uids(&page.items, "getReference"))
        .collect::<Vec<_>>();

    assert_eq!(5, references.len());
    assert!(references.is_sorted_by(|a, b| a > b), "{references:?}");
    assert!(!page3.has_next);
}

#[rstest]
fn testCursorRejectsInvalidUidValues(setup: Setup) {
    let qb = ticket_source(&setup.em);
    let order = order(&qb, &["id"], "ASC");

    assert_error(
        ADAPTER.slice_with_cursor(
            &qb,
            Some(&CursorBoundary::new(vec![Value::from("not-a-uuid")])),
            10,
            &order,
        ),
        INVALID_ARGUMENT_EXCEPTION,
        "Invalid UID cursor value for field \"id\".",
    );
}

#[rstest]
fn testCursorContextNormalizesUidParameters(setup: Setup) {
    let uuid = Uuid::from_string(b"0192e4a5-7b6c-7d8e-9f01-23456789abcd").unwrap();
    let class = AbstractUid::class(&uuid).to_owned();
    let parameter = UidValue::value(Uid::Uuid(uuid));
    let qb = source(&setup.em, move |query_builder| {
        query_builder
            .select(vec![Value::from("t")])?
            .from(TICKET, "t", None)?
            .r#where(vec![Value::from("t.id <> :id")])?
            .set_parameter("id", parameter.clone(), Some("uuid".into()));
        Ok(())
    });

    let context = ADAPTER.get_cursor_context(&qb, None).unwrap();
    let context = decode_assoc(context.as_bytes(), 512, false).unwrap();

    let value = at(&at(&at(&context, "parameters"), "id"), "value");
    assert_eq!(Value::from(class.as_str()), at(&value, "class"));
    assert_eq!(
        Value::from("0192e4a5-7b6c-7d8e-9f01-23456789abcd"),
        at(&value, "value")
    );
}

/// Test error handling: cursor values count mismatch.
#[rstest]
fn testCompositeCursorMismatchThrowsException(setup: Setup) {
    let author = author("Author 1");
    persist(&setup.em, &author);

    // Create multiple books so we have a nextCursor
    for i in 1..=5 {
        let book = book(&format!("Book {i}"));
        call(&book, "setPrice", &[Value::Float(f64::from(i * 10))]);
        call(&book, "setAuthor", &[Value::Object(author.clone())]);
        persist(&setup.em, &book);
    }
    flush(&setup.em);

    let qb = book_source(&setup.em);
    let composite_order = order(&qb, &["price", "id"], "ASC");

    // Get cursor with 2 fields
    let result = ADAPTER
        .slice_with_cursor(&qb, None, 2, &composite_order)
        .unwrap();

    assert!(result.next.is_some(), "Expected nextCursor to be set");

    // Try to use it with 1 field - should throw exception
    assert_error(
        ADAPTER.slice_with_cursor(&qb, result.next.as_ref(), 2, &order(&qb, &["id"], "ASC")),
        PHP_INVALID_ARGUMENT,
        "Cursor values count does not match cursor fields count",
    );
}
