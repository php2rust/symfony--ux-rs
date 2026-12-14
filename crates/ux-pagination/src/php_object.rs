//! How PHP code (Twig templates) sees the result classes: `Pagination`,
//! `CursorPagination`, `Navigation` and `PageLink` as objects, with
//! their public methods and properties.
//!
//! A template calls `pagination.hasNext()`, reads `pagination.info`
//! (`getInfo()`) and iterates `pagination.pages` (`getPages()`): these
//! go through [`PhpObject::call_method`] and [`PhpObject::traverse`].
//! `map()` and `throwOnOutOfRange()` are not callable from templates:
//! one takes a PHP callable, the other returns the same object.
//!
//! [`pagination_of`] gives the [`PaginationInterface`] of an object value;
//! [`register_pagination_class`] adds another class that implements it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Pagination.php src/CursorPagination.php src/Navigation/Navigation.php src/Navigation/PageLink.php src/PaginationInterface.php

use std::sync::RwLock;

use php_value::object::ArrayIterator;
use php_value::{PhpArray, PhpObject, Thrown, Value};

use crate::cursor_pagination::CursorPagination;
use crate::navigation::{Navigation, PageLink};
use crate::pagination::Pagination;
use crate::pagination_interface::{
    CURSOR_PAGINATION_INTERFACE, CursorPaginationInterface, NUMBERED_PAGINATION_INTERFACE,
    NumberedPaginationInterface, PAGINATION_INTERFACE, PaginationInterface,
};
use crate::{Result, sync};

/// Gives the `PaginationInterface` of an object of a class, or `None`.
pub type PaginationCaster = for<'a> fn(&'a dyn PhpObject) -> Option<&'a dyn PaginationInterface>;

/// The casters of [`register_pagination_class`].
static CASTERS: RwLock<Vec<PaginationCaster>> = RwLock::new(Vec::new());

/// Adds a class that implements `PaginationInterface` (a third-party
/// result): [`pagination_of`] then accepts its objects.
pub fn register_pagination_class(caster: PaginationCaster) {
    let mut casters = sync::write(&CASTERS);
    if !casters.contains(&caster) {
        casters.push(caster);
    }
}

/// `$value instanceof PaginationInterface`: the interface of a
/// `Pagination`, a `CursorPagination` or an object of a registered class.
#[must_use]
pub fn pagination_of(value: &Value) -> Option<&dyn PaginationInterface> {
    let object = value.as_object()?;
    if let Some(pagination) = object.downcast_ref::<Pagination>() {
        return Some(pagination);
    }
    if let Some(pagination) = object.downcast_ref::<CursorPagination>() {
        return Some(pagination);
    }
    let casters = sync::read(&CASTERS);
    casters.iter().find_map(|caster| caster(object.as_ref()))
}

/// `ArgumentCountError` / `TypeError` of a method argument.
fn int_argument(class: &str, method: &str, arguments: &[Value]) -> Result<i64, Thrown> {
    match arguments.first() {
        Some(Value::Int(value)) => Ok(*value),
        Some(other) => Err(Thrown::new(
            "TypeError",
            format!(
                "{class}::{method}(): Argument #1 must be of type int, {} given",
                other.debug_type()
            ),
            0,
        )),
        None => Err(Thrown::new(
            "ArgumentCountError",
            format!(
                "Too few arguments to function {class}::{method}(), 0 passed and exactly 1 expected"
            ),
            0,
        )),
    }
}

/// A nullable int.
fn nullable_int(value: Option<i64>) -> Value {
    value.map_or(Value::Null, Value::Int)
}

/// A nullable string.
fn nullable_string(value: Option<String>) -> Value {
    value.map_or(Value::Null, |value| Value::from(value.as_str()))
}

/// A PHP list of the items.
fn list(items: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(items))
}

