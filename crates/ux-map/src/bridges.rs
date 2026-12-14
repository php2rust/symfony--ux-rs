//! The bridges `UXMapBundle::$bridges` lists, and which are installed.
//!
//! The bundle itself (configuration, services) is not ported yet; this
//! is the table that `UnsupportedSchemeException` reads. PHP's
//! `class_exists($bridge['renderer_factory'])` is true when the bridge
//! package is installed; a bridge crate reports that with
//! [`install_bridge`].
//!
//! Upstream: none

use std::collections::BTreeSet;
use std::sync::{PoisonError, RwLock};

/// A bridge of `UXMapBundle::$bridges`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bridge {
    /// The provider name (the DSN scheme).
    pub name: &'static str,
    /// `$bridge['renderer_factory']`.
    pub renderer_factory: &'static str,
}

/// `UXMapBundle::$bridges`.
pub const BRIDGES: &[Bridge] = &[
    Bridge {
        name: "google",
        renderer_factory: "Symfony\\UX\\Map\\Bridge\\Google\\Renderer\\GoogleRendererFactory",
    },
    Bridge {
        name: "leaflet",
        renderer_factory: "Symfony\\UX\\Map\\Bridge\\Leaflet\\Renderer\\LeafletRendererFactory",
    },
];

/// The bridges whose renderer factory class exists.
static INSTALLED: RwLock<BTreeSet<&'static str>> = RwLock::new(BTreeSet::new());

/// `UXMapBundle::$bridges[$name] ?? null`.
#[must_use]
pub fn bridge(name: &str) -> Option<&'static Bridge> {
    BRIDGES.iter().find(|bridge| bridge.name == name)
}

/// The installed bridges, also after a panic poisoned the lock.
#[expect(
    clippy::disallowed_methods,
    reason = "the set stays valid after a panic: inserts are atomic"
)]
fn recover<T>(result: Result<T, PoisonError<T>>) -> T {
    result.unwrap_or_else(PoisonError::into_inner)
}

/// Marks the bridge as installed: its renderer factory class exists.
pub fn install_bridge(name: &'static str) {
    recover(INSTALLED.write()).insert(name);
}

/// `class_exists($bridge['renderer_factory'])`.
#[must_use]
pub fn is_bridge_installed(name: &str) -> bool {
    recover(INSTALLED.read()).contains(name)
}
