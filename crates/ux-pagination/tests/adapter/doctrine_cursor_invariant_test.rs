//! Port of tests/Adapter/DoctrineCursorInvariantTest.php: cursor
//! stability invariants for the Doctrine ORM adapter.
//!
//! Upstream: symfony/ux-pagination tests/Adapter/DoctrineCursorInvariantTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the paginator shares its adapters and codec (Arc)"
)]

use std::collections::HashSet;
use std::sync::Arc;

use php_value::datetime::{date_default_timezone_get, date_default_timezone_set};
use php_value::{Thrown, Value};
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use rstest::{fixture, rstest};
use symfony_ux_pagination::adapter::{
    CursorAdapterInterface as _, DoctrineOrmAdapter, OffsetAdapterInterface as _,
};
use symfony_ux_pagination::cursor::{
    CursorBoundary, CursorCodec, CursorCodecInterface as _, CursorOrder,
};
use symfony_ux_pagination::exception::INVALID_CURSOR_EXCEPTION;
use symfony_ux_pagination::{
    CursorPaginationInterface as _, PaginationInterface as _, Paginator, PaginatorArgs,
};

use super::orm_support::{
    AUTHOR, BOOK, CATEGORY, Em, author, book, call, create, create_schema, date_mutable, flush,
    ids_of, persist, source,
};
use crate::support::{assert_error, date};

/// `setUp()`'s adapter.
const ADAPTER: DoctrineOrmAdapter = DoctrineOrmAdapter;

/// `setUp()`: `EntityManagerFactory::create()` (the `Author` schema).
#[fixture]
fn em() -> Em {
    create(&[AUTHOR], None)
}

/// `$this->ascendingIdOrder`.
fn ascending_id_order() -> CursorOrder {
    CursorOrder::by_fields(&["id"], "ASC").unwrap()
}

/// `createAuthors($count)`.
fn create_authors(em: &Em, count: i64) {
    for i in 1..=count {
        persist(em, &author(&format!("Author {i}")));
    }
    flush(em);
}

/// `queryBuilder()`: `SELECT a FROM Author a`.
fn select_authors(query_builder: &mut QueryBuilder) -> Result<(), Thrown> {
    query_builder
        .select(vec![Value::from("a")])?
        .from(AUTHOR, "a", None)?;
    Ok(())
}

/// `queryBuilder()`.
fn query_builder(em: &Em) -> Value {
    source(em, select_authors)
}

/// `bookQueryBuilder()`.
fn book_query_builder(em: &Em) -> Value {
    source(em, select_books)
}

/// `SELECT b FROM Book b`.
fn select_books(query_builder: &mut QueryBuilder) -> Result<(), Thrown> {
    query_builder
        .select(vec![Value::from("b")])?
        .from(BOOK, "b", None)?;
    Ok(())
}

#[rstest]
fn testForwardWalkPartitionsDataset(em: Em) {
    create_authors(&em, 23);

    let mut ids = Vec::new();
    let mut cursor = None;
    let mut guard = 0;
    loop {
        let page = ADAPTER
            .slice_with_cursor(
                &query_builder(&em),
                cursor.as_ref(),
                5,
                &ascending_id_order(),
            )
            .unwrap();
        ids.extend(ids_of(&page.items));
        cursor = page.next;
        guard += 1;
        if cursor.is_none() || guard >= 50 {
            break;
        }
    }

    assert_eq!((1..=23).collect::<Vec<_>>(), ids);
}

#[rstest]
fn testBackwardWalkIsExactInverseOfForwardWalk(em: Em) {
    create_authors(&em, 23);

    let mut forward_pages = Vec::new();
    let mut cursor = None;
    let mut guard = 0;
    let last_page = loop {
        let page = ADAPTER
            .slice_with_cursor(
                &query_builder(&em),
                cursor.as_ref(),
                5,
                &ascending_id_order(),
            )
            .unwrap();
        forward_pages.push(ids_of(&page.items));
        cursor.clone_from(&page.next);
        guard += 1;
        if cursor.is_none() || guard >= 50 {
            break page;
        }
    };

    assert_eq!(5, forward_pages.len());

    let mut backward_pages = Vec::new();
    let mut cursor = last_page.previous;
    let mut guard = 0;
    while let Some(boundary) = cursor {
        guard += 1;
        if guard >= 50 {
            break;
        }
        let page = ADAPTER
            .slice_with_cursor(
                &query_builder(&em),
                Some(&boundary),
                5,
                &ascending_id_order(),
            )
            .unwrap();
        backward_pages.push(ids_of(&page.items));
        cursor = page.previous;
    }

    backward_pages.reverse();
    assert_eq!(forward_pages[..forward_pages.len() - 1], backward_pages[..]);
}

