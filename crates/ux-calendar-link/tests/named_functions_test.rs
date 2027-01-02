//! Each function of the extension is known by its name, so a template that
//! is read at run time can use it.
//!
//! Upstream: none

use symfony_ux_calendar_link::twig::ux_calendar_link_extension::UxCalendarLinkExtension;
use twig::interpreter::functions::missing;

#[test]
fn each_callable_has_a_function() {
    assert_eq!(missing(&UxCalendarLinkExtension), Vec::<String>::new());
}
