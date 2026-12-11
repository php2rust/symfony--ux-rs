//! Port of `ComponentValidatorInterface` and `ComponentValidator`.
//!
//! They validate a component (or one of its properties) with the
//! `validator` service, the violations grouped by property path.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/ComponentValidatorInterface.php src/ComponentValidator.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares the validator services (Arc)"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_validator::constraint_violation_list::{ConstraintViolationList, ViolationRef};
use symfony_validator::dependency_injection::validator_services::ValidatorObject;
use symfony_validator::exception::Error as ValidatorError;
use symfony_validator::validator::ValidatorInterface;

use crate::component::component_validation_errors::Errors;

/// `ComponentValidator::class`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\ComponentValidator";

/// `ComponentValidatorInterface::class`.
pub const INTERFACE: &str = "Symfony\\UX\\LiveComponent\\ComponentValidatorInterface";

/// `interface ComponentValidatorInterface`.
pub trait ComponentValidatorInterface: Send + Sync {
    /// `validate($component)`: the violations of each property path.
    ///
    /// # Errors
    ///
    /// What the validator throws.
    fn validate(&self, component: &Object) -> Result<Errors, Thrown>;

    /// `validateField($component, $propertyPath)`: the violations of the
    /// path.
    ///
    /// # Errors
    ///
    /// What the validator throws.
    fn validate_field(
        &self,
        component: &Object,
        property_path: &str,
    ) -> Result<Vec<ViolationRef>, Thrown>;
}

/// `class ComponentValidator implements ComponentValidatorInterface,
/// ServiceSubscriberInterface`: its container is a service locator (a PHP
/// value) that has the `validator` service.
pub struct ComponentValidator {
    container: Value,
}

impl fmt::Debug for ComponentValidator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CLASS)
    }
}

impl ComponentValidator {
    /// `new ComponentValidator($container)`.
    #[must_use]
    pub const fn new(container: Value) -> Self {
        Self { container }
    }

    /// `getSubscribedServices()`.
    #[must_use]
    pub fn get_subscribed_services() -> PhpArray {
        let mut services = PhpArray::new();
        services.insert(
            "validator",
            Value::from("Symfony\\Component\\Validator\\Validator\\ValidatorInterface"),
        );
        services
    }

    /// `getValidator()`: `$this->container->get('validator')`.
    fn get_validator(&self) -> Result<Arc<dyn ValidatorInterface>, Thrown> {
        let Value::Object(container) = &self.container else {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Call to a member function get() on {}",
                    self.container.debug_type()
                ),
                0,
            ));
        };
        let validator = container
            .call_method("get", &[Value::from("validator")])
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::get()", container.class()),
                    0,
                ))
            })?;
        ValidatorObject::validator_of(&validator).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::getValidator(): Return value must be of type Symfony\\Component\\Validator\\Validator\\ValidatorInterface, {} returned",
                    validator.debug_type()
                ),
                0,
            )
        })
    }
}

fn thrown(error: &ValidatorError) -> Thrown {
    error.to_thrown()
}

impl ComponentValidatorInterface for ComponentValidator {
    fn validate(&self, component: &Object) -> Result<Errors, Thrown> {
        let errors: ConstraintViolationList = self
            .get_validator()?
            .validate(&Value::Object(Object::clone(component)), None, None)
            .map_err(|e| thrown(&e))?;
        let mut validation_errors: Errors = Vec::new();
        for error in errors.iter() {
            let property = error.get_property_path();
            match validation_errors
                .iter_mut()
                .find(|(path, _)| path == property)
            {
                Some((_, violations)) => violations.push(ViolationRef::clone(error)),
                None => {
                    validation_errors.push((property.to_owned(), vec![ViolationRef::clone(error)]));
                }
            }
        }
        Ok(validation_errors)
    }

    fn validate_field(
        &self,
        component: &Object,
        property_path: &str,
    ) -> Result<Vec<ViolationRef>, Thrown> {
        let property_name = property_path.split('.').next().unwrap_or_default();
        let errors = self
            .get_validator()?
            .validate_property(component, property_name, None)
            .map_err(|e| thrown(&e))?;
        Ok(errors
            .iter()
            .filter(|error| error.get_property_path() == property_path)
            .cloned()
            .collect())
    }
}

/// A component validator as a PHP object (the
/// `ux.live_component.component_validator` service).
pub struct ComponentValidatorObject(pub Arc<dyn ComponentValidatorInterface>);

impl fmt::Debug for ComponentValidatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CLASS)
    }
}

impl ComponentValidatorObject {
    /// The validator a PHP value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<dyn ComponentValidatorInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for ComponentValidatorObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            CLASS,
            INTERFACE,
            "Symfony\\Contracts\\Service\\ServiceSubscriberInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }
}