#[rstest]
fn testDeletionBetweenPagesNeverSkipsSurvivors(em: Em) {
    create_authors(&em, 15);

    let page1 = ADAPTER
        .slice_with_cursor(&query_builder(&em), None, 5, &ascending_id_order())
        .unwrap();
    assert_eq!(vec![1, 2, 3, 4, 5], ids_of(&page1.items));

    // Delete one already-seen row and one upcoming row
    for id in [3, 7] {
        let author = super::dbal_support::now(em.find(AUTHOR, Value::Int(id)))
            .unwrap()
            .expect("the author");
        super::dbal_support::now(em.remove(&author)).unwrap();
    }
    flush(&em);

    let page2 = ADAPTER
        .slice_with_cursor(
            &query_builder(&em),
            page1.next.as_ref(),
            5,
            &ascending_id_order(),
        )
        .unwrap();

    // Offset pagination would skip id 6 here; cursors must not
    assert_eq!(vec![6, 8, 9, 10, 11], ids_of(&page2.items));
}

#[rstest]
fn testInsertionBetweenPagesNeverDuplicates(em: Em) {
    create_authors(&em, 15);

    let page1 = ADAPTER
        .slice_with_cursor(&query_builder(&em), None, 5, &ascending_id_order())
        .unwrap();

    // New row inserted mid-walk (gets id 16, after the cursor position)
    persist(&em, &author("Inserted"));
    flush(&em);

    let mut seen = ids_of(&page1.items);
    let mut cursor = page1.next;
    let mut guard = 0;
    while let Some(boundary) = cursor {
        guard += 1;
        if guard >= 50 {
            break;
        }
        let page = ADAPTER
            .slice_with_cursor(
                &query_builder(&em),
                Some(&boundary),
                5,
                &ascending_id_order(),
            )
            .unwrap();
        seen.extend(ids_of(&page.items));
        cursor = page.next;
    }

    let mut set = HashSet::new();
    let unique: Vec<i64> = seen.iter().copied().filter(|id| set.insert(*id)).collect();
    assert_eq!(seen, unique, "No row may appear twice across the walk");
    assert_eq!(
        (1..=16).collect::<Vec<_>>(),
        seen,
        "Every row, including the inserted one, is seen exactly once"
    );
}

/// The pages of a forward walk, then of the backward walk from its last
/// page.
fn walk(em: &Em, per_page: i64, order: &CursorOrder) -> (Vec<Vec<i64>>, Vec<Vec<i64>>) {
    let slice = |boundary: Option<&CursorBoundary>| {
        ADAPTER
            .slice_with_cursor(&book_query_builder(em), boundary, per_page, order)
            .unwrap()
    };

    let mut forward_pages = Vec::new();
    let mut page = slice(None);
    forward_pages.push(ids_of(&page.items));
    while let Some(next) = page.next.take()
        && forward_pages.len() < 50
    {
        page = slice(Some(&next));
        forward_pages.push(ids_of(&page.items));
    }

    let mut backward_pages = Vec::new();
    while let Some(previous) = page.previous.take()
        && backward_pages.len() < 50
    {
        page = slice(Some(&previous));
        backward_pages.push(ids_of(&page.items));
    }

    (forward_pages, backward_pages)
}

