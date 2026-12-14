//! Port of tests/PaginationInfoFormatterTest.php.
//!
//! Upstream: symfony/ux-pagination tests/PaginationInfoFormatterTest.php

#![expect(
    clippy::disallowed_types,
    reason = "adapters and translators are shared services (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::Value;
use symfony_ux_pagination::adapter::{
    ArrayPaginationAdapter, CursorAdapterInterface, PaginationAdapterInterface,
};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorCodec, CursorOrder, CursorSlice};
use symfony_ux_pagination::navigation::PaginationUrlGenerator;
use symfony_ux_pagination::{
    CursorPagination, CursorPaginationArgs, Pagination, PaginationArgs, PaginationInfoFormatter,
    Result,
};

use crate::support::{MockTranslator, ints, list, range};

/// `new PaginationUrlGenerator(queryParam: 'page')`.
fn page_generator() -> PaginationUrlGenerator {
    PaginationUrlGenerator::default()
}

/// The arguments of `createPagination($data, $page, $perPage)`.
fn args(data: Value, page: i64, per_page: i64) -> PaginationArgs {
    PaginationArgs::new(
        data,
        Arc::new(ArrayPaginationAdapter::new()),
        page,
        per_page,
        page_generator(),
    )
}

/// `createPagination($data, $page, $perPage)`.
fn create_pagination(data: Value, page: i64, per_page: i64) -> Pagination {
    Pagination::new(args(data, page, per_page)).unwrap()
}

/// A lookahead pagination.
fn lookahead_pagination(data: Value, page: i64, per_page: i64) -> Pagination {
    let mut args = args(data, page, per_page);
    args.lookahead = true;
    Pagination::new(args).unwrap()
}

/// A stub `CursorAdapterInterface` whose `sliceWithCursor()` returns a
/// fixed slice.
#[derive(Debug)]
struct StubCursorAdapter {
    slice: CursorSlice,
}

impl PaginationAdapterInterface for StubCursorAdapter {
    fn supports(&self, _source: &Value) -> bool {
        false
    }

    fn as_cursor(&self) -> Option<&dyn CursorAdapterInterface> {
        Some(self)
    }
}

impl CursorAdapterInterface for StubCursorAdapter {
    fn resolve_cursor_order(
        &self,
        _source: &Value,
        _fields: Option<&[String]>,
        _direction: Option<&str>,
    ) -> Result<CursorOrder> {
        CursorOrder::by_identity("stub")
    }

    fn get_cursor_context(&self, _source: &Value, _context: Option<&str>) -> Result<String> {
        Ok(String::new())
    }

    fn slice_with_cursor(
        &self,
        _source: &Value,
        _boundary: Option<&CursorBoundary>,
        _limit: i64,
        _order: &CursorOrder,
    ) -> Result<CursorSlice> {
        Ok(self.slice.clone())
    }
}

/// `createCursorPagination($items, $hasMore)`.
fn create_cursor_pagination(items: Vec<Value>, has_more: bool) -> CursorPagination {
    let adapter = StubCursorAdapter {
        slice: CursorSlice::new(
            items.clone(),
            has_more.then(|| CursorBoundary::new(ints(&[10]))),
            None,
            has_more,
        ),
    };
    CursorPagination::new(CursorPaginationArgs::new(
        list(items),
        Arc::new(adapter),
        None,
        10,
        CursorOrder::by_fields(&["id"], "ASC").unwrap(),
        Arc::new(CursorCodec::new("test-secret").unwrap()),
        "test",
        PaginationUrlGenerator::with_base_path("/items"),
    ))
    .unwrap()
}

/// `range($from, $to)` as values.
fn values(from: i64, to: i64) -> Vec<Value> {
    (from..=to).map(Value::Int).collect()
}

#[test]
fn testEnglishFallbackForEmptyNumberedPaginationWithTotal() {
    let formatter = PaginationInfoFormatter::default();
    let pagination = create_pagination(list([]), 1, 10);

    assert_eq!("No items", formatter.format(&pagination).unwrap());
}

#[test]
fn testEnglishFallbackForEmptyCursorPagination() {
    let formatter = PaginationInfoFormatter::default();

    assert_eq!(
        "No items",
        formatter
            .format_cursor(&create_cursor_pagination(Vec::new(), false))
            .unwrap()
    );
}

#[test]
fn testEnglishFallbackForNumberedPaginationWithTotal() {
    let formatter = PaginationInfoFormatter::default();

    assert_eq!(
        "Showing 11-20 of 30",
        formatter
            .format(&create_pagination(range(1, 30), 2, 10))
            .unwrap()
    );
}

#[test]
fn testEnglishFallbackForNumberedPaginationWithoutTotal() {
    let formatter = PaginationInfoFormatter::default();
    let pagination = lookahead_pagination(range(1, 30), 2, 10);

    assert_eq!("Showing 11-20", formatter.format(&pagination).unwrap());
}

