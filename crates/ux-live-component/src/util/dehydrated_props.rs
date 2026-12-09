//! Port of `Symfony\UX\LiveComponent\Util\DehydratedProps` (internal):
//! helps organize the dehydrated props and data.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Util/DehydratedProps.php

use php_value::{Key, PhpArray, Thrown, Value};

/// `class DehydratedProps`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DehydratedProps {
    /// `$propValues`: keyed by the frontend `LiveProp` name (e.g.
    /// `product`) and set to the dehydrated value. Nested paths can be
    /// used like `product.name`.
    prop_values: PhpArray,
}

impl DehydratedProps {
    /// `new DehydratedProps()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `createFromPropsArray($propIdentifierValues)`: from the extra
    /// "props" identifiers passed to/from the frontend.
    #[must_use]
    pub const fn create_from_props_array(prop_identifier_values: PhpArray) -> Self {
        Self {
            prop_values: prop_identifier_values,
        }
    }

    /// `createFromUpdatedArray($updatedPaths)`: from the "updated" props
    /// passed from the frontend to the backend.
    #[must_use]
    pub fn create_from_updated_array(updated_paths: &PhpArray) -> Self {
        let mut props = Self::new();
        for (frontend_name, dehydrated_value) in updated_paths.iter() {
            props
                .prop_values
                .insert(frontend_name.clone(), dehydrated_value.clone());
        }
        props
    }

    /// `addPropValue($frontendName, $dehydratedValue)`.
    pub fn add_prop_value(&mut self, frontend_name: &str, dehydrated_value: impl Into<Value>) {
        self.prop_values
            .insert(Key::from(frontend_name), dehydrated_value.into());
    }

    /// `addNestedProp($frontendName, $nestedPath, $pathValue)`.
    pub fn add_nested_prop(
        &mut self,
        frontend_name: &str,
        nested_path: &str,
        path_value: impl Into<Value>,
    ) {
        let full_path = format!("{frontend_name}.{nested_path}");
        self.prop_values
            .insert(Key::from(full_path.as_str()), path_value.into());
    }

    /// `removePropValue($key)`.
    pub fn remove_prop_value(&mut self, key: &str) {
        self.prop_values.remove(&Key::from(key));
    }

    /// `getPropValue($propName, $default)`.
    #[must_use]
    pub fn get_prop_value(&self, prop_name: &str, default: Value) -> Value {
        self.prop_values
            .get(&Key::from(prop_name))
            .cloned()
            .unwrap_or(default)
    }

    /// `hasPropValue($propName)`.
    #[must_use]
    pub fn has_prop_value(&self, prop_name: &str) -> bool {
        self.prop_values.contains_key(&Key::from(prop_name))
    }

    /// `hasNestedPathValue($propName, $nestedPath)`.
    #[must_use]
    pub fn has_nested_path_value(&self, prop_name: &str, nested_path: &str) -> bool {
        let full_path = format!("{prop_name}.{nested_path}");
        self.prop_values
            .contains_key(&Key::from(full_path.as_str()))
    }

    /// `getNestedPathValue($propName, $nestedPath)`.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when the nested path does not exist.
    pub fn get_nested_path_value(
        &self,
        prop_name: &str,
        nested_path: &str,
    ) -> Result<Value, Thrown> {
        let full_path = format!("{prop_name}.{nested_path}");
        self.prop_values
            .get(&Key::from(full_path.as_str()))
            .cloned()
            .ok_or_else(|| {
                Thrown::new(
                    "InvalidArgumentException",
                    format!("The nested path \"{full_path}\" does not exist."),
                    0,
                )
            })
    }

    /// `getNestedPathsForProperty($prop)`.
    #[must_use]
    pub fn get_nested_paths_for_property(&self, prop: &str) -> Vec<String> {
        let prefix = format!("{prop}.");
        self.prop_values
            .iter()
            .filter_map(|(full_path, _)| {
                let full_path = String::from_utf8_lossy(&full_path.bytes()).into_owned();
                full_path.strip_prefix(&prefix).map(str::to_owned)
            })
            .collect()
    }

    /// `calculateUnexpectedNestedPathsForProperty($prop,
    /// $expectedNestedPaths)`.
    #[must_use]
    pub fn calculate_unexpected_nested_paths_for_property(
        &self,
        prop: &str,
        expected_nested_paths: &[&str],
    ) -> Vec<String> {
        let mut clone = self.clone();
        for nested_path in expected_nested_paths {
            clone.remove_prop_value(&format!("{prop}.{nested_path}"));
        }

        clone.get_nested_paths_for_property(prop)
    }

    /// `getProps()`.
    #[must_use]
    pub const fn get_props(&self) -> &PhpArray {
        &self.prop_values
    }
}
