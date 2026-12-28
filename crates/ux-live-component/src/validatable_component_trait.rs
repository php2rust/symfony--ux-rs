//! Port of `Symfony\UX\LiveComponent\ValidatableComponentTrait`: a live
//! component that validates itself (or the fields the user changed) with
//! the component validator.
//!
//! The trait's properties are one [`ValidationState`] that the component
//! holds. Its attributes (`#[LiveProp(writable: true)]` on `isValidated`
//! and `validatedFields`, `#[ExposeInTemplate('_errors')]` on
//! `getErrorsObject()`, `#[PostHydrate]` on `validateAfterHydration()`,
//! `#[Required]` on `setComponentValidator()`) are class metadata: a
//! component's class declares them. The component passes itself (`$this`)
//! to the methods that validate it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/ValidatableComponentTrait.php

#![expect(
    clippy::disallowed_types,
    reason = "the component validator is a shared service (Arc)"
)]

use std::sync::Arc;

use php_value::{Object, PhpArray, PhpString, Thrown, Value};
use symfony_validator::constraint_violation_list::ViolationRef;

use crate::component::component_validation_errors::{
    ComponentValidationErrors, ComponentValidationErrorsRef,
};
use crate::component_validator::ComponentValidatorInterface;
use crate::exception::{UNPROCESSABLE_ENTITY_HTTP_EXCEPTION, bad_request};

/// The properties of the trait.
#[derive(Clone)]
pub struct ValidationState {
    /// `private ?ComponentValidatorInterface $componentValidator`.
    pub component_validator: Option<Arc<dyn ComponentValidatorInterface>>,
    /// `private ?ComponentValidationErrors $validationErrors`.
    pub validation_errors: Option<ComponentValidationErrorsRef>,
    /// `#[LiveProp(writable: true)] public bool $isValidated`.
    pub is_validated: bool,
    /// `#[LiveProp(writable: true)] public array $validatedFields`.
    pub validated_fields: PhpArray,
}

impl Default for ValidationState {
    fn default() -> Self {
        Self {
            component_validator: None,
            validation_errors: None,
            is_validated: false,
            validated_fields: PhpArray::new(),
        }
    }
}

/// `new UnprocessableEntityHttpException($message)`.
fn unprocessable_entity(message: String) -> Thrown {
    Thrown::new(UNPROCESSABLE_ENTITY_HTTP_EXCEPTION, message, 0)
}

/// `trait ValidatableComponentTrait`.
pub trait ValidatableComponentTrait {
    /// The trait's properties.
    fn validation_state(&self) -> &ValidationState;

    /// The trait's properties, to change.
    fn validation_state_mut(&mut self) -> &mut ValidationState;

    /// `static::class`.
    fn component_class(&self) -> &str;

    /// `validate($throw)`: validates the entire component.
    ///
    /// # Errors
    ///
    /// An `UnprocessableEntityHttpException` when `throw` and the
    /// component has violations, or what the validator throws.
    fn validate(&mut self, this: &Object, throw: bool) -> Result<(), Thrown> {
        // set fields back to empty, as now the *entire* object is validated.
        let state = self.validation_state_mut();
        state.validated_fields = PhpArray::new();
        state.is_validated = true;
        let errors = self.get_validator()?.validate(this)?;
        let validation_errors = self.get_validation_errors();
        validation_errors.set_all(errors);

        if throw && validation_errors.count() > 0 {
            return Err(unprocessable_entity(
                "Component validation failed.".to_owned(),
            ));
        }
        Ok(())
    }

