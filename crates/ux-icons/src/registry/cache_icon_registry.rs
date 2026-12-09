//! Port of `Symfony\UX\Icons\Registry\CacheIconRegistry` (internal): the
//! icons of another registry, kept in a cache pool and in memory.
//!
//! Upstream: symfony/ux-icons src/Registry/CacheIconRegistry.php

use std::collections::HashMap;
use std::sync::{self, Mutex, MutexGuard};

use php_value::value::new_object;
use php_value::{PhpArray, Value};
use psr_cache::Throwable;
use symfony_cache_contracts::CacheInterface;

use crate::exception::{Error, IconNotFoundException};
use crate::icon::Icon;
use crate::icon_registry_interface::IconRegistryInterface;

/// `CacheIconRegistry`.
pub struct CacheIconRegistry<R, C> {
    inner: R,
    cache: C,
    /// `$icons`: the icons fetched by this instance.
    icons: Mutex<HashMap<String, Icon>>,
}

/// An error of the inner registry, through the cache's callback.
#[expect(
    clippy::disallowed_types,
    reason = "psr-cache's Throwable is an Arc, as PHP shares a thrown exception"
)]
fn to_throwable(error: Error) -> Throwable {
    sync::Arc::new(error)
}

/// The error the cache gives back: the inner registry's own error, or
/// the cache's.
fn from_throwable(throwable: &Throwable) -> Error {
    throwable
        .downcast_ref::<Error>()
        .cloned()
        .unwrap_or_else(|| Error::Runtime(throwable.to_string()))
}

impl<R: IconRegistryInterface, C: CacheInterface> CacheIconRegistry<R, C> {
    /// `new CacheIconRegistry($inner, $cache)`.
    pub fn new(inner: R, cache: C) -> Self {
        Self {
            inner,
            cache,
            icons: Mutex::new(HashMap::new()),
        }
    }

    /// The inner registry.
    pub const fn inner(&self) -> &R {
        &self.inner
    }

    /// The cache pool.
    pub const fn cache(&self) -> &C {
        &self.cache
    }

    /// `get($name, $refresh)`: with `refresh`, the icon is fetched again
    /// from the inner registry (the cache's `beta: INF`).
    ///
    /// # Errors
    ///
    /// `IconNotFoundException` for a name that is not valid, and what the
    /// inner registry or the cache throws.
    pub fn get_with_refresh(&self, name: &str, refresh: bool) -> Result<Icon, Error> {
        if !refresh && let Some(icon) = self.memory()?.get(name).cloned() {
            return Ok(icon);
        }

        if !Icon::is_valid_name(name) {
            return Err(IconNotFoundException::new(format!(
                "The icon name \"{name}\" is not valid."
            ))
            .into());
        }

        let id = Icon::name_to_id(name)?;
        let mut callback = |_: &mut C::Item, _: &mut bool| -> Result<Value, Throwable> {
            self.inner
                .get(name)
                .map(new_object)
                .map(Value::Object)
                .map_err(to_throwable)
        };
        let value = self
            .cache
            .get(
                id.as_bytes(),
                &mut callback,
                refresh.then_some(f64::INFINITY),
                &mut PhpArray::new(),
            )
            .map_err(|e| from_throwable(&e))?;
        let icon = match &value {
            Value::Object(o) => o.downcast_ref::<Icon>().cloned(),
            _ => None,
        }
        .ok_or_else(|| {
            Error::Runtime(format!(
                "The cache entry of the icon \"{name}\" is not an icon."
            ))
        })?;

        self.memory()?.insert(name.to_owned(), icon.clone());

        Ok(icon)
    }

    /// `reset()`: forgets the icons fetched by this instance.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn reset(&self) -> Result<(), Error> {
        self.memory()?.clear();
        Ok(())
    }

    /// `$this->icons`.
    fn memory(&self) -> Result<MutexGuard<'_, HashMap<String, Icon>>, Error> {
        self.icons
            .lock()
            .map_err(|_| Error::Runtime("The CacheIconRegistry icons are not available".to_owned()))
    }
}

impl<R: IconRegistryInterface, C: CacheInterface> IconRegistryInterface
    for CacheIconRegistry<R, C>
{
    fn get(&self, name: &str) -> Result<Icon, Error> {
        self.get_with_refresh(name, false)
    }
}
