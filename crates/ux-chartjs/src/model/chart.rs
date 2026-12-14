//! Port of `Symfony\UX\Chartjs\Model\Chart`: a Chart.js chart, its
//! type, data, options and HTML attributes.
//!
//! The chart is a PHP object ([`PhpObject`]): templates call its public
//! methods, and `render_chart()` changes its attributes, as PHP objects
//! are handles. Its state is behind a [`Mutex`] for that reason.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-chartjs src/Model/Chart.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value, php_array};

/// The PHP class name.
pub const CLASS: &str = "Symfony\\UX\\Chartjs\\Model\\Chart";

/// The private properties the setters change.
#[derive(Debug, Clone, Default)]
struct State {
    data: PhpArray,
    options: PhpArray,
    attributes: PhpArray,
}

/// `Chart`.
#[derive(Debug)]
pub struct Chart {
    r#type: PhpString,
    state: Mutex<State>,
}

impl Chart {
    /// `Chart::TYPE_LINE`.
    pub const TYPE_LINE: &'static str = "line";
    /// `Chart::TYPE_BAR`.
    pub const TYPE_BAR: &'static str = "bar";
    /// `Chart::TYPE_RADAR`.
    pub const TYPE_RADAR: &'static str = "radar";
    /// `Chart::TYPE_PIE`.
    pub const TYPE_PIE: &'static str = "pie";
    /// `Chart::TYPE_DOUGHNUT`.
    pub const TYPE_DOUGHNUT: &'static str = "doughnut";
    /// `Chart::TYPE_POLAR_AREA`.
    pub const TYPE_POLAR_AREA: &'static str = "polarArea";
    /// `Chart::TYPE_BUBBLE`.
    pub const TYPE_BUBBLE: &'static str = "bubble";
    /// `Chart::TYPE_SCATTER`.
    pub const TYPE_SCATTER: &'static str = "scatter";

    /// `new Chart($type)`.
    #[must_use]
    pub fn new(r#type: impl Into<PhpString>) -> Self {
        Self {
            r#type: r#type.into(),
            state: Mutex::new(State::default()),
        }
    }

    /// The state; a panic that poisoned the lock left it whole (each
    /// setter replaces one field).
    #[expect(
        clippy::disallowed_methods,
        reason = "a setter replaces one whole field, so a poisoned state is still whole"
    )]
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `setData($data)`.
    pub fn set_data(&self, data: PhpArray) -> &Self {
        self.state().data = data;
        self
    }

    /// `setOptions($options)`: Chart.js options.
    pub fn set_options(&self, options: PhpArray) -> &Self {
        self.state().options = options;
        self
    }

    /// `setAttributes($attributes)`.
    pub fn set_attributes(&self, attributes: PhpArray) -> &Self {
        self.state().attributes = attributes;
        self
    }

    /// `createView()`: the type, data and options.
    #[must_use]
    pub fn create_view(&self) -> PhpArray {
        let state = self.state().clone();
        php_array![
            "type" => Value::String(self.r#type.clone()),
            "data" => Value::Array(state.data),
            "options" => Value::Array(state.options),
        ]
    }

    /// `getDataController()`: the `data-controller` attribute, `null`
    /// when it is not set (or is `null`). The `?string` return type
    /// makes a scalar a string.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for an attribute that is not a scalar.
    pub fn get_data_controller(&self) -> Result<Option<PhpString>, Thrown> {
        let value = self
            .state()
            .attributes
            .get(&Key::from("data-controller"))
            .cloned();
        match value {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(value @ (Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
                Ok(value.to_php_string())
            }
            Some(other) => Err(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::getDataController(): Return value must be of type ?string, {} returned",
                    other.debug_type()
                )
                .into_bytes(),
                0,
            )),
        }
    }

    /// `getAttributes()`.
    #[must_use]
    pub fn get_attributes(&self) -> PhpArray {
        self.state().attributes.clone()
    }

    /// `getType()`.
    #[must_use]
    pub fn get_type(&self) -> PhpString {
        self.r#type.clone()
    }

    /// `getData()`.
    #[must_use]
    pub fn get_data(&self) -> PhpArray {
        self.state().data.clone()
    }

    /// `getOptions()`.
    #[must_use]
    pub fn get_options(&self) -> PhpArray {
        self.state().options.clone()
    }
}

/// The `array $name` argument at `index` of `method`.
fn array_argument(method: &str, arguments: &[Value], index: usize) -> Result<PhpArray, Thrown> {
    match arguments.get(index) {
        Some(Value::Array(array)) => Ok(array.clone()),
        Some(other) => Err(Thrown::new(
            "TypeError",
            format!(
                "{CLASS}::{method}(): Argument #{} (${}) must be of type array, {} given",
                index + 1,
                method_parameter(method),
                other.debug_type()
            )
            .into_bytes(),
            0,
        )),
        None => Err(Thrown::new(
            "ArgumentCountError",
            format!(
                "Too few arguments to function {CLASS}::{method}(), 0 passed and exactly 1 expected"
            )
            .into_bytes(),
            0,
        )),
    }
}

/// The parameter name of a setter.
fn method_parameter(method: &str) -> &'static str {
    match method {
        "setData" => "data",
        "setOptions" => "options",
        _ => "attributes",
    }
}

impl PhpObject for Chart {
    fn class(&self) -> &str {
        CLASS
    }

    /// No public properties.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "setData",
            "setOptions",
            "setAttributes",
            "createView",
            "getDataController",
            "getAttributes",
            "getType",
            "getData",
            "getOptions",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    /// The public methods. A setter returns `$this`, which the caller
    /// holds as a value already: it gives `null`, and the caller keeps
    /// its own handle.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "setdata" => array_argument("setData", arguments, 0).map(|data| {
                self.set_data(data);
                Value::Null
            }),
            "setoptions" => array_argument("setOptions", arguments, 0).map(|options| {
                self.set_options(options);
                Value::Null
            }),
            "setattributes" => array_argument("setAttributes", arguments, 0).map(|attributes| {
                self.set_attributes(attributes);
                Value::Null
            }),
            "createview" => Ok(Value::Array(self.create_view())),
            "getdatacontroller" => self
                .get_data_controller()
                .map(|controller| controller.map_or(Value::Null, Value::String)),
            "getattributes" => Ok(Value::Array(self.get_attributes())),
            "gettype" => Ok(Value::String(self.get_type())),
            "getdata" => Ok(Value::Array(self.get_data())),
            "getoptions" => Ok(Value::Array(self.get_options())),
            _ => return None,
        };
        Some(result)
    }
}
