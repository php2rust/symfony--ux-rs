//! Each function of the extension is known by its name, so a template that
//! is read at run time can use it.
//!
//! Upstream: none

use symfony_http_foundation::request_stack::RequestStack;
use symfony_ux_native::twig::native_extension::NativeExtension;
use twig::interpreter::functions::missing;

#[test]
fn each_callable_has_a_function() {
    assert_eq!(
        missing(&NativeExtension::new(RequestStack::default())),
        Vec::<String>::new()
    );
}