/// The walk sees the books in the order that `configure` gives the query,
/// forward and backward.
fn assert_walk_matches(
    em: &Em,
    order: &CursorOrder,
    configure: impl Fn(&mut QueryBuilder) -> Result<(), Thrown> + Send + Sync + 'static,
) {
    let query = source(em, move |query_builder| {
        select_books(query_builder)?;
        configure(query_builder)
    });
    let expected = ids_of(&ADAPTER.slice(&query, 0, 100).unwrap());

    let (forward_pages, mut backward_pages) = walk(em, 5, order);

    assert_eq!(expected, forward_pages.concat());
    backward_pages.reverse();
    assert_eq!(forward_pages[..forward_pages.len() - 1], backward_pages[..]);
}

#[rstest]
#[case::datetime_immutable("publishedAt")]
#[case::date_immutable("releasedOn")]
#[case::date("printedOn")]
fn testDateCursorBoundariesAreStableInNonUtcDefaultTimezone(em: Em, #[case] field: &str) {
    // `finally`: the previous time zone comes back when the guard drops.
    let _restore = RestoreTimezone(date_default_timezone_get().name());
    date_default_timezone_set("Europe/Paris");

    create_schema(&em, &[BOOK, CATEGORY]);

    // Three books per day for the date fields, so that page boundaries fall inside a day
    for i in 1..=23 {
        let book = book(&format!("Book {i}"));
        let day = format!("2024-06-{:02}", (i - 1) / 3 + 1);
        for (setter, value) in [
            ("setPublishedAt", date(&format!("2024-06-01 12:{i:02}:00"))),
            ("setReleasedOn", date(&day)),
            ("setPrintedOn", date_mutable(&day)),
        ] {
            call(&book, setter, &[value]);
        }
        persist(&em, &book);
    }
    flush(&em);
    em.clear().unwrap();

    let (pages, _) = walk(
        &em,
        5,
        &CursorOrder::by_fields(&[field, "id"], "ASC").unwrap(),
    );

    assert_eq!((1..=23).collect::<Vec<_>>(), pages.concat());
}

/// `createBooksWithNullableRatings($count)`: every fourth rating is
/// `NULL`, the others repeat so that page boundaries fall inside equal
/// values.
fn create_books_with_nullable_ratings(em: &Em, count: i32) {
    let values = (1..=count)
        .map(|i| ((i % 4 != 0).then(|| f64::from(i % 3)), None))
        .collect::<Vec<_>>();
    create_reviewed_books(em, &values);
}

/// Persists a book for each rating and review count.
fn create_reviewed_books(em: &Em, values: &[(Option<f64>, Option<i64>)]) {
    create_schema(em, &[BOOK, CATEGORY]);

    for (index, (rating, review_count)) in values.iter().enumerate() {
        let book = book(&format!("Book {index}"));
        call(
            &book,
            "setRating",
            &[rating.map_or(Value::Null, Value::Float)],
        );
        call(
            &book,
            "setReviewCount",
            &[review_count.map_or(Value::Null, Value::Int)],
        );
        persist(em, &book);
    }
    flush(em);
    em.clear().unwrap();
}

#[rstest]
#[case::ascending("ASC")]
#[case::descending("DESC")]
fn testNullableFieldWalkMatchesTheDatabaseOrder(em: Em, #[case] direction: &'static str) {
    create_books_with_nullable_ratings(&em, 23);
    let order = CursorOrder::by_fields(&["rating", "id"], direction).unwrap();

    // NULLs sort where the platform puts them; the walk must follow the same order
    assert_walk_matches(&em, &order, move |query_builder| {
        query_builder
            .order_by("b.rating", Some(direction.into()))?
            .add_order_by("b.id", Some(direction.into()))?;
        Ok(())
    });
}

#[rstest]
fn testNullableFieldBoundaryRoundTripsThroughTheCodec(em: Em) {
    create_books_with_nullable_ratings(&em, 6);
    let order = CursorOrder::by_fields(&["rating", "id"], "ASC").unwrap();
    let codec = CursorCodec::new("secret").unwrap();

    // Every boundary of a 1-row walk, NULL ones included, survives encoding
    let mut ids = Vec::new();
    let mut cursor: Option<CursorBoundary> = None;
    loop {
        let page = ADAPTER
            .slice_with_cursor(&book_query_builder(&em), cursor.as_ref(), 1, &order)
            .unwrap();
        ids.extend(ids_of(&page.items));
        let Some(next) = page.next else { break };
        let token = codec
            .encode(&next.values, true, "order", "context")
            .unwrap();
        let decoded = codec.decode(&token, "order", "context").unwrap();
        assert!(decoded.forward);
        cursor = Some(CursorBoundary::new(decoded.values));
        assert!(ids.len() < 50);
    }

    ids.sort_unstable();
    assert_eq!((1..=6).collect::<Vec<_>>(), ids);
}

