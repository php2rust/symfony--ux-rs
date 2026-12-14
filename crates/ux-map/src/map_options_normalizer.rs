//! Port of `Symfony\UX\Map\MapOptionsNormalizer`: map options to an
//! array with their provider's name (`@provider`), and back.
//!
//! `MapOptionsNormalizer::$providers` (provider name to options class)
//! is a process-wide table here, changed with [`set_provider()`] and
//! [`unset_provider()`]. PHP calls `$class::fromArray()` on the class it
//! finds; here, a class's `fromArray()` is registered with
//! [`register_class()`] (the bridges do it for their options), and a
//! class without one is a class PHP cannot find.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/MapOptionsNormalizer.php src/Exception/UnableToDenormalizeOptionsException.php src/Exception/UnableToNormalizeOptionsException.php

#![expect(
    clippy::disallowed_types,
    reason = "options are an object that the map and the caller share (Arc), as PHP shares objects"
)]
#![expect(
    clippy::disallowed_methods,
    reason = "a table that a panic left behind is still a valid table"
)]

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php_value::{Key, PhpArray, Value};

use crate::error::{
    Error, UNABLE_TO_DENORMALIZE_OPTIONS_EXCEPTION, UNABLE_TO_NORMALIZE_OPTIONS_EXCEPTION,
};
use crate::map_options_interface::{FromArray, MapOptionsInterface};

/// `MapOptionsNormalizer::class`.
pub const CLASS: &str = "Symfony\\UX\\Map\\MapOptionsNormalizer";

/// `GoogleOptions::class`.
pub const GOOGLE_OPTIONS: &str = "Symfony\\UX\\Map\\Bridge\\Google\\GoogleOptions";
/// `LeafletOptions::class`.
pub const LEAFLET_OPTIONS: &str = "Symfony\\UX\\Map\\Bridge\\Leaflet\\LeafletOptions";

/// `self::KEY_PROVIDER`.
const KEY_PROVIDER: &str = "@provider";

/// `public static array $providers`.
static PROVIDERS: LazyLock<RwLock<Vec<(String, String)>>> = LazyLock::new(|| {
    RwLock::new(vec![
        ("google".to_owned(), GOOGLE_OPTIONS.to_owned()),
        ("leaflet".to_owned(), LEAFLET_OPTIONS.to_owned()),
    ])
});

/// The `fromArray()` of the options classes PHP can load.
static CLASSES: LazyLock<RwLock<HashMap<String, FromArray>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// `MapOptionsNormalizer::$providers[$name] = $class`.
pub fn set_provider(name: &str, class: &str) {
    let mut providers = PROVIDERS.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(entry) = providers.iter_mut().find(|(n, _)| n == name) {
        class.clone_into(&mut entry.1);
    } else {
        providers.push((name.to_owned(), class.to_owned()));
    }
}

/// `unset(MapOptionsNormalizer::$providers[$name])`.
pub fn unset_provider(name: &str) {
    PROVIDERS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|(n, _)| n != name);
}

/// Declares the options class `class` with its `fromArray()`.
pub fn register_class(class: &str, from_array: FromArray) {
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.to_owned(), from_array);
}

fn providers() -> Vec<(String, String)> {
    PROVIDERS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// `MapOptionsNormalizer::denormalize($array)`.
///
/// # Errors
///
/// `UnableToDenormalizeOptionsException` without a provider or for an
/// unknown one, `\Error` for a class PHP cannot find, and what the
/// class's `fromArray()` throws.
pub fn denormalize(array: &PhpArray) -> Result<Arc<dyn MapOptionsInterface>, Error> {
    let provider = array
        .get(&Key::from(KEY_PROVIDER))
        .filter(|v| !v.is_null())
        .cloned();
    let Some(provider) = provider else {
        return Err(denormalize_error(&format!(
            "the provider key \"{KEY_PROVIDER}\" is missing in the normalized options."
        )));
    };

    let mut array = array.clone();
    array.remove(&Key::from(KEY_PROVIDER));

    let providers = providers();
    let name = provider
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let class = match &provider {
        Value::String(_) | Value::Int(_) => providers
            .iter()
            .find(|(n, _)| Key::from(n.as_str()) == Key::from(name.as_str()))
            .map(|(_, class)| class.clone()),
        _ => None,
    };
    let Some(class) = class else {
        let supported: Vec<&str> = providers.iter().map(|(n, _)| n.as_str()).collect();
        return Err(denormalize_error(&format!(
            "the provider \"{name}\" is not supported. Supported providers are \"{}\".",
            supported.join("\", \"")
        )));
    };

    let from_array = CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class)
        .copied();
    let Some(from_array) = from_array else {
        return Err(Error::new("Error", format!("Class \"{class}\" not found")));
    };
    from_array(&array)
}

/// `MapOptionsNormalizer::normalize($options)`.
///
/// # Errors
///
/// `UnableToNormalizeOptionsException` for a class no provider has.
pub fn normalize(options: &dyn MapOptionsInterface) -> Result<PhpArray, Error> {
    let Some((provider, _)) = providers()
        .into_iter()
        .find(|(_, class)| class == options.class())
    else {
        return Err(Error::new(
            UNABLE_TO_NORMALIZE_OPTIONS_EXCEPTION,
            format!(
                "Unable to normalize the map options: the class \"{}\" is not supported.",
                options.class()
            ),
        ));
    };

    let mut array = options.to_array();
    array.insert(KEY_PROVIDER, Value::from(provider));

    Ok(array)
}

/// `new UnableToDenormalizeOptionsException($message)`.
fn denormalize_error(message: &str) -> Error {
    Error::new(
        UNABLE_TO_DENORMALIZE_OPTIONS_EXCEPTION,
        format!("Unable to denormalize the map options: {message}"),
    )
}
