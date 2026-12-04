//! Port of `Symfony\UX\StimulusBundle\Dto\StimulusAttributes`: the HTML
//! attributes that connect an element to Stimulus controllers, actions
//! and targets.
//!
//! The object is a PHP object ([`PhpObject`]): `(string)` gives the
//! escaped attributes, `foreach` gives [`StimulusAttributes::to_array`],
//! and the filters of the Twig extension add to the same object, as PHP
//! objects are handles. Its state is behind a [`Mutex`] for that reason.
//!
//! Upstream: symfony/stimulus-bundle src/Dto/StimulusAttributes.php

use std::fmt;
use std::sync::{Mutex, MutexGuard};

use php_value::json::{self, EncodeFailure};
use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime::to_php_string;
use twig::{Environment, Error};

/// The PHP class name.
pub const CLASS: &str = "Symfony\\UX\\StimulusBundle\\Dto\\StimulusAttributes";

/// `json_encode()`'s default depth.
const JSON_DEPTH: usize = 512;

/// One entry of `$this->actions`.
#[derive(Debug, Clone)]
struct ActionData {
    /// `controllerName`.
    controller: Vec<u8>,
    /// `actionName`.
    action: Vec<u8>,
    /// `eventName`.
    event: Option<Vec<u8>>,
}

/// The private properties that the `add*()` methods change.
#[derive(Debug, Clone, Default)]
struct State {
    /// `$attributes`: values are strings, except the controller classes
    /// and outlets, which are stored as given.
    attributes: PhpArray,
    controllers: Vec<Vec<u8>>,
    actions: Vec<ActionData>,
    /// `$targets`: `data-<controller>-target` to the target names.
    targets: PhpArray,
}

/// `StimulusAttributes`.
///
/// PHP keeps the Twig `Environment` and asks it for its `EscaperRuntime`
/// on each escape. This port keeps a copy of the environment's
/// `EscaperRuntime` from when the object is made: the `html` and
/// `html_attr` strategies it uses do not change after that.
pub struct StimulusAttributes {
    escaper: EscaperRuntime,
    state: Mutex<State>,
}

impl fmt::Debug for StimulusAttributes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StimulusAttributes").finish_non_exhaustive()
    }
}

/// The error for a lock that a panic left poisoned.
fn poisoned() -> Error {
    Error::exception("Error", "The StimulusAttributes state is not available")
}

/// A key of a PHP array as the `string` parameter that PHP coerces it to.
fn key_bytes(key: &Key) -> Vec<u8> {
    key.bytes().into_owned()
}

/// `$a . $b` for byte strings.
fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// `array_merge($a, $b)`: string keys of `$b` replace those of `$a`,
/// integer keys are renumbered.
fn array_merge(a: &PhpArray, b: &PhpArray) -> Result<PhpArray, Error> {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                merged.push(value.clone()).map_err(|_| {
                    Error::exception(
                        "Error",
                        "Cannot add element to the array as the next element is already occupied",
                    )
                })?;
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    Ok(merged)
}

impl StimulusAttributes {
    /// `new StimulusAttributes($env)`.
    #[must_use]
    pub fn new(env: &Environment) -> Self {
        Self::with_escaper(env.escaper().clone())
    }

