//! Port of tests/PaginationTest.php.
//!
//! Upstream: symfony/ux-pagination tests/PaginationTest.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters and translators are shared services (Arc), as PHP shares objects"
)]

use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{Key, Value};
use symfony_ux_pagination::adapter::{
    ArrayPaginationAdapter, OffsetAdapterInterface, PaginationAdapterInterface, SharedAdapter,
};
use symfony_ux_pagination::navigation::PaginationUrlGenerator;
use symfony_ux_pagination::navigation::pagination_url_generator::UrlGeneratorArgs;
use symfony_ux_pagination::{
    NumberedPaginationInterface, Pagination, PaginationArgs, PaginationInfoFormatter,
    PaginationInterface, Result, Total,
};

use crate::support::{MockTranslator, assert_error, ints, list, range};

/// `new ArrayPaginationAdapter()`.
fn array_adapter() -> SharedAdapter {
    Arc::new(ArrayPaginationAdapter::new())
}

/// The arguments of a pagination of `source` at `/items`.
fn args(source: Value, page: i64, per_page: i64) -> PaginationArgs {
    PaginationArgs::new(
        source,
        array_adapter(),
        page,
        per_page,
        PaginationUrlGenerator::with_base_path("/items"),
    )
}

/// `paginate($source, $page, $perPage)`.
fn paginate(source: Value, page: i64, per_page: i64) -> Pagination {
    Pagination::new(args(source, page, per_page)).unwrap()
}

/// A lookahead pagination of `source` at `/items`.
fn lookahead(source: Value, page: i64, per_page: i64) -> Pagination {
    let mut args = args(source, page, per_page);
    args.lookahead = true;
    Pagination::new(args).unwrap()
}

/// `$array[$key]`.
fn at(array: &php_value::PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap()
}

#[test]
fn testConstructorRejectsInvalidArguments() {
    let arguments = [
        (0, 10, 100_000, "currentPage"),
        (1, 0, 100_000, "perPage"),
        (1, i64::MAX, i64::MAX, "perPage"),
        (1, 10, -1, "maxOffset"),
    ];

    for (page, per_page, max_offset, message) in arguments {
        let mut args = args(list([]), page, per_page);
        args.max_offset = max_offset;
        assert_error(Pagination::new(args), "InvalidArgumentException", message);
    }
}

#[test]
fn testConstructorRejectsOffsetIntegerOverflow() {
    let mut args = args(list([]), i64::MAX, 2);
    args.max_offset = i64::MAX;

    assert_error(
        Pagination::new(args),
        "Symfony\\UX\\Pagination\\Exception\\OffsetLimitExceededException",
        "",
    );
}

#[test]
fn testConstructorRejectsOffsetAboveConfiguredLimit() {
    let mut args = args(list([]), 3, 10);
    args.max_offset = 10;

    assert_error(
        Pagination::new(args),
        "Symfony\\UX\\Pagination\\Exception\\OffsetLimitExceededException",
        "",
    );
}

/// An adapter with no capability.
#[derive(Debug)]
struct SupportsOnlyAdapter;

impl PaginationAdapterInterface for SupportsOnlyAdapter {
    fn supports(&self, _source: &Value) -> bool {
        true
    }
}

#[test]
fn testConstructorRequiresTheCapabilityMatchingTheSelectedMode() {
    for (lookahead, mode) in [(false, "Offset"), (true, "Lookahead")] {
        let mut args = args(list([]), 1, 10);
        args.adapter = Arc::new(SupportsOnlyAdapter);
        args.lookahead = lookahead;
        assert_error(
            Pagination::new(args),
            "InvalidArgumentException",
            &format!("{mode} pagination requires"),
        );
    }
}

#[test]
fn testIterateReturnsItems() {
    let pagination = paginate(range(1, 100), 1, 10);

    let items: Vec<Value> = pagination.get_iterator().unwrap().collect();

    assert_eq!(ints(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]), items);
}

#[test]
fn testItemsReturnsArray() {
    let pagination = paginate(range(1, 50), 2, 10);

    assert_eq!(
        ints(&[11, 12, 13, 14, 15, 16, 17, 18, 19, 20]),
        pagination.get_items().unwrap()
    );
}

#[test]
fn testCountReturnsItemsOnThisPage() {
    let pagination = paginate(range(1, 25), 3, 10);

    assert_eq!(5, pagination.count().unwrap());
}

