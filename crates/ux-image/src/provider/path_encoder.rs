//! `PathEncoder`: encodes a path for safe URL transmission.
//!
//! Upstream: symfony/ux-image src/Provider/PathEncoder.php

use php_value::url::rawurlencode;

/// `final class PathEncoder`.
#[derive(Debug, Clone, Copy)]
pub struct PathEncoder;

impl PathEncoder {
    /// `PathEncoder::encode($path)`.
    ///
    /// Each segment is rawurlencode'd individually, which keeps a "?", "#"
    /// or space inside a filename from being read as a query string, a
    /// fragment or a segment break. It does NOT neutralize dot-segments --
    /// rawurlencode('..') is '..' -- so this is only half of the path-safety
    /// invariant: [`crate::ImageTransformation`] rejects "." and ".."
    /// segments up front, and every provider must keep relying on it.
    pub fn encode(path: &str) -> String {
        path.trim_start_matches('/')
            .split('/')
            .map(|segment| String::from_utf8_lossy(&rawurlencode(segment.as_bytes())).into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }
}
