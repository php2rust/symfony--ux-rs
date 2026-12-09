//! Port of `Symfony\UX\LiveComponent\Metadata\UrlMapping`: mapping
//! configuration to bind a `LiveProp` to a URL path or query parameter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Metadata/UrlMapping.php

/// `final class UrlMapping`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UrlMapping {
    /// `$as`: the name of the prop that appears in the URL. If `None`, the
    /// `LiveProp`'s field name is used.
    pub as_: Option<String>,
    /// `$mapPath`: true if the prop should be mapped to the path if it
    /// matches one of its parameters. Otherwise a query parameter will be
    /// used.
    pub map_path: bool,
}
