//! Port of `Symfony\UX\TwigComponent\AnonymousComponent`: the object of
//! a component that has a template and no class. Its props are what it
//! was mounted with.
//!
//! Upstream: symfony/ux-twig-component src/AnonymousComponent.php

use std::sync::Mutex;

use php_value::{PhpArray, PhpObject, Thrown, Value};

/// The PHP class name.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\AnonymousComponent";

/// `AnonymousComponent`. `mount()` sets the props of the shared object,
/// so they are behind a [`Mutex`].
#[derive(Debug, Default)]
pub struct AnonymousComponent {
    /// `$props`: `None` until `mount()` (an uninitialized property).
    props: Mutex<Option<PhpArray>>,
}

fn uninitialized() -> Thrown {
    Thrown::new(
        "Error",
        format!("Typed property {CLASS}::$props must not be accessed before initialization"),
        0,
    )
}

impl AnonymousComponent {
    /// `new AnonymousComponent()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `mount($props)`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn mount(&self, props: PhpArray) -> Result<(), Thrown> {
        *self.props.lock().map_err(|_| uninitialized())? = Some(props);
        Ok(())
    }

    /// `getProps()`, exposed in the template with `destruct: true`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` before `mount()`.
    pub fn props(&self) -> Result<PhpArray, Thrown> {
        self.props
            .lock()
            .map_err(|_| uninitialized())?
            .clone()
            .ok_or_else(uninitialized)
    }
}

impl PhpObject for AnonymousComponent {
    fn class(&self) -> &str {
        CLASS
    }

    /// No public properties.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["mount".to_owned(), "getProps".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "mount" => {
                // mount($props = []): untyped, so a non-array fails at the
                // typed property
                let props = match arguments.first() {
                    None => PhpArray::new(),
                    Some(Value::Array(props)) => props.clone(),
                    Some(other) => {
                        return Some(Err(Thrown::new(
                            "TypeError",
                            format!(
                                "Cannot assign {} to property {CLASS}::$props of type array",
                                other.debug_type()
                            ),
                            0,
                        )));
                    }
                };
                self.mount(props).map(|()| Value::Null)
            }
            "getprops" => self.props().map(Value::Array),
            _ => return None,
        })
    }
}
