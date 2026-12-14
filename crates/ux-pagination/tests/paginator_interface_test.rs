//! Port of tests/PaginatorInterfaceTest.php.
//!
//! PHP checks the contracts with reflection. Here the compiler checks
//! them: each constant names a method with the signature that PHP
//! expects. A method that PHP says is absent from an interface is not in
//! the Rust trait, so a call to it through the trait does not build.
//!
//! Upstream: symfony/ux-pagination tests/PaginatorInterfaceTest.php

use std::hint::black_box;

use php_value::{PhpArray, Value};
use symfony_ux_pagination::adapter::callable_pagination_adapter::{Counter, Slicer};
use symfony_ux_pagination::{
    CursorPagination, CursorPaginationBuilder, NumberedPaginationInterface, Pagination,
    PaginationBuilder, Paginator, PaginatorInterface, Result,
};

/// A `NumberedPaginationInterface`.
type Numbered = Box<dyn NumberedPaginationInterface>;

/// `paginate()` returns a `NumberedPaginationInterface`.
const PAGINATE: fn(&Paginator, Value, Option<i64>, Option<i64>) -> Result<Numbered> =
    <Paginator as PaginatorInterface>::paginate;

/// `query()` returns a `PaginationBuilder`.
const QUERY: fn(&Paginator, Value) -> Result<PaginationBuilder> =
    <Paginator as PaginatorInterface>::query;

/// `fromCallbacks()` returns a `PaginationBuilder`.
const FROM_CALLBACKS: fn(&Paginator, Slicer, Counter) -> Result<PaginationBuilder> =
    <Paginator as PaginatorInterface>::call_from_callbacks;

/// `cursor()` returns a `CursorPaginationBuilder`.
const CURSOR: fn(&Paginator, Value) -> Result<CursorPaginationBuilder> =
    <Paginator as PaginatorInterface>::cursor;

/// The transformation of an item.
type Transform = fn(Value) -> Value;

/// `Pagination::map()`, which is not on `PaginationInterface`.
const NUMBERED_MAP: fn(&Pagination, Transform) -> Result<Pagination> = Pagination::map;

/// `CursorPagination::map()`, which is not on `PaginationInterface`.
const CURSOR_MAP: fn(&CursorPagination, Transform) -> Result<CursorPagination> =
    CursorPagination::map;

/// `Pagination::throwOnOutOfRange()`, which is not on
/// `NumberedPaginationInterface`.
const THROW_ON_OUT_OF_RANGE: fn(&Pagination) -> Result<&Pagination> =
    Pagination::throw_on_out_of_range;

/// `Pagination::getMetadata()`.
const METADATA: fn(&Pagination) -> Result<PhpArray> = Pagination::get_metadata;

/// `Pagination::getLinks()`.
const LINKS: fn(&Pagination) -> Result<PhpArray> = Pagination::get_links;

/// `Pagination::getAbsoluteUrl()`.
const ABSOLUTE_URL: fn(&Pagination, i64) -> Result<String> = Pagination::get_absolute_url;

/// `CursorPagination::getLinks()`.
const CURSOR_LINKS: fn(&CursorPagination) -> Result<PhpArray> = CursorPagination::get_links;

#[test]
fn testPublicMethodsExposeTheSimpleAndBuilderContracts() {
    black_box((PAGINATE, QUERY, FROM_CALLBACKS, CURSOR));
}

#[test]
fn testCommonResultContractDoesNotExposeConfigurationOrTransformation() {
    black_box((NUMBERED_MAP, CURSOR_MAP));
}

#[test]
fn testNumberedResultContractDoesNotExposeFlowPolicies() {
    black_box(THROW_ON_OUT_OF_RANGE);
}

#[test]
fn testSerializationShapesStayOutOfTheResultInterfaces() {
    black_box((METADATA, LINKS, ABSOLUTE_URL, CURSOR_LINKS));
}