/// `provideMultipleNullableFields()`'s "mixed": duplicate tuples force the
/// appended identifier to break ties.
fn mixed() -> Vec<(Option<f64>, Option<i64>)> {
    [None, Some(0.0), Some(1.0)]
        .into_iter()
        .flat_map(|rating| [None, Some(0), Some(2)].map(|review_count| (rating, review_count)))
        .flat_map(|tuple| [tuple; 2])
        .collect()
}

#[rstest]
fn testMultipleNullableFieldsRoundTripThroughTheCodec(
    em: Em,
    #[values(mixed(), vec![(None, None); 8])] values: Vec<(Option<f64>, Option<i64>)>,
    #[values("ASC", "DESC")] direction: &'static str,
    #[values(1, 3)] per_page: usize,
) {
    create_reviewed_books(&em, &values);

    let query = source(&em, move |query_builder| {
        select_books(query_builder)?;
        query_builder
            .order_by("b.rating", Some(direction.into()))?
            .add_order_by("b.reviewCount", Some(direction.into()))?
            .add_order_by("b.id", Some(direction.into()))?;
        Ok(())
    });
    let expected = ids_of(&ADAPTER.slice(&query, 0, 100).unwrap());
    assert_eq!(values.len(), expected.len());
    let expected_pages: Vec<&[i64]> = expected.chunks(per_page).collect();

    let paginator = paginator(&Arc::new(CursorCodec::new("test-secret").unwrap()));
    let builder = paginator
        .cursor(book_query_builder(&em))
        .unwrap()
        .order_by(&["rating", "reviewCount"], direction)
        .unwrap()
        .per_page(i64::try_from(per_page).unwrap())
        .unwrap();
    let mut pagination = builder.paginate().unwrap();

    for (index, expected_page) in expected_pages.iter().enumerate() {
        assert_eq!(*expected_page, ids_of(&pagination.get_items().unwrap()));
        let next_cursor = pagination.get_next_cursor().unwrap();
        if index == expected_pages.len() - 1 {
            assert_eq!(None, next_cursor);
        } else {
            assert!(next_cursor.is_some());
            pagination = builder.cursor(next_cursor.as_deref()).paginate().unwrap();
        }
    }

    for expected_page in expected_pages.iter().rev().skip(1) {
        let previous_cursor = pagination.get_previous_cursor().unwrap();
        assert!(previous_cursor.is_some());
        pagination = builder
            .cursor(previous_cursor.as_deref())
            .paginate()
            .unwrap();
        assert_eq!(*expected_page, ids_of(&pagination.get_items().unwrap()));
    }
    assert_eq!(None, pagination.get_previous_cursor().unwrap());
}

/// `createBooksWithAuthors($count)`: four authors, two of them sharing a
/// name, and every fifth book without one.
fn create_books_with_authors(em: &Em, count: usize) {
    create_schema(em, &[BOOK, CATEGORY]);

    let authors = ["Cleo", "Ann", "Bob", "Ann"].map(author);
    for author in &authors {
        persist(em, author);
    }

    for i in 1..=count {
        let book = book(&format!("Book {i}"));
        if i % 5 != 0 {
            call(&book, "setAuthor", &[Value::Object(authors[i % 4].clone())]);
        }
        persist(em, &book);
    }
    flush(em);
    em.clear().unwrap();
}

