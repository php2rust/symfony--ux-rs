//! Port of `Symfony\UX\LiveComponent\Component\ComponentValidationErrors`:
//! the constraint violations of a validatable component, by property
//! path.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Component/ComponentValidationErrors.php

#![expect(
    clippy::disallowed_types,
    reason = "the component and its template share the errors object, as PHP does (Arc)"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraint_violation_list::ViolationRef;

/// `ComponentValidationErrors::class`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Component\\ComponentValidationErrors";

/// The violations of each property path, in the order they were set.
pub type Errors = Vec<(String, Vec<ViolationRef>)>;

/// `class ComponentValidationErrors implements \Countable`, shared as PHP
/// shares the object.
#[derive(Debug, Default)]
pub struct ComponentValidationErrors {
    errors: Mutex<Errors>,
}

/// A shared [`ComponentValidationErrors`].
pub type ComponentValidationErrorsRef = Arc<ComponentValidationErrors>;

impl ComponentValidationErrors {
    /// `new ComponentValidationErrors()`.
    #[must_use]
    pub fn new() -> ComponentValidationErrorsRef {
        ComponentValidationErrorsRef::default()
    }

    fn errors(&self) -> MutexGuard<'_, Errors> {
        // a panic while the lock is held replaces nothing half-way
        self.errors
            .lock()
            .unwrap_or_else(|poisoned| poisoned_errors(poisoned))
    }

    /// `count()`: the number of property paths.
    pub fn count(&self) -> usize {
        self.errors().len()
    }

    /// `has($propertyPath)`.
    pub fn has(&self, property_path: &str) -> bool {
        self.get(property_path).is_some()
    }

    /// `get($propertyPath)`: the first message.
    pub fn get(&self, property_path: &str) -> Option<PhpString> {
        self.get_all(property_path).into_iter().next()
    }

    /// `getAll($propertyPath)`: the messages.
    pub fn get_all(&self, property_path: &str) -> Vec<PhpString> {
        self.get_violations(property_path)
            .iter()
            .map(|violation| violation.get_message().to_php_string())
            .collect()
    }

    /// `getViolations($propertyPath)`.
    pub fn get_violations(&self, property_path: &str) -> Vec<ViolationRef> {
        self.errors()
            .iter()
            .find(|(path, _)| path == property_path)
            .map_or_else(Vec::new, |(_, violations)| violations.clone())
    }

    /// `set($propertyName, $constraintViolations)`.
    pub fn set(&self, property_name: &str, constraint_violations: Vec<ViolationRef>) {
        let mut errors = self.errors();
        match errors.iter_mut().find(|(path, _)| path == property_name) {
            Some((_, violations)) => *violations = constraint_violations,
            None => errors.push((property_name.to_owned(), constraint_violations)),
        }
    }

    /// `setAll($errors)`.
    pub fn set_all(&self, errors: Errors) {
        *self.errors() = errors;
    }

    /// `clear()`.
    pub fn clear(&self) {
        self.errors().clear();
    }

    /// The errors as a PHP object.
    #[must_use]
    pub fn value(errors: &ComponentValidationErrorsRef) -> Value {
        Value::new_object(ErrorsObject(ComponentValidationErrorsRef::clone(errors)))
    }

    /// The errors a PHP value holds ([`ComponentValidationErrors::value`]).
    #[must_use]
    pub fn of(value: &Value) -> Option<ComponentValidationErrorsRef> {
        let object = value.as_object()?.downcast_ref::<ErrorsObject>()?;
        Some(ComponentValidationErrorsRef::clone(&object.0))
    }
}

/// The guard of a poisoned lock: the errors as the panic left them, each
/// change being one whole assignment.
#[expect(
    clippy::disallowed_methods,
    reason = "each change replaces whole values, so a panic cannot leave the list half-written"
)]
fn poisoned_errors(poisoned: PoisonError<MutexGuard<'_, Errors>>) -> MutexGuard<'_, Errors> {
    poisoned.into_inner()
}

/// [`ComponentValidationErrors`] as a PHP object, for templates
/// (`_errors.has('name')`).
#[derive(Debug)]
struct ErrorsObject(ComponentValidationErrorsRef);

impl PhpObject for ErrorsObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS) || class.eq_ignore_ascii_case("Countable")
    }

    fn methods(&self) -> Vec<String> {
        [
            "count",
            "has",
            "get",
            "getAll",
            "getViolations",
            "set",
            "setAll",
            "clear",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.0.count()).unwrap_or(i64::MAX)))
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let path = || {
            arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_default(|path| path.to_string_lossy().into_owned())
        };
        let violations = |violations: Vec<ViolationRef>| {
            Value::Array(PhpArray::list(
                violations.into_iter().map(ViolationObject::value),
            ))
        };
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "count" => Value::Int(i64::try_from(self.0.count()).unwrap_or(i64::MAX)),
            "has" => Value::Bool(self.0.has(&path())),
            "get" => self.0.get(&path()).map_or(Value::Null, Value::String),
            "getall" => Value::Array(PhpArray::list(
                self.0.get_all(&path()).into_iter().map(Value::String),
            )),
            "getviolations" => violations(self.0.get_violations(&path())),
            "clear" => {
                self.0.clear();
                Value::Null
            }
            _ => return None,
        }))
    }
}
