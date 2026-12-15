//! Port of `Symfony\UX\Pagination\LiveComponent\ComponentWithPaginationTrait`:
//! numbered pagination state and actions for a live component.
//!
//! The component owns its data source by returning a configured
//! [`PaginationBuilder`] from
//! [`create_pagination`](ComponentWithPaginationTrait::create_pagination).
//! The trait only applies the client-writable page state.
//!
//! The trait's properties are one [`PaginationState`] that the component
//! holds; [`ComponentWithPaginationTrait::pagination_state`] and
//! [`ComponentWithPaginationTrait::pagination_state_mut`] give it to the
//! trait. Its attributes (`#[LiveProp]` on `page`, `paginationRoute` and
//! `paginationRouteParams`, `#[LiveAction]` on `goToPage`, `nextPage` and
//! `previousPage`, `#[LiveArg('page')]`, `#[PostMount]` and `#[Required]`)
//! are class metadata: [`with_trait_attributes`] adds them to a
//! component's class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/LiveComponent/ComponentWithPaginationTrait.php

#![expect(
    clippy::disallowed_types,
    reason = "the cached result is shared with the caller (Arc), as PHP returns the same object"
)]

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_live_component::attribute::live_arg::LiveArg;
use symfony_ux_live_component::attribute::live_prop::{LiveProp, LivePropArgs, Writable};
use symfony_ux_live_component::attribute::{LiveComponentClass, MethodAttribute};
use symfony_ux_live_component::metadata::url_mapping::UrlMapping;

use crate::pagination_interface::{NumberedPaginationInterface as _, PaginationInterface as _};
use crate::{Error, Pagination, PaginationBuilder, Result};

/// The trait's properties.
#[derive(Debug, Clone)]
pub struct PaginationState {
    /// `#[LiveProp(writable: true, url: true, modifier: 'modifyPageProp')]
    /// public int $page = 1`.
    pub page: i64,
    /// `#[LiveProp] public ?string $paginationRoute`: the route of the
    /// page that first rendered the component.
    ///
    /// Captured on the initial render so that pagination links keep
    /// pointing to the page URL during live re-renders, whose own requests
    /// target the internal live component routes. An explicit `route()`
    /// call in `createPagination()` takes precedence.
    pub pagination_route: Option<String>,
    /// `#[LiveProp] public array $paginationRouteParams`.
    pub pagination_route_params: PhpArray,
    /// `private ?Pagination $paginationCache`.
    pagination_cache: Option<Arc<Pagination>>,
    /// `private ?RequestStack $paginationRequestStack`.
    pagination_request_stack: Option<RequestStack>,
}

impl Default for PaginationState {
    fn default() -> Self {
        Self {
            page: 1,
            pagination_route: None,
            pagination_route_params: PhpArray::new(),
            pagination_cache: None,
            pagination_request_stack: None,
        }
    }
}

/// `trait ComponentWithPaginationTrait`.
pub trait ComponentWithPaginationTrait {
    /// The trait's properties.
    fn pagination_state(&self) -> &PaginationState;

    /// The trait's properties, to change.
    fn pagination_state_mut(&mut self) -> &mut PaginationState;

    /// `createPagination()`: a builder configured for this component's
    /// data source and filters.
    ///
    /// # Errors
    ///
    /// What configuring the builder throws.
    fn create_pagination(&mut self) -> Result<PaginationBuilder>;

    /// `#[Required] setPaginationRequestStack($requestStack)` (internal).
    fn set_pagination_request_stack(&mut self, request_stack: RequestStack) {
        self.pagination_state_mut().pagination_request_stack = Some(request_stack);
    }

    /// `#[PostMount] capturePaginationRoute()` (internal).
    fn capture_pagination_route(&mut self) {
        let state = self.pagination_state();
        if state.pagination_route.is_some() {
            return;
        }

        let Some(request) = state
            .pagination_request_stack
            .as_ref()
            .and_then(RequestStack::get_current_request)
        else {
            return;
        };
        let (route, params) = request.with(|request| {
            (
                request.attributes().get("_route", Value::Null),
                request.attributes().get("_route_params", Value::Null),
            )
        });
        let Value::String(route) = route else {
            return;
        };
        if route.as_bytes().is_empty() || route.as_bytes().starts_with(b"ux_live_component") {
            return;
        }

        let mut filtered = PhpArray::new();
        if let Value::Array(params) = params {
            for (key, value) in params.iter() {
                if is_scalar(value) {
                    filtered.insert(key.clone(), value.clone());
                }
            }
        }
        let state = self.pagination_state_mut();
        state.pagination_route = Some(route.to_string_lossy().into_owned());
        state.pagination_route_params = filtered;
    }

    /// `modifyPageProp($liveProp)` (internal): aligns the URL parameter
    /// with the page parameter configured on the builder.
    ///
    /// # Errors
    ///
    /// What `createPagination()` throws.
    fn modify_page_prop(&mut self, live_prop: &LiveProp) -> Result<LiveProp> {
        let map_path = live_prop.url().is_some_and(|url| url.map_path);

        Ok(live_prop.with_url(Some(UrlMapping {
            as_: Some(
                self.create_pagination()?
                    .get_page_parameter_name()
                    .to_owned(),
            ),
            map_path,
        })))
    }