#[rstest]
#[case::ascending("ASC")]
#[case::descending("DESC")]
fn testAssociationFieldWalkMatchesTheDatabaseOrder(em: Em, #[case] direction: &'static str) {
    create_books_with_authors(&em, 23);
    let order = CursorOrder::by_fields(&["author.name", "id"], direction).unwrap();

    assert_walk_matches(&em, &order, move |query_builder| {
        query_builder
            .left_join("b.author", "a", None, None, None)?
            .order_by("a.name", Some(direction.into()))?
            .add_order_by("b.id", Some(direction.into()))?;
        Ok(())
    });
}

/// `date_default_timezone_set($previousTimezone)` when dropped.
struct RestoreTimezone(String);

impl Drop for RestoreTimezone {
    fn drop(&mut self) {
        date_default_timezone_set(&self.0);
    }
}

#[rstest]
fn testExistingOrderIsRejectedEvenWhenCompatible(em: Em) {
    create_authors(&em, 8);
    let query = source(&em, |query_builder| {
        select_authors(query_builder)?;
        query_builder.order_by("a.id", Some("ASC".into()))?;
        Ok(())
    });

    assert_error(
        ADAPTER.slice_with_cursor(&query, None, 5, &ascending_id_order()),
        "InvalidArgumentException",
        "cursor pagination owns ORDER BY",
    );
}

#[rstest]
fn testIncompatibleExistingOrderIsRejected(em: Em) {
    create_authors(&em, 8);
    let query = source(&em, |query_builder| {
        select_authors(query_builder)?;
        query_builder.order_by("a.name", Some("ASC".into()))?;
        Ok(())
    });

    assert_error(
        ADAPTER.slice_with_cursor(&query, None, 5, &ascending_id_order()),
        "InvalidArgumentException",
        "cursor pagination owns ORDER BY",
    );
}

/// `queryBuilder()->andWhere('a.name LIKE :pattern')->setParameter('pattern', $pattern)`.
fn with_pattern(em: &Em, pattern: &'static str) -> Value {
    source(em, move |query_builder| {
        select_authors(query_builder)?;
        query_builder
            .and_where(vec![Value::from("a.name LIKE :pattern")])?
            .set_parameter("pattern", pattern, None);
        Ok(())
    })
}

/// `new Paginator([$this->adapter], cursorCodec: $codec)`.
fn paginator(codec: &Arc<CursorCodec>) -> Paginator {
    Paginator::new(PaginatorArgs {
        cursor_codec: Some(Arc::clone(codec) as _),
        ..PaginatorArgs::new(vec![Arc::new(ADAPTER)])
    })
}

#[rstest]
fn testAutomaticContextBindsDoctrineDqlAndParameters(em: Em) {
    create_authors(&em, 12);
    let paginator = paginator(&Arc::new(CursorCodec::new("test-secret").unwrap()));
    let token = paginator
        .cursor(with_pattern(&em, "Author %"))
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(5)
        .unwrap()
        .paginate()
        .unwrap()
        .get_next_cursor()
        .unwrap();
    assert!(token.is_some());

    let builder = paginator
        .cursor(with_pattern(&em, "Other %"))
        .unwrap()
        .order_by(&["id"], "ASC")
        .unwrap()
        .per_page(5)
        .unwrap()
        .cursor(token.as_deref());

    assert_error(builder.paginate(), INVALID_CURSOR_EXCEPTION, "");
}

#[rstest]
fn testSignedOrderIncludesAutomaticallyAppendedIdentifierFields(em: Em) {
    create_authors(&em, 6);
    let codec = Arc::new(CursorCodec::new("test-secret").unwrap());
    let paginator = paginator(&codec);
    let query = query_builder(&em);

    let token = paginator
        .cursor(query.clone())
        .unwrap()
        .order_by(&["name"], "ASC")
        .unwrap()
        .per_page(2)
        .unwrap()
        .paginate()
        .unwrap()
        .get_next_cursor()
        .unwrap();

    let token = token.expect("a next cursor");
    let effective_order = ADAPTER
        .resolve_cursor_order(&query, Some(&["name".to_owned()]), Some("ASC"))
        .unwrap()
        .get_fingerprint();
    let decoded = codec
        .decode(
            &token,
            &effective_order,
            &ADAPTER.get_cursor_context(&query, None).unwrap(),
        )
        .unwrap();

    assert_eq!(2, decoded.values.len());
}
