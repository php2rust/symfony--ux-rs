//! Port of symfony/ux-upload v3.9.1: direct and resumable file uploads, with
//! a form type and a Live Component. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]
#![expect(
    clippy::disallowed_types,
    reason = "services, storages and uploads are shared, as PHP shares objects"
)]

pub mod command;
pub mod config;
pub mod controller;
pub mod dependency_injection;
pub mod event;
pub mod event_listener;
pub mod exception;
pub mod form;
#[cfg(feature = "live-component")]
pub mod live_component;
mod php;
pub mod policy;
pub mod routing;
pub mod security;
pub mod storage;
pub mod test;
pub mod token;
pub mod upload;
pub mod uploader;
pub mod uploader_interface;
pub mod uploader_locator;
pub mod url;
pub mod util;
pub mod ux_upload_bundle;