    /// `getPagination()`: the current numbered pagination result.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a page below 1; what
    /// `createPagination()` and `paginate()` throw.
    fn get_pagination(&mut self) -> Result<Arc<Pagination>> {
        let page = self.pagination_state().page;
        assert_page(page)?;

        if let Some(cache) = &self.pagination_state().pagination_cache
            && cache.get_current_page() == page
        {
            return Ok(Arc::clone(cache));
        }

        let mut builder = self.create_pagination()?;
        let state = self.pagination_state();
        if let Some(route) = &state.pagination_route
            && !builder.has_route()
        {
            builder = builder.route(route, state.pagination_route_params.clone())?;
        }

        let pagination = Arc::new(builder.paginate(Some(page))?);
        self.pagination_state_mut().pagination_cache = Some(Arc::clone(&pagination));
        Ok(pagination)
    }

    /// `#[LiveAction] goToPage(#[LiveArg('page')] int $page)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a page below 1.
    fn go_to_page(&mut self, page: i64) -> Result<()> {
        assert_page(page)?;

        let state = self.pagination_state_mut();
        state.page = page;
        state.pagination_cache = None;
        Ok(())
    }

    /// `#[LiveAction] nextPage()`.
    ///
    /// # Errors
    ///
    /// What `getPagination()` throws.
    fn next_page(&mut self) -> Result<()> {
        if self.get_pagination()?.has_next()? {
            let page = self.pagination_state().page;
            self.go_to_page(page + 1)?;
        }
        Ok(())
    }

    /// `#[LiveAction] previousPage()`.
    ///
    /// # Errors
    ///
    /// None in practice: the page stays at 1 or above.
    fn previous_page(&mut self) -> Result<()> {
        let page = self.pagination_state().page;
        if page > 1 {
            self.go_to_page(page - 1)?;
        }
        Ok(())
    }

    /// `resetPage()`: resets pagination after a filter or sort order
    /// changes.
    fn reset_page(&mut self) {
        let state = self.pagination_state_mut();
        state.page = 1;
        state.pagination_cache = None;
    }

    /// `getPaginationLinkAttributes()`: the link attributes for
    /// `ux_pagination()`, a closure of the link (`relation`, `url`, `page`,
    /// `cursor`).
    fn get_pagination_link_attributes(&self) -> fn(&PhpArray) -> PhpArray {
        pagination_link_attributes
    }
}

/// The closure of `getPaginationLinkAttributes()`.
#[must_use]
pub fn pagination_link_attributes(link: &PhpArray) -> PhpArray {
    let mut attributes = PhpArray::new();
    attributes.insert(Key::from("data-action"), Value::from("live#action:prevent"));
    attributes.insert(Key::from("data-live-action-param"), Value::from("goToPage"));
    attributes.insert(
        Key::from("data-live-page-param"),
        link.get(&Key::from("page")).cloned().unwrap_or(Value::Null),
    );
    attributes
}

/// `assertPage($page)`.
fn assert_page(page: i64) -> Result<()> {
    if page < 1 {
        return Err(Error::invalid_argument(
            "Page must be greater than or equal to 1.",
        ));
    }
    Ok(())
}

/// `is_scalar($value)`.
const fn is_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    )
}

/// The `#[LiveAction]` methods of the trait.
pub const LIVE_ACTIONS: [&str; 3] = ["goToPage", "nextPage", "previousPage"];

/// The `#[PostMount]` method of the trait.
pub const POST_MOUNT: &str = "capturePaginationRoute";

/// The `#[Required]` method of the trait.
pub const REQUIRED: &str = "setPaginationRequestStack";

/// The `#[LiveProp]` of each property of the trait.
///
/// # Panics
///
/// Never: the attributes are valid.
#[must_use]
pub fn live_props() -> Vec<(String, LiveProp)> {
    let live_prop = |args: LivePropArgs| LiveProp::new(args).unwrap_or_default();
    vec![
        (
            "page".to_owned(),
            live_prop(LivePropArgs {
                writable: Writable::Bool(true),
                url: Some(UrlMapping::default()),
                modifier: Some("modifyPageProp".to_owned()),
                ..LivePropArgs::default()
            }),
        ),
        ("paginationRoute".to_owned(), LiveProp::default()),
        ("paginationRouteParams".to_owned(), LiveProp::default()),
    ]
}

/// The `#[LiveArg]` of each parameter of the trait's actions: method,
/// parameter, attribute.
#[must_use]
pub fn live_args() -> Vec<(String, String, LiveArg)> {
    vec![(
        "goToPage".to_owned(),
        "page".to_owned(),
        LiveArg::new(Some("page")),
    )]
}

/// `use ComponentWithPaginationTrait;` in `class`: the trait's
/// `#[LiveProp]`s, `#[LiveAction]`s and `#[LiveArg]` added to its
/// attributes.
#[must_use]
pub fn with_trait_attributes(mut class: LiveComponentClass) -> LiveComponentClass {
    class.live_props.extend(live_props());
    class.method_attributes.extend(
        LIVE_ACTIONS
            .iter()
            .map(|action| ((*action).to_owned(), MethodAttribute::LiveAction)),
    );
    class.live_args.extend(live_args());
    class
}