#[test]
fn testMapTransformsItemsToAnotherType() {
    let pagination = paginate(list(ints(&[1, 2, 3])), 1, 10);
    let labels = pagination
        .map(|item| {
            let Value::Int(i) = item else { unreachable!() };
            Value::from(format!("item-{i}").as_str())
        })
        .unwrap();

    assert_eq!(
        vec![
            Value::from("item-1"),
            Value::from("item-2"),
            Value::from("item-3")
        ],
        labels.get_items().unwrap()
    );
    // Original unchanged
    assert_eq!(ints(&[1, 2, 3]), pagination.get_items().unwrap());
}

#[test]
fn testMetadata() {
    let pagination = paginate(range(1, 100), 3, 10);

    assert_eq!(3, pagination.get_current_page());
    assert_eq!(10, pagination.get_items_per_page());
    assert_eq!(Some(100), pagination.get_total_items().unwrap());
    assert_eq!(Some(10), pagination.get_total_pages().unwrap());
    assert_eq!(Some(21), pagination.get_first_item_number().unwrap());
    assert_eq!(Some(30), pagination.get_last_item_number().unwrap());
    assert!(!pagination.is_empty().unwrap());
}

#[test]
fn testEmptyResult() {
    let pagination = paginate(list([]), 1, 10);

    assert!(pagination.is_empty().unwrap());
    assert_eq!(0, pagination.count().unwrap());
    assert_eq!(Some(0), pagination.get_total_items().unwrap());
    assert_eq!(Some(1), pagination.get_total_pages().unwrap());
    assert_eq!(None, pagination.get_first_item_number().unwrap());
    assert_eq!(None, pagination.get_last_item_number().unwrap());
}

#[test]
fn testItemNumbersUseTheActualLastPageSize() {
    let pagination = paginate(range(1, 25), 3, 10);

    assert_eq!(Some(21), pagination.get_first_item_number().unwrap());
    assert_eq!(Some(25), pagination.get_last_item_number().unwrap());
}

#[test]
fn testNavigationStateFirstPage() {
    let pagination = paginate(range(1, 100), 1, 10);

    assert!(pagination.has_next().unwrap());
    assert!(!pagination.has_previous().unwrap());
    assert!(pagination.is_first());
    assert!(!pagination.is_last().unwrap());
}

#[test]
fn testNavigationStateMiddlePage() {
    let pagination = paginate(range(1, 100), 5, 10);

    assert!(pagination.has_next().unwrap());
    assert!(pagination.has_previous().unwrap());
    assert!(!pagination.is_first());
    assert!(!pagination.is_last().unwrap());
}

#[test]
fn testNavigationStateLastPage() {
    let pagination = paginate(range(1, 100), 10, 10);

    assert!(!pagination.has_next().unwrap());
    assert!(pagination.has_previous().unwrap());
    assert!(!pagination.is_first());
    assert!(pagination.is_last().unwrap());
}

#[test]
fn testSinglePage() {
    let pagination = paginate(list(ints(&[1, 2, 3])), 1, 10);

    assert!(!pagination.has_next().unwrap());
    assert!(!pagination.has_previous().unwrap());
    assert!(pagination.is_first());
    assert!(pagination.is_last().unwrap());
}

#[test]
fn testUrls() {
    let pagination = paginate(range(1, 100), 5, 10);

    assert!(pagination.get_url(5).unwrap().contains("page=5"));
    assert!(
        pagination
            .get_next_url()
            .unwrap()
            .unwrap_or_default()
            .contains("page=6")
    );
    assert!(
        pagination
            .get_previous_url()
            .unwrap()
            .unwrap_or_default()
            .contains("page=4")
    );
    assert!(pagination.get_first_url().is_ok());

    assert_error(
        pagination.get_absolute_url(5),
        "Symfony\\UX\\Pagination\\Exception\\RuntimeException",
        "",
    );
}

#[test]
fn testUrlsOnFirstPage() {
    let pagination = paginate(range(1, 100), 1, 10);

    assert_eq!(None, pagination.get_previous_url().unwrap());
    assert!(pagination.get_next_url().unwrap().is_some());
}

#[test]
fn testUrlsOnLastPage() {
    let pagination = paginate(range(1, 100), 10, 10);

    assert_eq!(None, pagination.get_next_url().unwrap());
    assert!(pagination.get_previous_url().unwrap().is_some());
}

