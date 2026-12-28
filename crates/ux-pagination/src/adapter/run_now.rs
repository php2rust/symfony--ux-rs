//! Runs a database call to the end where PHP code is synchronous (the
//! adapters' API is synchronous, DBAL's and the ORM's are async).
//!
//! A driver whose calls are done when their futures are first polled
//! (DBAL's `pdo_sqlite`, `pdo_mysql`, `pdo_pgsql`) needs no runtime: this
//! polls once. A call that suspends (a connection with the parameter
//! `async`) sends nothing to the server, and the caller gets a
//! `LogicException`.
//!
//! Upstream: none

use php2rust_doctrine_dbal::driver::poll_now;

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
    poll_now(future).unwrap_or_else(|| {
        Err(Error::Thrown {
            class: "LogicException".to_owned(),
            message: PENDING.to_owned(),
        })
    })
}

#[cfg(test)]
mod tests {
    use std::future;

    use super::*;

    #[test]
    fn a_call_that_does_not_wait_gives_its_result() {
        assert_eq!(run_now(async { Ok(3) }).ok(), Some(3));
    }

    #[test]
    fn a_call_that_waits_is_a_logic_exception() {
        let result = run_now(future::pending::<Result<()>>());

        assert!(matches!(
            result,
            Err(Error::Thrown { class, message })
                if class == "LogicException" && message == PENDING
        ));
    }
}