    /// A `StimulusAttributes` that escapes with this `EscaperRuntime`.
    #[must_use]
    pub fn with_escaper(escaper: EscaperRuntime) -> Self {
        Self {
            escaper,
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> Result<MutexGuard<'_, State>, Error> {
        self.state.lock().map_err(|_| poisoned())
    }

    /// A copy of the state, so that no lock is held while escaping.
    fn snapshot(&self) -> Result<State, Error> {
        Ok(self.state()?.clone())
    }

    /// `addController($controllerName, $controllerValues,
    /// $controllerClasses, $controllerOutlets)`.
    ///
    /// # Errors
    ///
    /// What `json_encode()` throws for a value (a `JsonSerializable`
    /// object that throws).
    pub fn add_controller(
        &self,
        controller_name: &[u8],
        controller_values: &PhpArray,
        controller_classes: &PhpArray,
        controller_outlets: &PhpArray,
    ) -> Result<(), Error> {
        let controller_name = normalize_controller_name(controller_name);
        let mut state = self.state()?;
        state.controllers.push(controller_name.clone());

        for (key, value) in controller_values.iter() {
            if value.is_null() {
                continue;
            }

            let key = normalize_key_name(&key_bytes(key));
            let value = formatted_value(value)?;

            state.attributes.insert(
                PhpString::from(concat(&[b"data-", &controller_name, b"-", &key, b"-value"])),
                Value::String(value),
            );
        }

        for (key, class) in controller_classes.iter() {
            let key = normalize_key_name(&key_bytes(key));

            state.attributes.insert(
                PhpString::from(concat(&[b"data-", &controller_name, b"-", &key, b"-class"])),
                class.clone(),
            );
        }

        for (outlet, selector) in controller_outlets.iter() {
            let outlet = normalize_controller_name(&key_bytes(outlet));

            state.attributes.insert(
                PhpString::from(concat(&[
                    b"data-",
                    &controller_name,
                    b"-",
                    &outlet,
                    b"-outlet",
                ])),
                selector.clone(),
            );
        }
        drop(state);
        Ok(())
    }

    /// `addAction($controllerName, $actionName, $eventName, $parameters)`.
    ///
    /// # Errors
    ///
    /// What `json_encode()` throws for a parameter value.
    pub fn add_action(
        &self,
        controller_name: &[u8],
        action_name: &[u8],
        event_name: Option<&[u8]>,
        parameters: &PhpArray,
    ) -> Result<(), Error> {
        let controller_name = normalize_controller_name(controller_name);
        let mut state = self.state()?;
        state.actions.push(ActionData {
            controller: controller_name.clone(),
            action: action_name.to_vec(),
            event: event_name.map(normalize_event_name),
        });

        for (name, value) in parameters.iter() {
            let key = normalize_key_name(&key_bytes(name));

            state.attributes.insert(
                PhpString::from(concat(&[b"data-", &controller_name, b"-", &key, b"-param"])),
                Value::String(formatted_value(value)?),
            );
        }
        drop(state);
        Ok(())
    }

    /// `addTarget($controllerName, $targetNames)`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn add_target(
        &self,
        controller_name: &[u8],
        target_names: Option<&[u8]>,
    ) -> Result<(), Error> {
        let Some(target_names) = target_names else {
            return Ok(());
        };

        let controller_name = normalize_controller_name(controller_name);

        self.state()?.targets.insert(
            PhpString::from(concat(&[b"data-", &controller_name, b"-target"])),
            Value::String(PhpString::from(target_names)),
        );
        Ok(())
    }

