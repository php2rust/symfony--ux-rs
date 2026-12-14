//! Port of `Symfony\UX\Map\Exception\UnsupportedSchemeException`: the
//! message names the bridge to install when the scheme is a known bridge
//! that is not installed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Exception/UnsupportedSchemeException.php

use crate::error::{Error, UNSUPPORTED_SCHEME_EXCEPTION};
use crate::renderer::dsn::Dsn;
use crate::bridges;

/// `new UnsupportedSchemeException($dsn)`.
#[must_use]
pub fn new(dsn: &Dsn) -> Error {
    let provider = dsn.get_scheme().to_string_lossy();
    if bridges::bridge(&provider).is_some() && !bridges::is_bridge_installed(&provider)
    {
        return Error::new(
            UNSUPPORTED_SCHEME_EXCEPTION,
            format!(
                "Unable to render maps via \"{provider}\" as the bridge is not installed. Try running \"composer require symfony/ux-{provider}-map\"."
            ),
        );
    }

    Error::new(
        UNSUPPORTED_SCHEME_EXCEPTION,
        format!("The renderer \"{provider}\" is not supported."),
    )
}
