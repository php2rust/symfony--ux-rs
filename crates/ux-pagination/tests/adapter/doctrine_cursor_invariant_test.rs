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

use php_value::Value;
use php_value::datetime::{date_default_timezone_get, date_default_timezone_set};
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use rstest::{fixture, rstest};
use symfony_ux_pagination::adapter::{CursorAdapterInterface as _, DoctrineOrmAdapter};
use symfony_ux_pagination::cursor::{CursorCodec, CursorCodecInterface as _, CursorOrder};
use symfony_ux_pagination::exception::INVALID_CURSOR_EXCEPTION;
use symfony_ux_pagination::{CursorPaginationInterface as _, Paginator, PaginatorArgs};

use super::orm_support::{
    AUTHOR, BOOK, CATEGORY, Em, author, book, call, create, create_schema, flush, ids_of, persist,
    source,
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
fn select_authors(query_builder: &mut QueryBuilder) -> Result<(), php_value::Thrown> {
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
    source(em, |query_builder| {
        query_builder
            .select(vec![Value::from("b")])?
            .from(BOOK, "b", None)?;
        Ok(())
    })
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

#[rstest]
fn testDatetimeCursorBoundariesAreStableInNonUtcDefaultTimezone(em: Em) {
    // `finally`: the previous time zone comes back when the guard drops.
    let _restore = RestoreTimezone(date_default_timezone_get().name());
    date_default_timezone_set("Europe/Paris");

    {
        create_schema(&em, &[BOOK, CATEGORY]);

        for i in 1..=23 {
            let book = book(&format!("Book {i}"));
            call(
                &book,
                "setPublishedAt",
                &[date(&format!("2024-06-01 12:{i:02}:00"))],
            );
            persist(&em, &book);
        }
        flush(&em);
        em.clear().unwrap();

        let order = CursorOrder::by_fields(&["publishedAt", "id"], "ASC").unwrap();

        let mut ids = Vec::new();
        let mut cursor = None;
        let mut guard = 0;
        loop {
            let page = ADAPTER
                .slice_with_cursor(&book_query_builder(&em), cursor.as_ref(), 5, &order)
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
