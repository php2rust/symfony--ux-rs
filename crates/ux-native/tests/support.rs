//! Helpers the tests share: upstream's `createMock(HttpKernelInterface)`
//! and `createRequestEvent()`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the kernel is shared (Arc), as PHP shares objects"
)]

use std::sync::Arc;

use php_value::Handle;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};

/// `HttpKernelInterface::MAIN_REQUEST`.
pub const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
/// `HttpKernelInterface::SUB_REQUEST`.
pub const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

/// `$this->createMock(HttpKernelInterface::class)`: the listeners never
/// call it.
struct MockKernel;

impl HttpKernelInterface for MockKernel {
    fn handle(
        &self,
        _request: &RequestHandle,
        _request_type: i64,
        _catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        unreachable!("the listeners do not call the kernel")
    }
}

/// `createRequestEvent($request, $requestType)`.
pub fn create_request_event(request: &Handle<Request>, request_type: i64) -> RequestEvent {
    let kernel: KernelRef = Arc::new(MockKernel);
    RequestEvent::new(kernel, request.clone(), Some(request_type))
}
