//! The tests of `UXUploadBundle`.
//!
//! Upstream: none

mod bundle_recorded;
mod missing_optional_dependency_test;
mod ux_upload_bundle_extension_test;

use std::sync::Arc;

use php_value::{Handle, PhpArray, Value};
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_ux_upload::form::upload_type;

use crate::helpers::{field, text};
use crate::test_kernel::Booted;

/// `new Session(new MockArraySessionStorage())`.
fn new_session() -> Arc<Session> {
    let storage = Arc::new(MockArraySessionStorage::new("MOCKSESSID", None));
    Arc::new(Session::new(storage, None, None, None).unwrap())
}

fn request(url: &str, create: Create, session: &Arc<Session>) -> Handle<Request> {
    let mut request = Request::create_with(url, create).unwrap();
    request.set_session(Arc::<Session>::clone(session));
    Handle::new(request)
}

fn request_stack(kernel: &Booted) -> RequestStack {
    RequestStackObject::stack(&kernel.get("test.request_stack")).unwrap()
}

/// `csrfTokenFor(…)`: the token of a new field, for the session.
fn csrf_token(kernel: &Booted, session: &Arc<Session>) -> String {
    let requests = request_stack(kernel);
    requests.push(request("/form", Create::default(), session));
    let form = form_factory_of(&kernel.get("test.form_factory"))
        .unwrap()
        .create(upload_type::CLASS, Value::Null, PhpArray::new())
        .unwrap();
    let Value::Array(values) = form.create_view(None).unwrap().var("stimulus_values") else {
        panic!("no stimulus values");
    };
    requests.pop();
    text(Some(&field(&values, "csrfToken")))
}