    /// `validateField($propertyName, $throw)`: validates one field, and
    /// keeps it validated.
    ///
    /// # Errors
    ///
    /// An `UnprocessableEntityHttpException` when `throw` and the field
    /// has violations, or what the validator throws.
    fn validate_field(
        &mut self,
        this: &Object,
        property_name: &str,
        throw: bool,
    ) -> Result<(), Thrown> {
        let state = self.validation_state_mut();
        let validated = state.validated_fields.values().any(
            |field| matches!(field, Value::String(field) if field.as_bytes() == property_name.as_bytes()),
        );
        if !validated
            && state
                .validated_fields
                .push(Value::from(property_name))
                .is_err()
        {
            return Err(Thrown::new(
                "Error",
                "Cannot add element to the array as the next element is already occupied",
                0,
            ));
        }

        let errors = self.get_validator()?.validate_field(this, property_name)?;
        let count = errors.len();
        self.get_validation_errors().set(property_name, errors);

        if throw && count > 0 {
            return Err(unprocessable_entity(format!(
                "The \"{property_name}\" field of the component failed validation."
            )));
        }
        Ok(())
    }

    /// `getError($propertyPath)`: the first violation.
    fn get_error(&mut self, property_path: &str) -> Option<ViolationRef> {
        self.get_validation_errors()
            .get_violations(property_path)
            .into_iter()
            .next()
    }

    /// `#[ExposeInTemplate('_errors')] getErrorsObject()`.
    fn get_errors_object(&mut self) -> ComponentValidationErrorsRef {
        self.get_validation_errors()
    }

    /// `getErrors($propertyPath)`: the messages.
    fn get_errors(&mut self, property_path: &str) -> Vec<PhpString> {
        self.get_validation_errors().get_all(property_path)
    }

    /// `isValid()`.
    fn is_valid(&mut self) -> bool {
        self.get_validation_errors().count() == 0
    }

    /// `clearValidation()`.
    fn clear_validation(&mut self) {
        let state = self.validation_state_mut();
        state.is_validated = false;
        state.validated_fields = PhpArray::new();
        self.get_validation_errors().clear();
    }

    /// `#[PostHydrate] validateAfterHydration()`: validates again what was
    /// validated before.
    ///
    /// # Errors
    ///
    /// A `BadRequestHttpException` for validated fields that are too many or
    /// not strings, and what the validator throws.
    fn validate_after_hydration(&mut self, this: &Object) -> Result<(), Thrown> {
        if self.validation_state().is_validated {
            return self.validate(this, false);
        }

        let validated_fields = self.validation_state().validated_fields.clone();
        if validated_fields.len() > 1000 {
            return Err(bad_request("Too many validated fields."));
        }

        for validated_field in validated_fields.values() {
            let Value::String(validated_field) = validated_field else {
                return Err(bad_request("The validated fields must be strings."));
            };
            let validated_field = validated_field.to_string_lossy();
            self.validate_field(this, &validated_field, false)?;
        }
        Ok(())
    }

    /// `#[Required] setComponentValidator($componentValidator)`.
    fn set_component_validator(
        &mut self,
        component_validator: Arc<dyn ComponentValidatorInterface>,
    ) {
        self.validation_state_mut().component_validator = Some(component_validator);
    }

    /// `resetValidation()`.
    fn reset_validation(&mut self) {
        let state = self.validation_state_mut();
        state.is_validated = false;
        state.validated_fields = PhpArray::new();
        state.validation_errors = None;
    }

    /// `getValidator()`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when no validator was set.
    fn get_validator(&self) -> Result<Arc<dyn ComponentValidatorInterface>, Thrown> {
        self.validation_state()
            .component_validator
            .clone()
            .ok_or_else(|| {
                Thrown::new(
                    "InvalidArgumentException",
                    format!(
                        "The ComponentValidator service was not injected into \"{}\". Did you forget to autowire this service or configure the setComponentValidator() call?",
                        self.component_class()
                    ),
                    0,
                )
            })
    }

    /// `getValidationErrors()`.
    fn get_validation_errors(&mut self) -> ComponentValidationErrorsRef {
        let state = self.validation_state_mut();
        Arc::clone(
            state
                .validation_errors
                .get_or_insert_with(ComponentValidationErrors::new),
        )
    }
}
