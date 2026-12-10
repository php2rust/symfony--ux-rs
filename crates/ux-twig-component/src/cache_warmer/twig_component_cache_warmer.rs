//! Port of `Symfony\UX\TwigComponent\CacheWarmer\TwigComponentCacheWarmer`
//! (internal): warms the component properties cache, an optional cache
//! warmer.
//!
//! The container is a container object (the service locator the
//! `container.service_subscriber` tag gives); its
//! `ux.twig_component.component_properties` service is called through
//! `warmup()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-twig-component src/CacheWarmer/TwigComponentCacheWarmer.php

use std::iter;

use php_value::{Key, PhpArray, PhpObject, Thrown, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

/// `Symfony\UX\TwigComponent\CacheWarmer\TwigComponentCacheWarmer`.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\CacheWarmer\\TwigComponentCacheWarmer";

const INTERFACES: [&str; 3] = [
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface",
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface",
];

/// The id of the component properties service.
const COMPONENT_PROPERTIES: &str = "ux.twig_component.component_properties";

/// `ComponentProperties::class`.
const COMPONENT_PROPERTIES_CLASS: &str = "Symfony\\UX\\TwigComponent\\ComponentProperties";

/// `TwigComponentCacheWarmer`.
#[derive(Debug)]
pub struct TwigComponentCacheWarmer {
    /// `$container`.
    container: Value,
}

/// `$object->$method(...$arguments)` on a container object.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(target) = object else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
            0,
        ));
    };
    target.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", target.class()),
            0,
        ))
    })
}

impl TwigComponentCacheWarmer {
    /// `new TwigComponentCacheWarmer($container)`.
    #[must_use]
    pub const fn new(container: Value) -> Self {
        Self { container }
    }

    /// `getSubscribedServices()`.
    #[must_use]
    pub fn get_subscribed_services() -> PhpArray {
        php_array![COMPONENT_PROPERTIES => COMPONENT_PROPERTIES_CLASS]
    }

    /// `warmUp($cacheDir, $buildDir)`: the component properties'
    /// `warmup()`; no files to preload.
    ///
    /// # Errors
    ///
    /// What the container and the component properties throw.
    pub fn warm_up(&self, _cache_dir: &str, _build_dir: Option<&str>) -> Result<PhpArray, Thrown> {
        let properties = call(&self.container, "get", &[Value::from(COMPONENT_PROPERTIES)])?;
        call(&properties, "warmup", &[])?;
        Ok(PhpArray::new())
    }

    /// `isOptional()`.
    #[must_use]
    pub const fn is_optional() -> bool {
        true
    }
}

impl PhpObject for TwigComponentCacheWarmer {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        iter::once(CLASS)
            .chain(INTERFACES)
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "getSubscribedServices",
            "warmUp",
            "isOptional",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let text = |i: usize| {
            arguments
                .get(i)
                .filter(|v| !v.is_null())
                .and_then(Value::to_php_string)
                .map(|s| s.to_string_lossy().into_owned())
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "getsubscribedservices" => Ok(Value::Array(Self::get_subscribed_services())),
            "warmup" => self
                .warm_up(&text(0).unwrap_or_default(), text(1).as_deref())
                .map(Value::Array),
            "isoptional" => Ok(Value::Bool(Self::is_optional())),
            _ => return None,
        })
    }
}

/// Gives the class its Rust constructor; the metadata the registry
/// already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(CLASS)
        .map_or_else(
            || {
                ClassMetadata::class(CLASS)
                    .with_interfaces(&INTERFACES)
                    .with_file(
                        "vendor://symfony/ux-twig-component/src/CacheWarmer/TwigComponentCacheWarmer.php",
                    )
            },
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let container = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("container")))
                .cloned()
                .unwrap_or_default();
            Ok(Value::new_object(TwigComponentCacheWarmer::new(container)))
        });
    registry.add_class(metadata);
}
