//! Port of `Symfony\UX\Map\Live\ComponentWithMapTrait`: a live component
//! that keeps a [`Map`] in its `map` live prop.
//!
//! The component holds the trait's property `$map`, and gives it to the
//! trait with [`ComponentWithMapTrait::map_property`] and
//! [`ComponentWithMapTrait::set_map_property`]. The trait's attributes are
//! class metadata, so the component's class declares them:
//!
//! - `#[LiveProp(hydrateWith: 'hydrateMap', dehydrateWith:
//!   'dehydrateMap')]` and `#[ExposeInTemplate(getter: 'getMap')]` on the
//!   property `map` of the type [`PROPERTY_TYPE`];
//! - `#[PostMount]` on the method `initializeMap`.
//!
//! The component's `PhpObject::call_method()` gives the calls of these
//! methods to [`ComponentWithMapTrait::call_map_method`].
//!
//! Symfony source copyright (c) Hugo Alliaume; distributed under MIT.
//!
//! Upstream: symfony/ux-map src/Live/ComponentWithMapTrait.php

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};

use crate::map::{self, Map};
use crate::php::MapObject;

/// The type of the property `$map`.
pub const PROPERTY_TYPE: &str = "?Symfony\\UX\\Map\\Map";

/// The public methods of the trait.
pub const METHODS: [&str; 4] = ["getMap", "initializeMap", "hydrateMap", "dehydrateMap"];

/// `trait ComponentWithMapTrait`.
pub trait ComponentWithMapTrait: PhpObject {
    /// `$this->map`: null or a [`MapObject`].
    fn map_property(&self) -> Value;

    /// `$this->map = $map`, where `map` is null or a [`MapObject`].
    ///
    /// # Errors
    ///
    /// What the component throws when it cannot change the property.
    fn set_map_property(&self, map: Value) -> Result<(), Thrown>;

    /// `instantiateMap()`: the map of a component that has none yet.
    ///
    /// # Errors
    ///
    /// What making the map throws.
    fn instantiate_map(&self) -> Result<Map, Thrown>;

    /// `getMap()`: the map object, made on the first call. Each call gives
    /// the same object, so a change of it stays.
    ///
    /// # Errors
    ///
    /// What making the map throws.
    fn get_map(&self) -> Result<Value, Thrown> {
        let map = self.map_property();
        if !map.is_null() {
            return Ok(map);
        }
        let map = MapObject::value(self.instantiate_map()?);
        self.set_map_property(map.clone())?;
        Ok(map)
    }

    /// `#[PostMount] initializeMap($data)`: takes the map from the data
    /// that the component is mounted with.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a `map` that is not a map.
    fn initialize_map(&self, mut data: PhpArray) -> Result<PhpArray, Thrown> {
        // allow the Map object to be passed into the component() as "map"
        let key = Key::from("map");
        if let Some(map) = data.get(&key).cloned() {
            if !map.is_null() && MapObject::of(&map).is_none() {
                return Err(type_error(format!(
                    "Cannot assign {} to property {}::$map of type {PROPERTY_TYPE}",
                    map.debug_type(),
                    self.class(),
                )));
            }
            self.set_map_property(map)?;
            data.remove(&key);
        }
        Ok(data)
    }

    /// `hydrateMap($data)`.
    ///
    /// # Errors
    ///
    /// What [`Map::from_array`] throws.
    fn hydrate_map(&self, data: &PhpArray) -> Result<Value, Thrown> {
        Ok(MapObject::value(Map::from_array(data)?))
    }

    /// `dehydrateMap($map)`.
    ///
    /// # Errors
    ///
    /// What [`Map::to_array`] throws.
    fn dehydrate_map(&self, map: &MapObject) -> Result<PhpArray, Thrown> {
        Ok(map.lock().to_array()?)
    }

    /// A call of a public method of the trait, or `None` for another
    /// method.
    fn call_map_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = METHODS
            .into_iter()
            .find(|method| method.eq_ignore_ascii_case(name))?;
        let argument = arguments.first();
        Some(match method {
            "getMap" => self.get_map(),
            "initializeMap" => self
                .array_argument(method, argument)
                .and_then(|data| self.initialize_map(data.clone()))
                .map(Value::Array),
            "hydrateMap" => self
                .array_argument(method, argument)
                .and_then(|data| self.hydrate_map(data)),
            _ => argument
                .and_then(MapObject::of)
                .ok_or_else(|| self.argument_error(method, "map", map::CLASS, argument))
                .and_then(|map| self.dehydrate_map(map))
                .map(Value::Array),
        })
    }

    /// The parameter `array $data` of a method.
    ///
    /// # Errors
    ///
    /// The `TypeError` for another value.
    #[doc(hidden)]
    fn array_argument<'a>(
        &self,
        method: &str,
        argument: Option<&'a Value>,
    ) -> Result<&'a PhpArray, Thrown> {
        match argument {
            Some(Value::Array(data)) => Ok(data),
            other => Err(self.argument_error(method, "data", "array", other)),
        }
    }

    /// The error for the only argument of a method.
    #[doc(hidden)]
    fn argument_error(
        &self,
        method: &str,
        name: &str,
        ty: &str,
        argument: Option<&Value>,
    ) -> Thrown {
        let class = self.class();
        argument.map_or_else(
            || {
                Thrown::new(
                    "ArgumentCountError",
                    format!("Too few arguments to function {class}::{method}(), 0 passed and exactly 1 expected"),
                    0,
                )
            },
            |value| {
                type_error(format!(
                    "{class}::{method}(): Argument #1 (${name}) must be of type {ty}, {} given",
                    value.value_name()
                ))
            },
        )
    }
}

fn type_error(message: String) -> Thrown {
    Thrown::new("TypeError", message, 0)
}
