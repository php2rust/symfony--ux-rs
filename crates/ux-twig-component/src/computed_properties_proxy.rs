//! Port of `Symfony\UX\TwigComponent\ComputedPropertiesProxy`: the
//! `computed` variable of a component template.
//!
//! A call reads a public
//! property, an `ArrayAccess` offset or the result of a method without
//! required parameters (`count` finds `count()`, `getCount()`,
//! `isCount()` or `hasCount()`), and a method's result is computed once.
//!
//! Upstream: symfony/ux-twig-component src/ComputedPropertiesProxy.php

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use php_value::reflection::{MethodInfo, engine};
use php_value::{Object, PhpArray, PhpObject, Thrown, Value};

/// The PHP class name.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\ComputedPropertiesProxy";

/// `ComputedPropertiesProxy`.
pub struct ComputedPropertiesProxy {
    component: Object,
    /// `$cache`: method name to its result.
    cache: Mutex<HashMap<String, Value>>,
}

impl fmt::Debug for ComputedPropertiesProxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComputedPropertiesProxy")
            .field("component", &self.component.class())
            .finish_non_exhaustive()
    }
}

fn exception(class: &str, message: impl Into<String>) -> Thrown {
    Thrown::new(class, message.into(), 0)
}

/// `ucfirst($text)`.
fn ucfirst(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

impl ComputedPropertiesProxy {
    /// `new ComputedPropertiesProxy($component)`.
    #[must_use]
    pub fn new(component: Object) -> Self {
        Self {
            component,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// `method_exists($this->component, $name)`: any visibility, without
    /// case.
    fn method_exists(&self, name: &str) -> bool {
        self.component.class_info().map_or_else(
            || {
                self.component
                    .methods()
                    .iter()
                    .any(|m| m.eq_ignore_ascii_case(name))
            },
            |class| class.has_method(name),
        )
    }

    /// `(new \ReflectionMethod($this->component,
    /// $method))->getNumberOfRequiredParameters()`.
    fn required_parameters(&self, method: &str) -> usize {
        self.component
            .class_info()
            .and_then(|class| class.get_method(method))
            .map_or(0, MethodInfo::number_of_required_parameters)
    }

    /// `__call($name, $arguments)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for arguments or a method that does not
    /// exist, `LogicException` for a method with required parameters, and
    /// what the component throws.
    pub fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        if !arguments.is_empty() {
            return Err(exception(
                "InvalidArgumentException",
                "Passing arguments to computed methods is not supported.",
            ));
        }

        if engine::isset_property(&self.component, name)? {
            // try property
            return engine::read_property(&self.component, name);
        }

        let offset = Value::from(name);
        if self.component.instance_of("ArrayAccess")
            && let Some(exists) = self.component.offset_exists(&offset)
            && exists?
            && let Some(value) = self.component.offset_get(&offset)
        {
            return value;
        }

        let method = self.normalize_method(name)?;

        if let Some(value) = self
            .cache
            .lock()
            .map_err(|_| exception("Error", "The computed properties are not available"))?
            .get(&method)
        {
            return Ok(value.clone());
        }

        let value = engine::call(&self.component, &method, &[])?;
        self.cache
            .lock()
            .map_err(|_| exception("Error", "The computed properties are not available"))?
            .insert(method, value.clone());
        Ok(value)
    }

    fn normalize_method(&self, name: &str) -> Result<String, Thrown> {
        let method = self.find_method(name)?;

        if self.required_parameters(&method) > 0 {
            return Err(exception(
                "LogicException",
                "Cannot use computed methods for methods with required parameters.",
            ));
        }

        Ok(method)
    }

    fn find_method(&self, name: &str) -> Result<String, Thrown> {
        if self.method_exists(name) {
            return Ok(name.to_owned());
        }

        for prefix in ["get", "is", "has"] {
            let method = format!("{prefix}{}", ucfirst(name));
            if self.method_exists(&method) {
                return Ok(method);
            }
        }

        Err(exception(
            "InvalidArgumentException",
            format!(
                "Component \"{}\" does not have a \"{name}\" method.",
                self.component.class()
            ),
        ))
    }
}

impl PhpObject for ComputedPropertiesProxy {
    fn class(&self) -> &str {
        CLASS
    }

    /// No public properties.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__call".to_owned()]
    }

    /// Every method name goes to `__call()`.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(self.call(name, arguments))
    }
}
