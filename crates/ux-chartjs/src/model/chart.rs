//! Port of `Symfony\UX\Chartjs\Model\Chart`: a Chart.js chart, its type,
//! data, options and HTML attributes.
//!
//! A PHP object is a handle, and `ChartExtension::renderChart()` changes
//! the attributes of the chart it is given, so a [`Chart`] keeps its
//! state behind a lock and its setters take `&self`. As a PHP object
//! (`render_chart(chart)` in a template), its public methods can be
//! called with PHP's coercive argument and return types.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-chartjs src/Model/Chart.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php_value::value::Thrown;
use php_value::{Key, PhpArray, PhpObject, PhpString, Value, php_array};

/// `Chart::class`.
pub const CLASS: &str = "Symfony\\UX\\Chartjs\\Model\\Chart";

/// The public methods, as `get_class_methods()` lists them.
const METHODS: [&str; 10] = [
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
];

/// `class Chart`.
#[derive(Debug)]
pub struct Chart {
    r#type: PhpString,
    state: Mutex<State>,
}

/// The properties that the setters change.
#[derive(Debug, Default)]
struct State {
    data: PhpArray,
    options: PhpArray,
    attributes: PhpArray,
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

    /// The state. A panic cannot leave it half changed (each setter
    /// replaces one whole array), so a poisoned lock is still read.
    #[expect(
        clippy::disallowed_methods,
        reason = "each write replaces one whole field, so a panic leaves no broken state"
    )]
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `setData($data)`.
    pub fn set_data(&self, data: PhpArray) -> &Self {
        self.state().data = data;
        self
    }

    /// `setOptions($options)`: sets Chart.js options.
    ///
    /// See <https://www.chartjs.org/docs/2.9.4>.
    pub fn set_options(&self, options: PhpArray) -> &Self {
        self.state().options = options;
        self
    }

    /// `setAttributes($attributes)`.
    pub fn set_attributes(&self, attributes: PhpArray) -> &Self {
        self.state().attributes = attributes;
        self
    }

    /// `createView()`: `type`, `data` and `options`.
    #[must_use]
    pub fn create_view(&self) -> PhpArray {
        let state = self.state();
        php_array![
            "type" => self.r#type.clone(),
            "data" => state.data.clone(),
            "options" => state.options.clone(),
        ]
    }

    /// `getDataController()`: the `data-controller` attribute, or `null`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for the `?string` return type, when the attribute
    /// is not a scalar or a `Stringable` object.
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
            Some(Value::Object(o)) if o.is_stringable() => Ok(o.to_php_string()),
            Some(other) => Err(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::getDataController(): Return value must be of type ?string, {} returned",
                    other.debug_type()
                ),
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

/// The `array $name` argument at `position` of the method `method`.
fn array_argument(
    method: &str,
    position: usize,
    name: &str,
    arguments: &[Value],
) -> Result<PhpArray, Thrown> {
    match arguments.get(position - 1) {
        Some(Value::Array(array)) => Ok(array.clone()),
        Some(other) => Err(Thrown::new(
            "TypeError",
            format!(
                "{CLASS}::{method}(): Argument #{position} (${name}) must be of type array, {} given",
                other.debug_type()
            ),
            0,
        )),
        None => Err(Thrown::new(
            "ArgumentCountError",
            format!(
                "Too few arguments to function {CLASS}::{method}(), 0 passed and exactly 1 expected"
            ),
            0,
        )),
    }
}

impl PhpObject for Chart {
    fn class(&self) -> &str {
        CLASS
    }

    /// The properties are private.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|&m| m.to_owned()).collect()
    }

    /// The setters return `$this`, which a template cannot hold apart
    /// from the chart it called: they return `null` here.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "setdata" => array_argument("setData", 1, "data", arguments).map(|data| {
                self.set_data(data);
                Value::Null
            }),
            "setoptions" => array_argument("setOptions", 1, "options", arguments).map(|options| {
                self.set_options(options);
                Value::Null
            }),
            "setattributes" => {
                array_argument("setAttributes", 1, "attributes", arguments).map(|attributes| {
                    self.set_attributes(attributes);
                    Value::Null
                })
            }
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
