//! `UXImageBundle::$bridges`: the provider bridges the bundle knows, by
//! DSN scheme, and which of them are installed (`class_exists` of their
//! factory).
//!
//! PHP keeps the map in a public static property that tests replace and
//! restore. Here [`set_for_thread`] replaces it for the current thread
//! until the returned guard drops, so tests that run in parallel do not
//! see each other's map.
//!
//! Upstream: symfony/ux-image src/UXImageBundle.php

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// One `$bridges` entry: `['factory' => class-string]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bridge {
    /// `$factory`.
    pub factory: String,
}

/// The default `UXImageBundle::$bridges`.
pub fn defaults() -> Vec<(String, Bridge)> {
    [
        (
            "cloudflare",
            "Symfony\\UX\\Image\\Bridge\\Cloudflare\\CloudflareProviderFactory",
        ),
        (
            "cloudinary",
            "Symfony\\UX\\Image\\Bridge\\Cloudinary\\CloudinaryProviderFactory",
        ),
        (
            "imagor",
            "Symfony\\UX\\Image\\Bridge\\Imagor\\ImagorProviderFactory",
        ),
        (
            "imgix",
            "Symfony\\UX\\Image\\Bridge\\Imgix\\ImgixProviderFactory",
        ),
        ("ipx", "Symfony\\UX\\Image\\Bridge\\Ipx\\IpxProviderFactory"),
        (
            "keycdn",
            "Symfony\\UX\\Image\\Bridge\\KeyCdn\\KeyCdnProviderFactory",
        ),
    ]
    .into_iter()
    .map(|(name, factory)| {
        (
            name.to_owned(),
            Bridge {
                factory: factory.to_owned(),
            },
        )
    })
    .collect()
}

thread_local! {
    static OVERRIDE: RefCell<Option<Vec<(String, Bridge)>>> = const { RefCell::new(None) };
}

/// The installed factory classes, as bridge crates register them.
static INSTALLED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// `UXImageBundle::$bridges`.
pub fn all() -> Vec<(String, Bridge)> {
    OVERRIDE.with_borrow(Clone::clone).unwrap_or_else(defaults)
}

/// `UXImageBundle::$bridges[$name] ?? null`.
pub fn get(name: &str) -> Option<Bridge> {
    all()
        .into_iter()
        .find(|(bridge, _)| bridge == name)
        .map(|(_, bridge)| bridge)
}

/// `class_exists($bridge['factory'])`.
pub fn is_installed(bridge: &Bridge) -> bool {
    is_class_installed(&bridge.factory)
}

/// `class_exists($factory)` for a provider factory class.
pub fn is_class_installed(factory: &str) -> bool {
    installed().contains(factory)
}

/// Records that the factory class `factory` exists (a bridge crate calls
/// this from its `register()`).
pub fn install(factory: &str) {
    installed().insert(factory.to_owned());
}

#[expect(
    clippy::disallowed_methods,
    reason = "the set holds names inserted whole, so a poisoned lock holds whole names"
)]
fn installed() -> MutexGuard<'static, BTreeSet<String>> {
    INSTALLED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Restores the previous `$bridges` of this thread when dropped.
#[derive(Debug)]
pub struct Restore {
    previous: Option<Vec<(String, Bridge)>>,
}

impl Drop for Restore {
    fn drop(&mut self) {
        let previous = self.previous.take();
        OVERRIDE.with_borrow_mut(|bridges| *bridges = previous);
    }
}

/// `UXImageBundle::$bridges = $bridges`, for this thread until the guard
/// drops.
#[must_use]
pub fn set_for_thread(bridges: Vec<(String, Bridge)>) -> Restore {
    let previous = OVERRIDE.with_borrow_mut(|current| current.replace(bridges));
    Restore { previous }
}