#[test]
fn testEnglishFallbackForCursorPaginationWithMore() {
    let formatter = PaginationInfoFormatter::default();

    assert_eq!(
        "Showing 3 items",
        formatter
            .format_cursor(&create_cursor_pagination(values(1, 3), true))
            .unwrap()
    );
}

#[test]
fn testEnglishFallbackPluralizesASingleItem() {
    let formatter = PaginationInfoFormatter::default();

    assert_eq!(
        "Showing 1 item",
        formatter
            .format_cursor(&create_cursor_pagination(values(1, 1), true))
            .unwrap()
    );
    assert_eq!(
        "Showing 1 item (last page)",
        formatter
            .format_cursor(&create_cursor_pagination(values(1, 1), false))
            .unwrap()
    );
}

#[test]
fn testEnglishFallbackForLastCursorPage() {
    let formatter = PaginationInfoFormatter::default();

    assert_eq!(
        "Showing 3 items (last page)",
        formatter
            .format_cursor(&create_cursor_pagination(values(1, 3), false))
            .unwrap()
    );
}

#[test]
fn testFormatWithTotal() {
    let translator = MockTranslator::expecting(
        "Showing %start%-%end% of %total%",
        &[("%start%", 11), ("%end%", 20), ("%total%", 100)],
        "Showing 11-20 of 100",
    );

    let formatter = PaginationInfoFormatter::new(Some(translator.clone()));
    let pagination = create_pagination(range(1, 100), 2, 10);

    let result = formatter.format(&pagination).unwrap();

    assert_eq!("Showing 11-20 of 100", result);
    translator.assert_called_once();
}

#[test]
fn testFormatWithoutTotal() {
    let translator = MockTranslator::expecting(
        "Showing %start%-%end%",
        &[("%start%", 11), ("%end%", 20)],
        "Showing 11-20",
    );

    let formatter = PaginationInfoFormatter::new(Some(translator.clone()));
    let pagination = lookahead_pagination(range(1, 100), 2, 10);

    let result = formatter.format(&pagination).unwrap();

    assert_eq!("Showing 11-20", result);
    translator.assert_called_once();
}

#[test]
fn testFormatFirstPage() {
    let translator = MockTranslator::expecting(
        "Showing %start%-%end% of %total%",
        &[("%start%", 1), ("%end%", 10), ("%total%", 50)],
        "Showing 1-10 of 50",
    );

    let formatter = PaginationInfoFormatter::new(Some(translator.clone()));
    let pagination = create_pagination(range(1, 50), 1, 10);

    let result = formatter.format(&pagination).unwrap();

    assert_eq!("Showing 1-10 of 50", result);
    translator.assert_called_once();
}

#[test]
fn testFormatLastPage() {
    let translator = MockTranslator::expecting(
        "Showing %start%-%end% of %total%",
        &[("%start%", 21), ("%end%", 25), ("%total%", 25)],
        "Showing 21-25 of 25",
    );

    let formatter = PaginationInfoFormatter::new(Some(translator.clone()));
    let pagination = create_pagination(range(1, 25), 3, 10);

    let result = formatter.format(&pagination).unwrap();

    assert_eq!("Showing 21-25 of 25", result);
    translator.assert_called_once();
}

#[test]
fn testFormatCursorNoItems() {
    let translator = MockTranslator::expecting("No items", &[], "No items");

    let formatter = PaginationInfoFormatter::new(Some(translator.clone()));
    let pagination = create_cursor_pagination(Vec::new(), false);

    let result = formatter.format_cursor(&pagination).unwrap();

    assert_eq!("No items", result);
    translator.assert_called_once();
}

#[test]
fn testFormatCursorWithMore() {
    let translator = MockTranslator::expecting(
        "Showing %count% item|Showing %count% items",
        &[("%count%", 10)],
        "Showing 10 items",
    );

    let formatter = PaginationInfoFormatter::new(Some(translator.clone()));
    let pagination = create_cursor_pagination(values(1, 10), true);

    let result = formatter.format_cursor(&pagination).unwrap();

    assert_eq!("Showing 10 items", result);
    translator.assert_called_once();
}

#[test]
fn testFormatNoItems() {
    let translator = MockTranslator::expecting("No items", &[], "No results");

    let formatter = PaginationInfoFormatter::new(Some(translator.clone()));
    // Page 5 of 3 pages = 0 items on this page
    let pagination = create_pagination(range(1, 30), 5, 10);

    let result = formatter.format(&pagination).unwrap();

    assert_eq!("No results", result);
    translator.assert_called_once();
}

#[test]
fn testFormatCursorLastPage() {
    let translator = MockTranslator::expecting(
        "Showing %count% item (last page)|Showing %count% items (last page)",
        &[("%count%", 5)],
        "Showing 5 items (last page)",
    );

    let formatter = PaginationInfoFormatter::new(Some(translator.clone()));
    let pagination = create_cursor_pagination(values(1, 5), false);

    let result = formatter.format_cursor(&pagination).unwrap();

    assert_eq!("Showing 5 items (last page)", result);
    translator.assert_called_once();
}