#[test]
fn testPagesReturnNavigation() {
    let pagination = paginate(range(1, 100), 5, 10);
    let pages = pagination.get_pages().unwrap();

    // a Navigation of PageLink objects
    let links = pages.links().unwrap();
    assert_ne!(0, links.len());
}

#[test]
fn testSlidingNavigation() {
    let pagination = paginate(range(1, 200), 10, 10);
    let links = pagination.get_pages().unwrap().links().unwrap();

    // Should have first page, gap, range around current, gap, last page
    let page_numbers: Vec<i64> = links.iter().map(|l| l.page).collect();
    assert!(page_numbers.contains(&1));
    assert!(page_numbers.contains(&10));
    assert!(page_numbers.contains(&20));

    // Should have gaps
    assert!(links.iter().any(|l| l.is_gap));

    // Current page should be marked
    let current: Vec<_> = links.iter().filter(|l| l.is_current).collect();
    assert_eq!(1, current.len());
    assert_eq!(10, current[0].page);
}

#[test]
fn testLookaheadMode() {
    let pagination = lookahead(range(1, 50), 1, 10);

    // Total should be null in lookahead mode
    assert_eq!(None, pagination.get_total_items().unwrap());
    assert_eq!(None, pagination.get_total_pages().unwrap());

    assert!(pagination.has_next().unwrap());

    // Items should be correct count
    assert_eq!(10, pagination.get_items().unwrap().len());
}

#[test]
fn testLookaheadLastPage() {
    let pagination = lookahead(range(1, 25), 3, 10);

    assert!(!pagination.has_next().unwrap());
    assert_eq!(5, pagination.get_items().unwrap().len());
}

/// An adapter that counts its `slice()` calls.
#[derive(Debug)]
struct CountingAdapter {
    inner: ArrayPaginationAdapter,
    call_count: Arc<AtomicUsize>,
}

impl PaginationAdapterInterface for CountingAdapter {
    fn supports(&self, source: &Value) -> bool {
        self.inner.supports(source)
    }

    fn as_offset(&self) -> Option<&dyn OffsetAdapterInterface> {
        Some(self)
    }
}

impl OffsetAdapterInterface for CountingAdapter {
    fn slice(&self, source: &Value, offset: i64, limit: i64) -> Result<Vec<Value>> {
        self.call_count.fetch_add(1, Ordering::SeqCst);
        self.inner.slice(source, offset, limit)
    }

    fn count(&self, source: &Value) -> Result<i64> {
        self.inner.count(source)
    }
}

#[test]
fn testItemsAreLazyLoaded() {
    let slice_call_count = Arc::new(AtomicUsize::new(0));
    let mut args = args(range(1, 100), 1, 10);
    args.adapter = Arc::new(CountingAdapter {
        inner: ArrayPaginationAdapter::new(),
        call_count: Arc::clone(&slice_call_count),
    });
    let pagination = Pagination::new(args).unwrap();

    // Not executed yet
    assert_eq!(0, slice_call_count.load(Ordering::SeqCst));

    // First access triggers query
    pagination.get_items().unwrap();
    assert_eq!(1, slice_call_count.load(Ordering::SeqCst));

    // Second access reuses cache
    pagination.get_items().unwrap();
    assert_eq!(1, slice_call_count.load(Ordering::SeqCst));

    // foreach also reuses cache
    for _item in pagination.get_iterator().unwrap() {
        // iterate
    }
    assert_eq!(1, slice_call_count.load(Ordering::SeqCst));
}

#[test]
fn testJsonSerialize() {
    let pagination = paginate(range(1, 30), 2, 10);
    let json = pagination.json_serialize().unwrap();

    assert_eq!(
        list(ints(&[11, 12, 13, 14, 15, 16, 17, 18, 19, 20])),
        at(&json, "items")
    );
    assert_eq!(Value::Int(2), at(&json, "current_page"));
    assert_eq!(Value::Int(10), at(&json, "per_page"));
    assert_eq!(Value::Bool(true), at(&json, "has_next"));
    assert_eq!(Value::Bool(true), at(&json, "has_previous"));
    assert_eq!(Value::Int(30), at(&json, "total_items"));
    assert_eq!(Value::Int(3), at(&json, "total_pages"));
}

#[test]
fn testInfo() {
    let pagination = paginate(range(1, 100), 2, 10);

    assert_eq!("Showing 11-20 of 100", pagination.get_info().unwrap());
}

