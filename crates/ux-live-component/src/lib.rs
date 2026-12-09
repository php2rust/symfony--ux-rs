//! Port of symfony/ux-live-component v3.6.0: so far `LiveResponse`, the
//! utilities, the attributes, `LiveResponder` and the defer subscriber.
//! See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod attribute;
pub mod event_listener;
pub mod live_responder;
pub mod live_response;
pub mod metadata;
pub mod util;