    /// `addAttribute($name, $value)`.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn add_attribute(&self, name: &[u8], value: &[u8]) -> Result<(), Error> {
        self.state()?
            .attributes
            .insert(PhpString::from(name), Value::String(PhpString::from(value)));
        Ok(())
    }

    /// `__toString()`: the attributes, escaped.
    ///
    /// # Errors
    ///
    /// The escaper's `RuntimeError` for a name or value that is not valid
    /// UTF-8 (`html_attr`), and PHP's errors for a value that cannot be
    /// converted to a string (a class or outlet that is an array or an
    /// object).
    pub fn render(&self) -> Result<PhpString, Error> {
        let state = self.snapshot()?;
        let mut attributes: Vec<Vec<u8>> = Vec::new();

        if !state.controllers.is_empty() {
            attributes.push(concat(&[
                b"data-controller=\"",
                &self.escape_bytes(&state.controllers.join(&b' '))?,
                b"\"",
            ]));
        }

        if !state.actions.is_empty() {
            let mut actions = Vec::new();
            for action in &state.actions {
                let mut escaped =
                    self.escape_bytes(&concat(&[&action.controller, b"#", &action.action]))?;
                if let Some(event_name) = &action.event {
                    // done separately so we can escape, but avoid escaping ->
                    escaped = concat(&[&self.escape_bytes(event_name)?, b"->", &escaped]);
                }

                actions.push(escaped);
            }

            attributes.push(concat(&[b"data-action=\"", &actions.join(&b' '), b"\""]));
        }

        for (k, v) in state.targets.iter().chain(state.attributes.iter()) {
            attributes.push(concat(&[
                self.escape(&k.to_value(), b"html_attr")?.as_bytes(),
                b"=\"",
                self.escape(v, b"html")?.as_bytes(),
                b"\"",
            ]));
        }

        Ok(PhpString::from(attributes.join(&b' ')))
    }

    /// `toArray()`: the attributes, not escaped.
    ///
    /// # Errors
    ///
    /// None in practice: only a lock that a panic poisoned.
    pub fn to_array(&self) -> Result<PhpArray, Error> {
        let state = self.snapshot()?;
        let actions: Vec<Vec<u8>> = state
            .actions
            .iter()
            .map(|action| {
                let mut text = concat(&[&action.controller, b"#", &action.action]);
                if let Some(event_name) = &action.event {
                    text = concat(&[event_name, b"->", &text]);
                }

                text
            })
            .collect();

        let mut attributes = PhpArray::new();

        if !state.controllers.is_empty() {
            attributes.insert(
                "data-controller",
                Value::String(PhpString::from(state.controllers.join(&b' '))),
            );
        }

        if !actions.is_empty() {
            attributes.insert(
                "data-action",
                Value::String(PhpString::from(actions.join(&b' '))),
            );
        }

        if !state.targets.is_empty() {
            attributes = array_merge(&attributes, &state.targets)?;
        }

        array_merge(&attributes, &state.attributes)
    }

    /// `toEscapedArray()`: the attribute values escaped for HTML.
    ///
    /// # Errors
    ///
    /// The escaper's errors for a value, as [`Self::render`].
    pub fn to_escaped_array(&self) -> Result<PhpArray, Error> {
        let mut escaped = PhpArray::new();
        for (key, value) in self.to_array()?.iter() {
            escaped.insert(key.clone(), Value::String(self.escape(value, b"html")?));
        }

        Ok(escaped)
    }

    /// `$this->escape($value, $strategy)`: what the escaper returns, as
    /// the method's `string` return type coerces it.
    fn escape(&self, value: &Value, strategy: &[u8]) -> Result<PhpString, Error> {
        let escaped = self.escaper.escape(value, strategy, None, false)?;
        match escaped {
            Value::String(s) => Ok(s),
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => to_php_string(&escaped),
            Value::Object(ref o) if o.is_stringable() => to_php_string(&escaped),
            other => Err(Error::exception(
                "TypeError",
                format!(
                    "{CLASS}::escape(): Return value must be of type string, {} returned",
                    other.debug_type()
                ),
            )),
        }
    }

    fn escape_bytes(&self, value: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(self
            .escape(&Value::String(PhpString::from(value)), b"html")?
            .as_bytes()
            .to_vec())
    }

    /// A method's result for [`PhpObject::call_method`].
    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Error>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "__tostring" => self.render().map(Value::String),
            "toarray" | "getiterator" => self.to_array().map(Value::Array),
            "toescapedarray" => self.to_escaped_array().map(Value::Array),
            "addcontroller" => self.call_add_controller(arguments),
            "addaction" => self.call_add_action(arguments),
            "addtarget" => self.call_add_target(arguments),
            "addattribute" => self.call_add_attribute(arguments),
            _ => return None,
        })
    }

    fn call_add_controller(&self, arguments: &[Value]) -> Result<Value, Error> {
        let method = format!("{CLASS}::addController");
        let name = string_argument(&method, 1, "controllerName", &argument(arguments, 0))?;
        let values = array_argument(&method, 2, "controllerValues", arguments.get(1))?;
        let classes = array_argument(&method, 3, "controllerClasses", arguments.get(2))?;
        let outlets = array_argument(&method, 4, "controllerOutlets", arguments.get(3))?;
        self.add_controller(&name, &values, &classes, &outlets)?;
        Ok(Value::Null)
    }

    fn call_add_action(&self, arguments: &[Value]) -> Result<Value, Error> {
        let method = format!("{CLASS}::addAction");
        let controller = string_argument(&method, 1, "controllerName", &argument(arguments, 0))?;
        let action = string_argument(&method, 2, "actionName", &argument(arguments, 1))?;
        let event = nullable_string_argument(&method, 3, "eventName", &argument(arguments, 2))?;
        let parameters = array_argument(&method, 4, "parameters", arguments.get(3))?;
        self.add_action(&controller, &action, event.as_deref(), &parameters)?;
        Ok(Value::Null)
    }

    fn call_add_target(&self, arguments: &[Value]) -> Result<Value, Error> {
        let method = format!("{CLASS}::addTarget");
        let controller = string_argument(&method, 1, "controllerName", &argument(arguments, 0))?;
        let targets = nullable_string_argument(&method, 2, "targetNames", &argument(arguments, 1))?;
        self.add_target(&controller, targets.as_deref())?;
        Ok(Value::Null)
    }

    fn call_add_attribute(&self, arguments: &[Value]) -> Result<Value, Error> {
        let method = format!("{CLASS}::addAttribute");
        let name = string_argument(&method, 1, "name", &argument(arguments, 0))?;
        let value = string_argument(&method, 2, "value", &argument(arguments, 1))?;
        self.add_attribute(&name, &value)?;
        Ok(Value::Null)
    }
}

