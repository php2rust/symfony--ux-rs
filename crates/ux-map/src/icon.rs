//! The marker icons: `Icon` and its `UrlIcon`, `SvgIcon` and `UxIcon`
//! subclasses, `IconType`, and `UxIconRenderer`.
//!
//! Upstream: none

#[expect(clippy::module_inception, reason = "the port of Icon/Icon.php")]
pub mod icon;
pub mod ux_icon_renderer;

pub use icon::{Icon, IconType};