/// `PaginationInterface` methods, shared by both results.
fn common_method(pagination: &dyn PaginationInterface, method: &str) -> Option<Result<Value>> {
    Some(match method {
        "getiterator" => pagination
            .get_items()
            .map(|items| Value::new_object(ArrayIterator::new(PhpArray::list(items)))),
        "getitems" => pagination.get_items().map(list),
        "count" => pagination.count().map(Value::Int),
        "getitemsperpage" => Ok(Value::Int(pagination.get_items_per_page())),
        "isempty" => pagination.is_empty().map(Value::Bool),
        "hasnext" => pagination.has_next().map(Value::Bool),
        "hasprevious" => pagination.has_previous().map(Value::Bool),
        "getnexturl" => pagination.get_next_url().map(nullable_string),
        "getpreviousurl" => pagination.get_previous_url().map(nullable_string),
        "getinfo" => pagination.get_info().map(|info| Value::from(info.as_str())),
        "jsonserialize" => pagination.json_serialize().map(Value::Array),
        _ => return None,
    })
}

/// Whether `class` is one of the interfaces of a pagination result.
fn is_pagination_interface(class: &str) -> bool {
    [
        PAGINATION_INTERFACE,
        "Countable",
        "IteratorAggregate",
        "Traversable",
        "JsonSerializable",
    ]
    .iter()
    .any(|interface| interface.eq_ignore_ascii_case(class))
}

/// The items of a result, as `foreach` gives them.
fn traverse_items(pagination: &dyn PaginationInterface) -> Result<Vec<(Value, Value)>, Thrown> {
    let items = pagination.get_items().map_err(Thrown::from)?;
    Ok(items
        .into_iter()
        .enumerate()
        .map(|(index, item)| (Value::Int(i64::try_from(index).unwrap_or(i64::MAX)), item))
        .collect())
}

/// The count of a result.
fn count_of(pagination: &dyn PaginationInterface) -> Result<i64, Thrown> {
    pagination.count().map_err(Thrown::from)
}

/// The methods `Pagination` gives templates.
const PAGINATION_METHODS: &[&str] = &[
    "getIterator",
    "getItems",
    "count",
    "getCurrentPage",
    "getItemsPerPage",
    "getFirstItemNumber",
    "getLastItemNumber",
    "getPageParameterName",
    "getTotalItems",
    "getTotalPages",
    "isEmpty",
    "hasNext",
    "hasPrevious",
    "isFirst",
    "isLast",
    "isOutOfRange",
    "getUrl",
    "getAbsoluteUrl",
    "getNextUrl",
    "getPreviousUrl",
    "getFirstUrl",
    "getLastUrl",
    "getPages",
    "getMetadata",
    "getLinks",
    "jsonSerialize",
    "getInfo",
];

impl Pagination {
    /// A method of `Pagination`.
    fn php_method(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let lower = method.to_ascii_lowercase();
        if let Some(result) = common_method(self, &lower) {
            return Some(result.map_err(Thrown::from));
        }
        let result = match lower.as_str() {
            "getcurrentpage" => Ok(Value::Int(self.get_current_page())),
            "getfirstitemnumber" => self.get_first_item_number().map(nullable_int),
            "getlastitemnumber" => self.get_last_item_number().map(nullable_int),
            "getpageparametername" => Ok(Value::from(self.get_page_parameter_name().as_str())),
            "gettotalitems" => self.get_total_items().map(nullable_int),
            "gettotalpages" => self.get_total_pages().map(nullable_int),
            "isfirst" => Ok(Value::Bool(self.is_first())),
            "islast" => self.is_last().map(Value::Bool),
            "isoutofrange" => self.is_out_of_range().map(Value::Bool),
            "geturl" | "getabsoluteurl" => {
                let page = match int_argument(Self::CLASS, method, arguments) {
                    Ok(page) => page,
                    Err(thrown) => return Some(Err(thrown)),
                };
                if lower == "geturl" {
                    self.get_url(page)
                } else {
                    self.get_absolute_url(page)
                }
                .map(|url| Value::from(url.as_str()))
            }
            "getfirsturl" => self.get_first_url().map(|url| Value::from(url.as_str())),
            "getlasturl" => self.get_last_url().map(nullable_string),
            "getpages" => self.get_pages().map(Value::new_object),
            "getmetadata" => self.get_metadata().map(Value::Array),
            "getlinks" => self.get_links().map(Value::Array),
            _ => return None,
        };
        Some(result.map_err(Thrown::from))
    }
}