#[test]
fn testInfoLastPage() {
    let pagination = paginate(range(1, 25), 3, 10);

    assert_eq!("Showing 21-25 of 25", pagination.get_info().unwrap());
}

#[test]
fn testQueryParamReturnsDefault() {
    let pagination = paginate(range(1, 10), 1, 10);

    assert_eq!("page", pagination.get_page_parameter_name());
}

#[test]
fn testQueryParamReturnsCustomValue() {
    let mut args = args(range(1, 10), 1, 10);
    args.pagination_url_generator = PaginationUrlGenerator::new(UrlGeneratorArgs {
        query_param: Some("p".to_owned()),
        base_path: Some("/items".to_owned()),
        ..UrlGeneratorArgs::default()
    });
    let pagination = Pagination::new(args).unwrap();

    assert_eq!("p", pagination.get_page_parameter_name());
}

#[test]
fn testIsOutOfRangeTrue() {
    let pagination = paginate(range(1, 30), 5, 10);

    assert!(pagination.is_out_of_range().unwrap());
}

#[test]
fn testIsOutOfRangeFalse() {
    let pagination = paginate(range(1, 100), 5, 10);

    assert!(!pagination.is_out_of_range().unwrap());
}

#[test]
fn testIsOutOfRangeFalseInLookaheadMode() {
    let pagination = lookahead(range(1, 10), 100, 10);

    assert!(!pagination.is_out_of_range().unwrap());
}

#[test]
fn testThrowOnOutOfRangeThrows() {
    let pagination = paginate(range(1, 30), 5, 10);

    assert_error(
        pagination.throw_on_out_of_range(),
        "Symfony\\UX\\Pagination\\Exception\\OutOfRangePageException",
        "Page 5 is out of range. Last page is 3.",
    );
}

#[test]
fn testThrowOnOutOfRangeReturnsSelfWhenInRange() {
    let pagination = paginate(range(1, 100), 5, 10);

    let result = pagination.throw_on_out_of_range().unwrap();

    assert!(ptr::eq(&raw const pagination, ptr::from_ref(result)));
}

#[test]
fn testMeta() {
    let pagination = paginate(range(1, 50), 2, 10);
    let meta = pagination.get_metadata().unwrap();

    assert_eq!(Value::Int(2), at(&meta, "current_page"));
    assert_eq!(Value::Int(10), at(&meta, "per_page"));
    assert_eq!(Value::Bool(true), at(&meta, "has_next"));
    assert_eq!(Value::Bool(true), at(&meta, "has_previous"));
    assert_eq!(Value::Int(50), at(&meta, "total_items"));
    assert_eq!(Value::Int(5), at(&meta, "total_pages"));
}

#[test]
fn testMetaInLookaheadMode() {
    let pagination = lookahead(range(1, 50), 1, 10);

    let meta = pagination.get_metadata().unwrap();

    assert!(!meta.contains_key(&Key::from("total_items")));
    assert!(!meta.contains_key(&Key::from("total_pages")));
    assert_eq!(Value::Bool(true), at(&meta, "has_next"));
}

#[test]
fn testLinks() {
    let pagination = paginate(range(1, 50), 2, 10);
    let links = pagination.get_links().unwrap();

    for key in ["first", "last", "prev", "next"] {
        assert!(links.contains_key(&Key::from(key)));
        assert_ne!(Value::Null, at(&links, key));
    }
}

#[test]
fn testLinksFirstPage() {
    let pagination = paginate(range(1, 50), 1, 10);
    let links = pagination.get_links().unwrap();

    assert_eq!(Value::Null, at(&links, "prev"));
    assert_ne!(Value::Null, at(&links, "next"));
}

#[test]
fn testLinksLastPage() {
    let pagination = paginate(range(1, 50), 5, 10);
    let links = pagination.get_links().unwrap();

    assert_ne!(Value::Null, at(&links, "prev"));
    assert_eq!(Value::Null, at(&links, "next"));
}

#[test]
fn testLastUrl() {
    let pagination = paginate(range(1, 50), 1, 10);

    let last_url = pagination.get_last_url().unwrap().unwrap();

    assert!(last_url.contains("page=5"));
}

#[test]
fn testLastUrlIsUnknownWithLookahead() {
    let pagination = lookahead(range(1, 20), 1, 10);

    assert_eq!(None, pagination.get_last_url().unwrap());
}

