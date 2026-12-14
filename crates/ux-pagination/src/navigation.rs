//! `Symfony\UX\Pagination\Navigation`: page links and their URLs.
//!
//! Upstream: none

#[expect(
    clippy::module_inception,
    reason = "upstream's Navigation/Navigation.php"
)]
pub mod navigation;
pub mod navigation_mode;
pub mod page_link;
pub mod pagination_url_generator;
pub mod query_string_policy;

pub use navigation::Navigation;
pub use navigation_mode::NavigationMode;
pub use page_link::PageLink;
pub use pagination_url_generator::PaginationUrlGenerator;
pub use query_string_policy::QueryStringPolicy;
