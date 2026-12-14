//! Shared setup of the Twig tests: environments over the compiled
//! template sets (build.rs), the `|trans` stub, and paginations.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig shares environments, extensions and loaders (Rc), and adapters are shared (Arc)"
)]

use std::rc::Rc;
use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};
use symfony_ux_pagination::adapter::{
    ArrayPaginationAdapter, CursorAdapterInterface, PaginationAdapterInterface, SharedAdapter,
};
use symfony_ux_pagination::cursor::{CursorBoundary, CursorCodec, CursorOrder, CursorSlice};
use symfony_ux_pagination::navigation::pagination_url_generator::UrlGeneratorArgs;
use symfony_ux_pagination::navigation::{Navigation, PaginationUrlGenerator};
use symfony_ux_pagination::php_object::{pagination_of, register_pagination_class};
use symfony_ux_pagination::{
    CursorPagination, CursorPaginationArgs, NumberedPaginationInterface, Pagination,
    PaginationArgs, PaginationInterface, Result,
};
use twig::extension::Extension;
use twig::loader::CompiledArrayLoader;
use twig::util::callable_arguments::Parameter;
use twig::{Environment, EnvironmentOptions, TwigCallable};

use crate::generated;
use crate::support::{assoc, list, range};

/// The `|trans` stub, as the environment sees it.
struct TransStubExtension;

impl Extension for TransStubExtension {
    fn name(&self) -> &'static str {
        "TransStubExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::filter("trans", Some("Closure")).rust(
            "crate::support::trans_stub",
            vec![Parameter::required("key")],
        )]
    }
}

/// The environment of the compiled set `name`: its loader, its
/// `strict_variables` option and, when it has it, the `|trans` stub.
pub fn environment(name: &str) -> Rc<Environment> {
    let set = generated::set(name);
    let mut extensions: Vec<Rc<dyn Extension>> = Vec::new();
    if set.trans {
        extensions.push(Rc::new(TransStubExtension));
    }
    let options = EnvironmentOptions {
        strict_variables: set.strict_variables,
        ..EnvironmentOptions::default()
    };
    let env = Environment::with_options(extensions, options).unwrap();
    env.set_loader(Rc::new(CompiledArrayLoader {
        templates: set.templates,
    }));
    Rc::new(env)
}

/// `createTwig($templates)` of the extension and renderer tests: an
/// `ArrayLoader` with `strict_variables`.
pub fn create_twig(name: &str) -> Rc<Environment> {
    environment(name)
}

/// `new PaginationUrlGenerator(queryParam: $queryParam, basePath: $basePath)`.
pub fn url_generator(base_path: &str, query_param: Option<&str>) -> PaginationUrlGenerator {
    PaginationUrlGenerator::new(UrlGeneratorArgs {
        query_param: query_param.map(str::to_owned),
        base_path: Some(base_path.to_owned()),
        ..UrlGeneratorArgs::default()
    })
}

/// `new Pagination(source: range(1, $count), adapter: new
/// ArrayPaginationAdapter(), currentPage: $page, perPage: $perPage,
/// paginationUrlGenerator: $generator, lookahead: $lookahead)`.
pub fn pagination_of_range(
    count: i64,
    page: i64,
    per_page: i64,
    generator: PaginationUrlGenerator,
    lookahead: bool,
) -> Pagination {
    let adapter: SharedAdapter = Arc::new(ArrayPaginationAdapter::new());
    Pagination::new(PaginationArgs {
        lookahead,
        ..PaginationArgs::new(range(1, count), adapter, page, per_page, generator)
    })
    .unwrap()
}

/// A numbered pagination of `range(1, $count)` under `/items`, as a value.
pub fn numbered(count: i64, page: i64, per_page: i64) -> Value {
    Value::new_object(pagination_of_range(
        count,
        page,
        per_page,
        PaginationUrlGenerator::with_base_path("/items"),
        false,
    ))
}

/// A cursor pagination of `$source` by `id` under `/items`, as a value.
pub fn cursor_pagination(source: Value, adapter: SharedAdapter) -> Value {
    Value::new_object(
        CursorPagination::new(CursorPaginationArgs::new(
            source,
            adapter,
            None,
            10,
            CursorOrder::by_fields(&["id"], "ASC").unwrap(),
            Arc::new(CursorCodec::new("test-secret").unwrap()),
            "test",
            PaginationUrlGenerator::with_base_path("/items"),
        ))
        .unwrap(),
    )
}

