//! Port of `Symfony\UX\Inspector\Controller\InspectorController`: serves
//! the bundled inspector module to the script tag injected in the page.
//!
//! The file path is fixed and takes no parameter. The response
//! revalidates through an `ETag` (`hash_file('xxh128', $path)`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-inspector src/Controller/InspectorController.php

use std::fs;

use symfony_config::resource::xxh128;
use symfony_http_foundation::binary_file_response::{self, FileArgument};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

use crate::error::Error;

/// `InspectorController::class`.
pub const CLASS: &str = "Symfony\\UX\\Inspector\\Controller\\InspectorController";

/// `\dirname(__DIR__, 2).'/assets/dist/inspector.js'`: the module this
/// crate carries.
pub const INSPECTOR_JS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dist/inspector.js");

/// `final class InspectorController`.
#[derive(Debug, Default, Clone, Copy)]
pub struct InspectorController;

impl InspectorController {
    /// `__invoke($request)`: a `BinaryFileResponse`.
    ///
    /// # Errors
    ///
    /// The response's errors (a missing file).
    #[expect(clippy::unused_self, reason = "`__invoke()` is an instance method")]
    pub fn invoke(self, request: &mut Request) -> Result<Response, Error> {
        let path = INSPECTOR_JS;

        let mut response = binary_file_response::new(
            FileArgument::Path(path.as_bytes().to_vec()),
            200,
            [
                ("Content-Type", "text/javascript; charset=UTF-8"),
                ("Cache-Control", "private, no-cache"),
                ("X-Content-Type-Options", "nosniff"),
            ],
            false,
            None,
            false,
            false,
        )?;

        // "no-cache" revalidates on every navigation, so the validator is computed
        // on every page load. xxh128 reads the same bytes as the default sha256 for
        // a fraction of the time, and an ETag needs no cryptographic strength.
        let etag = fs::read(path).ok().map(|bytes| xxh128(&bytes));
        response.set_etag(etag.as_deref(), false)?;
        // Turns the response into a 304 when the browser already has this version.
        response.is_not_modified(request)?;

        Ok(response)
    }
}