/// The argument at `index`; `null` when it is missing.
fn argument(arguments: &[Value], index: usize) -> Value {
    arguments.get(index).cloned().unwrap_or(Value::Null)
}

impl PhpObject for StimulusAttributes {
    fn class(&self) -> &str {
        CLASS
    }

    /// No public properties.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `__toString()`; `None` when it fails (see [`Self::render`] for the
    /// error).
    fn to_php_string(&self) -> Option<PhpString> {
        self.render().ok()
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        ["Stringable", "IteratorAggregate", "Traversable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "getIterator",
            "addController",
            "addAction",
            "addTarget",
            "addAttribute",
            "__toString",
            "toArray",
            "toEscapedArray",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.call(name, arguments)
            .map(|result| result.map_err(|e| Thrown::new(e.class(), e.message().to_vec(), 0)))
    }

    /// `getIterator()`: an `ArrayIterator` over [`Self::to_array`].
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(
            self.to_array()
                .map(|array| {
                    array
                        .iter()
                        .map(|(k, v)| (k.to_value(), v.clone()))
                        .collect()
                })
                .map_err(|e| Thrown::new(e.class(), e.message().to_vec(), 0)),
        )
    }
}

/// A `string` parameter in coercive typing mode: scalars and `Stringable`
/// objects become strings.
///
/// # Errors
///
/// PHP's `TypeError` for any other value (`null` too).
pub fn string_argument(
    method: &str,
    position: usize,
    name: &str,
    value: &Value,
) -> Result<Vec<u8>, Error> {
    match value {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            Ok(to_php_string(value)?.as_bytes().to_vec())
        }
        Value::Object(o) if o.is_stringable() => Ok(to_php_string(value)?.as_bytes().to_vec()),
        other => Err(type_error(method, position, name, "string", other)),
    }
}

/// A `?string` parameter in coercive typing mode.
///
/// # Errors
///
/// PHP's `TypeError` for a value that is not `null` and not a string.
pub fn nullable_string_argument(
    method: &str,
    position: usize,
    name: &str,
    value: &Value,
) -> Result<Option<Vec<u8>>, Error> {
    match value {
        Value::Null => Ok(None),
        other => string_argument(method, position, name, other)
            .map(Some)
            .map_err(|_| type_error(method, position, name, "?string", other)),
    }
}

/// An `array` parameter with `[]` as default: `None` is a missing
/// argument.
///
/// # Errors
///
/// PHP's `TypeError` for a value that is not an array.
pub fn array_argument(
    method: &str,
    position: usize,
    name: &str,
    value: Option<&Value>,
) -> Result<PhpArray, Error> {
    match value {
        None => Ok(PhpArray::new()),
        Some(Value::Array(array)) => Ok(array.clone()),
        Some(other) => Err(type_error(method, position, name, "array", other)),
    }
}

/// PHP's `TypeError` for an argument of a method:
/// `{method}(): Argument #{position} (${name}) must be of type {type},
/// {given} given`.
#[must_use]
pub fn type_error(method: &str, position: usize, name: &str, ty: &str, given: &Value) -> Error {
    Error::exception(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {ty}, {} given",
            given.debug_type()
        ),
    )
}

/// `getFormattedValue($value)`: a `Stringable` as its string, another
/// non-scalar value as its JSON, a bool as `true` or `false`, and a
/// scalar as its string.
///
/// # Errors
///
/// What a `JsonSerializable` object throws.
pub fn formatted_value(value: &Value) -> Result<PhpString, Error> {
    Ok(match value {
        Value::Object(o) if o.is_stringable() => to_php_string(value)?,
        Value::Bool(b) => PhpString::from(if *b { "true" } else { "false" }),
        Value::Int(_) | Value::Float(_) | Value::String(_) => to_php_string(value)?,
        // !is_scalar(): json_encode(), whose false is ''
        other => match json::encode(other, 0, JSON_DEPTH) {
            Ok(encoded) => PhpString::from(encoded.json.unwrap_or_default()),
            Err(EncodeFailure::Thrown(thrown)) => return Err(thrown.into()),
            Err(_) => PhpString::default(),
        },
    })
}