/// `array_map(static fn (int $id): array => ['id' => $id], range(1, $count))`.
pub fn id_rows(count: i64) -> Value {
    list((1..=count).map(|id| assoc(&[("id", Value::Int(id))])))
}

/// `$pagination->getInfo()` of a pagination value.
pub fn info(pagination: &Value) -> String {
    pagination_of(pagination).unwrap().get_info().unwrap()
}

/// `createStub(CursorAdapterInterface::class)` whose `sliceWithCursor()`
/// gives `range(1, 10)`, a next boundary `[10]` and more items.
#[derive(Debug)]
pub struct StubCursorAdapter;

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
        CursorOrder::by_identity("")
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
        let Value::Array(items) = range(1, 10) else {
            unreachable!("range() is an array");
        };
        Ok(CursorSlice::new(
            items.values().cloned().collect(),
            Some(CursorBoundary::new(vec![Value::Int(10)])),
            None,
            true,
        ))
    }
}

/// `createStub(PaginationInterface::class)` or
/// `createMock(NumberedPaginationInterface::class)`: every method gives
/// its type's default, but `hasNext()`; `getPages()` must not be called.
#[derive(Debug, Clone, Copy, Default)]
#[expect(clippy::struct_excessive_bools, reason = "one flag per stubbed answer")]
pub struct StubPagination {
    /// Whether it is a `NumberedPaginationInterface`.
    pub numbered: bool,
    /// `hasNext()`.
    pub has_next: bool,
}

impl StubPagination {
    const CLASS: &'static str = "MockObject_PaginationInterface";

    /// The stub as a value, its class registered as a pagination.
    pub fn value(self) -> Value {
        register_pagination_class(|object| {
            object
                .downcast_ref::<Self>()
                .map(|stub| stub as &dyn PaginationInterface)
        });
        Value::new_object(self)
    }
}

impl PhpObject for StubPagination {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl PaginationInterface for StubPagination {
    fn as_numbered(&self) -> Option<&dyn NumberedPaginationInterface> {
        self.numbered
            .then_some(self as &dyn NumberedPaginationInterface)
    }

    fn get_items(&self) -> Result<Vec<Value>> {
        Ok(Vec::new())
    }

    fn count(&self) -> Result<i64> {
        Ok(0)
    }

    fn get_items_per_page(&self) -> i64 {
        0
    }

    fn has_next(&self) -> Result<bool> {
        Ok(self.has_next)
    }

    fn has_previous(&self) -> Result<bool> {
        Ok(false)
    }

    fn get_next_url(&self) -> Result<Option<String>> {
        Ok(None)
    }

    fn get_previous_url(&self) -> Result<Option<String>> {
        Ok(None)
    }

    fn get_info(&self) -> Result<String> {
        Ok(String::new())
    }

    fn json_serialize(&self) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }
}

impl NumberedPaginationInterface for StubPagination {
    fn get_current_page(&self) -> i64 {
        0
    }

    fn get_page_parameter_name(&self) -> String {
        String::new()
    }

    fn get_total_items(&self) -> Result<Option<i64>> {
        Ok(None)
    }

    fn get_total_pages(&self) -> Result<Option<i64>> {
        Ok(None)
    }

    fn get_first_item_number(&self) -> Result<Option<i64>> {
        Ok(None)
    }

    fn get_last_item_number(&self) -> Result<Option<i64>> {
        Ok(None)
    }

    fn get_url(&self, _page: i64) -> Result<String> {
        Ok(String::new())
    }

    fn get_first_url(&self) -> Result<String> {
        Ok(String::new())
    }

    fn get_last_url(&self) -> Result<Option<String>> {
        Ok(None)
    }

    fn get_pages(&self) -> Result<Navigation> {
        panic!("$pagination->expects(self::never())->method('getPages')");
    }

    fn is_first(&self) -> bool {
        false
    }

    fn is_last(&self) -> Result<bool> {
        Ok(false)
    }

    fn is_out_of_range(&self) -> Result<bool> {
        Ok(false)
    }
}
