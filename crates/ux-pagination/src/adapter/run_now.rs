//! Runs a database call to the end where PHP code is synchronous (the
//! adapters' API is synchronous, DBAL's and the ORM's are async).
//!
//! A driver whose calls are done when their futures are first polled
//! (DBAL's `pdo_sqlite`, `pdo_mysql`, `pdo_pgsql`) needs no runtime: this
//! polls once. A call that suspends is dropped, and the caller gets a
//! `LogicException`.
//!
//! Upstream: none

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use crate::{Error, Result};

/// The message of the error for a call that did not finish at once.
pub const PENDING: &str = "Pagination adapters run database calls synchronously; this database driver suspended the call.";

/// Runs `future` to the end now, or fails with a `LogicException` when it
/// suspends.
///
/// # Errors
///
/// The future's own error, or the `LogicException` when it suspended.
pub fn run_now<T>(future: impl Future<Output = Result<T>>) -> Result<T> {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(result) => result,
        Poll::Pending => Err(Error::Thrown {
            class: "LogicException".to_owned(),
            message: PENDING.to_owned(),
        }),
    }
}