/// `normalizeControllerName()`: `/` becomes `--`, `_` becomes `-`, and a
/// leading `@` is removed.
#[must_use]
pub fn normalize_controller_name(controller_name: &[u8]) -> Vec<u8> {
    let mut normalized = Vec::with_capacity(controller_name.len());
    for &b in controller_name {
        match b {
            b'/' => normalized.extend_from_slice(b"--"),
            b'_' => normalized.push(b'-'),
            _ => normalized.push(b),
        }
    }

    normalized
        .strip_prefix(b"@")
        .map_or_else(|| normalized.clone(), <[u8]>::to_vec)
}

/// `normalizeEventName()`: `preg_replace_callback('/^.+(?=:)/', ...)`
/// normalizes, as a controller name, the text before the last `:` of the
/// first line.
#[must_use]
pub fn normalize_event_name(event_name: &[u8]) -> Vec<u8> {
    // `.` does not match a newline: the match is inside the first line
    let first_line = event_name
        .iter()
        .position(|&b| b == b'\n')
        .map_or(event_name, |end| &event_name[..end]);
    // `.+` is greedy and needs one byte at least
    match first_line.iter().rposition(|&b| b == b':') {
        Some(colon) if colon > 0 => {
            let mut out = normalize_controller_name(&event_name[..colon]);
            out.extend_from_slice(&event_name[colon..]);
            out
        }
        _ => event_name.to_vec(),
    }
}

/// `[a-zA-Z0-9\x7f-\xff]`.
const fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b >= 0x7f
}

/// `normalizeKeyName()`: the key in kebab case, as symfony/string's
/// `ByteString::camel()` then `snake()` with `-` make it.
#[must_use]
pub fn normalize_key_name(key: &[u8]) -> Vec<u8> {
    // preg_replace('/[^a-zA-Z0-9\x7f-\xff]++/', ' ', $str), then
    // ucwords() and str_replace(' ', '', ...), then ucfirst()
    let mut camel = Vec::with_capacity(key.len());
    let mut word_start = true;
    let mut in_separator = false;
    for &b in key {
        if is_word_byte(b) {
            camel.push(if word_start {
                b.to_ascii_uppercase()
            } else {
                b
            });
            word_start = false;
            in_separator = false;
        } else if !in_separator {
            in_separator = true;
            word_start = true;
        }
    }

    // '/([A-Z]+)([A-Z][a-z])/' => '\1-\2': a run of two capitals or more
    // followed by a small letter gets a '-' before its last capital
    let mut first = Vec::with_capacity(camel.len() + 4);
    let mut i = 0;
    while i < camel.len() {
        if camel[i].is_ascii_uppercase() {
            let end = camel[i..]
                .iter()
                .position(|b| !b.is_ascii_uppercase())
                .map_or(camel.len(), |n| i + n);
            if end - i >= 2 && camel.get(end).is_some_and(u8::is_ascii_lowercase) {
                first.extend_from_slice(&camel[i..end - 1]);
                first.push(b'-');
                first.extend_from_slice(&camel[end - 1..=end]);
                i = end + 1;
            } else {
                first.extend_from_slice(&camel[i..end]);
                i = end;
            }
        } else {
            first.push(camel[i]);
            i += 1;
        }
    }

    // '/([a-z\d])([A-Z])/' => '\1-\2'
    let mut snake = Vec::with_capacity(first.len() + 4);
    let mut i = 0;
    while i < first.len() {
        let b = first[i];
        snake.push(b);
        if (b.is_ascii_lowercase() || b.is_ascii_digit())
            && first.get(i + 1).is_some_and(u8::is_ascii_uppercase)
        {
            snake.push(b'-');
            snake.push(first[i + 1]);
            i += 2;
        } else {
            i += 1;
        }
    }

    // strtolower(): ASCII only since PHP 8.2
    snake.make_ascii_lowercase();
    snake
}
