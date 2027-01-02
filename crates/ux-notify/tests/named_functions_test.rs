//! Each function of the extension is known by its name, so a template that
//! is read at run time can use it.
//!
//! Upstream: none

use symfony_ux_notify::twig::notify_extension::NotifyExtension;
use twig::interpreter::functions::missing;

#[test]
fn each_callable_has_a_function() {
    assert_eq!(missing(&NotifyExtension), Vec::<String>::new());
}
