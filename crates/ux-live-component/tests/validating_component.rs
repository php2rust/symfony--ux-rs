//! The fixture component `Tests\Fixtures\Component\ValidatingComponent`
//! (`ValidatableComponentTrait`) as a hand-written object over its
//! recorded class, and its constraint attributes for the validator.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "the component validator is a shared service (Arc); the object holds itself weakly for `$this`"
)]

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use php_value::reflection::{ClassInfo, PropertyStore};
use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_ux_live_component::component::component_validation_errors::ComponentValidationErrors;
use symfony_ux_live_component::component_validator::ComponentValidatorObject;
use symfony_ux_live_component::validatable_component_trait::{
    ValidatableComponentTrait, ValidationState,
};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

/// `ValidatingComponent::class`.
pub const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Fixtures\\Component\\ValidatingComponent";

const NOT_BLANK: &str = "Symfony\\Component\\Validator\\Constraints\\NotBlank";
const LENGTH: &str = "Symfony\\Component\\Validator\\Constraints\\Length";

/// Declares the constraint attributes of the class: `#[NotBlank]
/// #[Length(min: 3)] public string $name`.
pub fn register() {
    attribute::declare(
        CLASS,
        ClassAttributes {
            class: Vec::new(),
            properties: vec![
                (
                    "name".to_owned(),
                    vec![
                        Attribute::new(NOT_BLANK),
                        Attribute::new(LENGTH).named("min", Argument::Value(Value::Int(3))),
                    ],
                ),
                ("isValidated".to_owned(), Vec::new()),
                ("validatedFields".to_owned(), Vec::new()),
            ],
            methods: Vec::new(),
        },
    );
}

/// `ValidatingComponent`: its property store (the live props) and the
/// trait's private properties.
pub struct ValidatingComponent {
    info: ClassInfo,
    store: PropertyStore,
    state: Mutex<ValidationState>,
    this: Weak<Self>,
}

impl fmt::Debug for ValidatingComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.info.name)
    }
}

impl ValidatingComponent {
    /// `new ValidatingComponent()` of the class `info`, or `None` for
    /// another class.
    pub fn create(info: &ClassInfo) -> Option<Object> {
        if info.name != CLASS {
            return None;
        }
        let component: Arc<Self> = Arc::new_cyclic(|this| Self {
            store: PropertyStore::new(info),
            info: info.clone(),
            state: Mutex::default(),
            this: Weak::clone(this),
        });
        Some(component)
    }

    fn state(&self) -> MutexGuard<'_, ValidationState> {
        self.state.lock().expect("validating component lock")
    }

    /// `$this`.
    fn this(&self) -> Object {
        self.this.upgrade().expect("the component is alive")
    }

    /// Runs `f` on the component as a `ValidatableComponentTrait`: the
    /// live props come from the property store and go back to it.
    fn with_trait<R>(&self, f: impl FnOnce(&mut Trait<'_>, &Object) -> R) -> R {
        let mut state = self.state().clone();
        state.is_validated = self.store.get("isValidated").is_some_and(|v| v.is_truthy());
        state.validated_fields = match self.store.get("validatedFields") {
            Some(Value::Array(fields)) => fields,
            _ => PhpArray::new(),
        };
        let mut component = Trait {
            class: &self.info.name,
            state,
        };
        let result = f(&mut component, &self.this());
        let state = component.state;
        self.store
            .set("isValidated", Value::Bool(state.is_validated));
        self.store.set(
            "validatedFields",
            Value::Array(state.validated_fields.clone()),
        );
        *self.state() = state;
        result
    }
}

/// The component as the trait sees it.
struct Trait<'a> {
    class: &'a str,
    state: ValidationState,
}

impl ValidatableComponentTrait for Trait<'_> {
    fn validation_state(&self) -> &ValidationState {
        &self.state
    }

    fn validation_state_mut(&mut self) -> &mut ValidationState {
        &mut self.state
    }

    fn component_class(&self) -> &str {
        self.class
    }
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

fn null(result: Result<(), Thrown>) -> Result<Value, Thrown> {
    result.map(|()| Value::Null)
}

impl PhpObject for ValidatingComponent {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn methods(&self) -> Vec<String> {
        self.info.methods.iter().map(|m| m.name.clone()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = |at: usize| arguments.get(at).cloned().unwrap_or_default();
        // `$throw = true` by default
        let throw = |at: usize| arguments.get(at).is_none_or(Value::is_truthy);
        let method = name.to_ascii_lowercase();
        Some(match method.as_str() {
            "setcomponentvalidator" => ComponentValidatorObject::of(&argument(0)).map_or_else(
                || {
                    Err(Thrown::new(
                        "TypeError",
                        "A ComponentValidatorInterface is expected",
                        0,
                    ))
                },
                |validator| {
                    self.with_trait(|component, _| component.set_component_validator(validator));
                    Ok(Value::Null)
                },
            ),
            "validate" => {
                null(self.with_trait(|component, this| component.validate(this, throw(0))))
            }
            "validatefield" => null(self.with_trait(|component, this| {
                component.validate_field(this, &text(&argument(0)), throw(1))
            })),
            "validateafterhydration" => {
                null(self.with_trait(|component, this| component.validate_after_hydration(this)))
            }
            "geterrorsobject" => Ok(ComponentValidationErrors::value(
                &self.with_trait(|component, _| component.get_errors_object()),
            )),
            "geterrors" => Ok(Value::Array(PhpArray::list(
                self.with_trait(|component, _| component.get_errors(&text(&argument(0))))
                    .into_iter()
                    .map(Value::String),
            ))),
            "isvalid" => Ok(Value::Bool(
                self.with_trait(|component, _| component.is_valid()),
            )),
            "clearvalidation" => {
                self.with_trait(|component, _| component.clear_validation());
                Ok(Value::Null)
            }
            // `#[LiveAction] resetValidationAction()`
            "resetvalidationaction" | "resetvalidation" => {
                self.with_trait(|component, _| component.reset_validation());
                Ok(Value::Null)
            }
            _ => {
                return self
                    .methods()
                    .iter()
                    .any(|m| m.eq_ignore_ascii_case(name))
                    .then_some(Ok(Value::Null));
            }
        })
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}