#[test]
fn testFirstUrlOmitsPageParam() {
    let pagination = paginate(range(1, 100), 5, 10);

    let first_url = pagination.get_first_url().unwrap();

    assert!(!first_url.contains("page="));
}

#[test]
fn testTotalInt() {
    let mut args = args(range(1, 100), 1, 10);
    args.total = Some(Total::Count(42));
    let pagination = Pagination::new(args).unwrap();

    assert_eq!(Some(42), pagination.get_total_items().unwrap());
    assert_eq!(Some(5), pagination.get_total_pages().unwrap());
}

#[test]
fn testTotalPagesKeepsIntegerPrecisionForLargeCounts() {
    let mut args = args(list([]), 1, 2);
    args.total = Some(Total::Count(i64::MAX));
    let pagination = Pagination::new(args).unwrap();

    assert_eq!(
        Some(i64::MAX / 2 + 1),
        pagination.get_total_pages().unwrap()
    );
}

/// A stub `OffsetAdapterInterface` whose `count()` returns -1.
#[derive(Debug)]
struct NegativeCountAdapter;

impl PaginationAdapterInterface for NegativeCountAdapter {
    fn supports(&self, _source: &Value) -> bool {
        false
    }

    fn as_offset(&self) -> Option<&dyn OffsetAdapterInterface> {
        Some(self)
    }
}

impl OffsetAdapterInterface for NegativeCountAdapter {
    fn slice(&self, _source: &Value, _offset: i64, _limit: i64) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }

    fn count(&self, _source: &Value) -> Result<i64> {
        Ok(-1)
    }
}

#[test]
fn testNegativeCountIsRejected() {
    let mut args = args(list([]), 1, 10);
    args.adapter = Arc::new(NegativeCountAdapter);
    let pagination = Pagination::new(args).unwrap();

    assert_error(
        pagination.get_total_items(),
        "InvalidArgumentException",
        "greater than or equal to 0",
    );
}

#[test]
fn testTotalCallable() {
    let call_count = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&call_count);
    let mut args = args(range(1, 100), 1, 10);
    args.total = Some(Total::callable(move || {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(Value::Int(55))
    }));
    let pagination = Pagination::new(args).unwrap();

    assert_eq!(Some(55), pagination.get_total_items().unwrap());
    assert_eq!(Some(55), pagination.get_total_items().unwrap()); // cached
    assert_eq!(1, call_count.load(Ordering::SeqCst));
}

#[test]
fn testInfoEmptyWithTotal() {
    // Page beyond the last page: count is 0, total is known
    let pagination = paginate(range(1, 10), 5, 10);

    assert_eq!("No items", pagination.get_info().unwrap());
}

#[test]
fn testInfoEmptyWithoutTotal() {
    let pagination = lookahead(list([]), 1, 10);

    assert_eq!("No items", pagination.get_info().unwrap());
}

#[test]
fn testInfoWithFormatter() {
    let translator = MockTranslator::stub("Page 2 sur 5");
    let mut args = args(range(1, 50), 2, 10);
    args.info_formatter = Some(PaginationInfoFormatter::new(Some(translator)));
    let pagination = Pagination::new(args).unwrap();

    assert_eq!("Page 2 sur 5", pagination.get_info().unwrap());
}

#[test]
fn testInfoWithoutTotal() {
    let pagination = lookahead(range(1, 100), 2, 10);

    assert_eq!("Showing 11-20", pagination.get_info().unwrap());
}

#[test]
fn testTotalCallableReturningNonIntThrows() {
    let mut args = args(range(1, 100), 1, 10);
    args.total = Some(Total::callable(|| Ok(Value::from("not an int"))));
    let pagination = Pagination::new(args).unwrap();

    assert_error(
        pagination.get_total_items(),
        "InvalidArgumentException",
        "Total callable must return an int",
    );
}

#[test]
fn testPerPageOfOnePaginatesItemByItem() {
    let middle = paginate(range(1, 3), 2, 1);

    assert_eq!(ints(&[2]), middle.get_items().unwrap());
    assert_eq!(Some(3), middle.get_total_pages().unwrap());
    assert!(middle.has_previous().unwrap());
    assert!(middle.has_next().unwrap());
    assert!(!middle.is_first());
    assert!(!middle.is_last().unwrap());

    let last = paginate(range(1, 3), 3, 1);

    assert_eq!(ints(&[3]), last.get_items().unwrap());
    assert!(last.is_last().unwrap());
    assert!(!last.has_next().unwrap());
}
