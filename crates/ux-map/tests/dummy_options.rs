//! Port of `Symfony\UX\Map\Tests\DummyOptions`: map options of a
//! `dummy` provider.
//!
//! Upstream: symfony/ux-map tests/DummyOptions.php

#![expect(
    clippy::disallowed_types,
    reason = "options are shared objects (Arc), as PHP shares objects"
)]

use std::sync::{Arc, MutexGuard};

use php_value::{PhpArray, PhpString, Value, php_array};
use symfony_ux_map::map_options_interface::MapOptionsInterface;
use symfony_ux_map::{Error, map_options_normalizer};

use crate::support::{get, providers_lock};

/// `DummyOptions::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\Tests\\DummyOptions";

/// `final class DummyOptions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DummyOptions {
    map_id: PhpString,
    map_type: PhpString,
}

impl DummyOptions {
    /// `new DummyOptions($mapId, $mapType)`.
    pub fn new(map_id: &str, map_type: &str) -> Self {
        Self {
            map_id: PhpString::from(map_id),
            map_type: PhpString::from(map_type),
        }
    }

    /// `fromArray($array)`.
    #[expect(clippy::unnecessary_wraps, reason = "the FromArray signature")]
    fn from_array(array: &PhpArray) -> Result<Arc<dyn MapOptionsInterface>, Error> {
        let string = |key| match get(array, key) {
            Value::String(s) => s,
            other => panic!("{key}: {other:?}"),
        };
        Ok(Arc::new(Self {
            map_id: string("mapId"),
            map_type: string("mapType"),
        }))
    }
}

impl MapOptionsInterface for DummyOptions {
    fn class(&self) -> &str {
        CLASS
    }

    fn to_array(&self) -> PhpArray {
        php_array!["mapId" => self.map_id.clone(), "mapType" => self.map_type.clone()]
    }
}

/// `registerToNormalizer()` for the time the guard lives, then
/// `unregisterFromNormalizer()` (the test's `tearDown()`); other tests
/// that use the providers wait meanwhile.
pub struct Registered {
    _lock: MutexGuard<'static, ()>,
}

impl Drop for Registered {
    fn drop(&mut self) {
        map_options_normalizer::unset_provider("dummy");
    }
}

/// `DummyOptions::registerToNormalizer()`.
pub fn register_to_normalizer() -> Registered {
    let lock = providers_lock();
    map_options_normalizer::register_class(CLASS, DummyOptions::from_array);
    map_options_normalizer::set_provider("dummy", CLASS);
    Registered { _lock: lock }
}
