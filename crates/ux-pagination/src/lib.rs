//! Port of symfony/ux-pagination: offset, lookahead and cursor
//! pagination of arrays, callables and Doctrine queries, with page
//! navigation and URLs, Twig rendering and a bundle.
//!
//! Upstream: none

pub mod adapter;
pub mod config;
pub mod cursor;
pub mod cursor_pagination;
pub mod cursor_pagination_builder;
pub mod dependency_injection;
pub mod exception;
#[cfg(feature = "live-component")]
pub mod live_component;
pub mod navigation;
pub mod pagination;
pub mod pagination_builder;
pub mod pagination_info_formatter;
pub mod pagination_interface;
pub mod paginator;
pub mod php;
pub mod php_object;
mod sync;
pub mod test;
pub mod twig;
pub mod ux_pagination_bundle;

pub use cursor_pagination::{CursorPagination, CursorPaginationArgs};
pub use cursor_pagination_builder::{CursorPaginationBuilder, CursorPaginationBuilderArgs};
pub use dependency_injection::service_objects::register_classes;
pub use exception::{Error, Result};
pub use pagination::{Pagination, PaginationArgs, Total};
pub use pagination_builder::{PaginationBuilder, PaginationBuilderArgs};
pub use pagination_info_formatter::PaginationInfoFormatter;
pub use pagination_interface::{
    CursorPaginationInterface, NumberedPaginationInterface, PaginationInterface,
};
pub use paginator::{Paginator, PaginatorArgs, PaginatorInterface};