impl PhpObject for Pagination {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The properties are private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_pagination_interface(class) || NUMBERED_PAGINATION_INTERFACE.eq_ignore_ascii_case(class)
    }

    fn methods(&self) -> Vec<String> {
        PAGINATION_METHODS.iter().map(|&m| m.to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.php_method(name, arguments)
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(count_of(self))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(traverse_items(self))
    }
}

/// The methods `CursorPagination` gives templates.
const CURSOR_PAGINATION_METHODS: &[&str] = &[
    "getIterator",
    "getItems",
    "count",
    "getItemsPerPage",
    "getCursor",
    "isEmpty",
    "hasNext",
    "hasPrevious",
    "getNextCursor",
    "getPreviousCursor",
    "getNextUrl",
    "getPreviousUrl",
    "getCursorUrl",
    "getLinks",
    "jsonSerialize",
    "getInfo",
];

impl CursorPagination {
    /// A method of `CursorPagination`.
    fn php_method(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let lower = method.to_ascii_lowercase();
        if let Some(result) = common_method(self, &lower) {
            return Some(result.map_err(Thrown::from));
        }
        let result = match lower.as_str() {
            "getcursor" => Ok(nullable_string(self.get_cursor())),
            "getnextcursor" => self.get_next_cursor().map(nullable_string),
            "getpreviouscursor" => self.get_previous_cursor().map(nullable_string),
            "getcursorurl" => match arguments.first() {
                Some(Value::String(cursor)) => self
                    .get_cursor_url(&cursor.to_string_lossy())
                    .map(|url| Value::from(url.as_str())),
                other => {
                    return Some(Err(Thrown::new(
                        "TypeError",
                        format!(
                            "{}::getCursorUrl(): Argument #1 ($cursor) must be of type string, {} given",
                            Self::CLASS,
                            other.map_or_else(|| "null".to_owned(), Value::debug_type)
                        ),
                        0,
                    )));
                }
            },
            "getlinks" => self.get_links().map(Value::Array),
            _ => return None,
        };
        Some(result.map_err(Thrown::from))
    }
}

impl PhpObject for CursorPagination {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The properties are private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_pagination_interface(class) || CURSOR_PAGINATION_INTERFACE.eq_ignore_ascii_case(class)
    }

    fn methods(&self) -> Vec<String> {
        CURSOR_PAGINATION_METHODS
            .iter()
            .map(|&m| m.to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.php_method(name, arguments)
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(count_of(self))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(traverse_items(self))
    }
}

/// The links of a navigation, as `foreach` gives them.
fn navigation_links(navigation: &Navigation) -> Result<Vec<(Value, Value)>, Thrown> {
    let links = navigation.links().map_err(Thrown::from)?;
    Ok(links
        .into_iter()
        .enumerate()
        .map(|(index, link)| {
            (
                Value::Int(i64::try_from(index).unwrap_or(i64::MAX)),
                Value::new_object(link),
            )
        })
        .collect())
}

impl PhpObject for Navigation {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The properties are private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["IteratorAggregate", "Traversable", "Countable"]
            .iter()
            .any(|interface| interface.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["getIterator".to_owned(), "count".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "count" => Some(self.count().map(Value::Int).map_err(Thrown::from)),
            "getiterator" => Some(navigation_links(self).map(|links| {
                let links = links.into_iter().map(|(_, link)| link);
                Value::new_object(ArrayIterator::new(PhpArray::list(links)))
            })),
            _ => None,
        }
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(self.count().map_err(Thrown::from))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(navigation_links(self))
    }
}

impl PhpObject for PageLink {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The `public readonly` properties.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("page", Value::Int(self.page));
        properties.insert("url", Value::from(self.url.as_str()));
        properties.insert("isCurrent", Value::Bool(self.is_current));
        properties.insert("isGap", Value::Bool(self.is_gap));
        properties
    }

    fn methods(&self) -> Vec<String> {
        ["getPage", "getUrl", "isCurrent", "isGap"]
            .iter()
            .map(|&m| m.to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getpage" => Value::Int(self.page),
            "geturl" => Value::from(self.url.as_str()),
            "iscurrent" => Value::Bool(self.is_current),
            "isgap" => Value::Bool(self.is_gap),
            _ => return None,
        }))
    }
}
