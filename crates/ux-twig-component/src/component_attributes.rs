//! Port of `Symfony\UX\TwigComponent\ComponentAttributes`: the HTML
//! attributes of a component, printed as `html_attr` prints them.
//!
//! The object is a PHP object ([`PhpObject`]): `(string)` gives the
//! escaped attributes, `foreach` gives [`ComponentAttributes::all`] and
//! `count()` its size. `render()` marks an attribute as printed, so that
//! `(string)` leaves it out; as PHP objects are handles, that list is
//! behind a [`Mutex`].
//!
//! Upstream: symfony/ux-twig-component src/ComponentAttributes.php

use std::fmt;
use std::sync::{Mutex, MutexGuard};

use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_stimulus_bundle::dto::stimulus_attributes::{
    StimulusAttributes, string_argument, type_error,
};
use twig::Error;
use twig::runtime::escaper::EscaperRuntime;
use twig::runtime::to_php_string;
use twig_html_extra::html_attr::{append_from, is_mergeable, merge_into};
use twig_html_extra::runtime::html_attr_value;

/// The PHP class name.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\ComponentAttributes";

/// The keys whose default is prepended to the value in `defaults()`.
const PREPENDED_KEYS: [&[u8]; 3] = [b"class", b"data-controller", b"data-action"];

/// `ComponentAttributes`.
pub struct ComponentAttributes {
    attributes: PhpArray,
    escaper: EscaperRuntime,
    /// `$rendered`: the attributes that `render()` printed.
    rendered: Mutex<Vec<Vec<u8>>>,
}

impl fmt::Debug for ComponentAttributes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentAttributes")
            .field("attributes", &self.attributes)
            .finish_non_exhaustive()
    }
}

/// The error for a lock that a panic left poisoned.
fn poisoned() -> Error {
    Error::exception("Error", "The ComponentAttributes state is not available")
}

/// The bytes of a value that the escaper returned (a string in practice).
fn value_bytes(value: Value) -> Result<Vec<u8>, Error> {
    match value {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        other => Ok(to_php_string(&other)?.as_bytes().to_vec()),
    }
}

/// `.` in a pattern without the `s` modifier: any byte except `\n`.
const fn is_dot(byte: u8) -> bool {
    byte != b'\n'
}

/// `\w` in a pattern without the `u` modifier.
const fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The subject without the one `\n` at its end that `$` may stand before.
fn without_final_newline(subject: &[u8]) -> &[u8] {
    subject.strip_suffix(b"\n").unwrap_or(subject)
}

/// `preg_match('#^([\w-]+):(.+)$#', $key, $matches)`: the two groups.
fn nested_match(key: &[u8]) -> Option<(&[u8], &[u8])> {
    let colon = key.iter().position(|&b| b == b':')?;
    let (namespace, rest) = (&key[..colon], &key[colon + 1..]);
    if namespace.is_empty() || !namespace.iter().all(|&b| is_word(b) || b == b'-') {
        return None;
    }
    // `(.+)` takes all bytes up to the end, or up to a final "\n"
    let name = if rest.iter().copied().all(is_dot) {
        rest
    } else {
        without_final_newline(rest)
    };
    (!name.is_empty() && name.iter().copied().all(is_dot)).then_some((namespace, name))
}

/// `preg_match('#^<prefix>([a-z]+):[^:]+$#', $key)`, for `x-` (Alpine.js)
/// and `v-` (Vue.js).
fn is_directive(key: &[u8], prefix: &[u8]) -> bool {
    let Some(rest) = key.strip_prefix(prefix) else {
        return false;
    };
    let Some(colon) = rest.iter().position(|&b| b == b':') else {
        return false;
    };
    let (directive, argument) = (&rest[..colon], &rest[colon + 1..]);
    !directive.is_empty()
        && directive.iter().all(u8::is_ascii_lowercase)
        && !argument.is_empty()
        && !argument.contains(&b':')
}

/// `isset($array[$key])`: the key is there and its value is not `null`.
fn isset(array: &PhpArray, key: &Key) -> bool {
    array.get(key).is_some_and(|value| !value.is_null())
}

impl ComponentAttributes {
    /// `new ComponentAttributes($attributes, $escaper)`.
    #[must_use]
    pub const fn new(attributes: PhpArray, escaper: EscaperRuntime) -> Self {
        Self {
            attributes,
            escaper,
            rendered: Mutex::new(Vec::new()),
        }
    }

    fn rendered(&self) -> Result<MutexGuard<'_, Vec<Vec<u8>>>, Error> {
        self.rendered.lock().map_err(|_| poisoned())
    }

    /// `isset($this->rendered[$key])`.
    fn is_rendered(&self, key: &[u8]) -> Result<bool, Error> {
        Ok(self.rendered()?.iter().any(|k| k == key))
    }

    /// `__toString()`: the attributes as `html_attr` prints them, each
    /// with a space before it. A nested attribute (`title:class`) is left
    /// out, except an Alpine.js or Vue.js directive (`x-on:click`).
    ///
    /// # Errors
    ///
    /// `htmlAttrValue()`'s errors for a value, the escaper's errors.
    pub fn to_html(&self) -> Result<PhpString, Error> {
        let mut attributes = Vec::new();
        for (key, value) in self.attributes.iter() {
            let key = key.bytes();
            if self.is_rendered(&key)? {
                continue;
            }

            if key.contains(&b':')
                && nested_match(&key).is_some()
                && !is_directive(&key, b"x-")
                && !is_directive(&key, b"v-")
            {
                continue;
            }

            let Some(value) = html_attr_value(&key, value)? else {
                continue;
            };

            let name = self.escaper.escape(
                &Value::String(PhpString::from(key.as_ref())),
                b"html_attr_relaxed",
                None,
                false,
            )?;
            let value = self.escaper.escape(
                &Value::String(PhpString::from(value)),
                b"html",
                None,
                false,
            )?;
            attributes.push(b' ');
            attributes.extend_from_slice(&value_bytes(name)?);
            attributes.extend_from_slice(b"=\"");
            attributes.extend_from_slice(&value_bytes(value)?);
            attributes.push(b'"');
        }

        Ok(PhpString::from(attributes))
    }

    /// `render($attribute)`: the value of one attribute as `html_attr`
    /// prints it, not escaped, and marks it as printed; `None` when the
    /// attribute is left out (missing, `null`, `false`).
    ///
    /// # Errors
    ///
    /// `htmlAttrValue()`'s errors for the value.
    pub fn render(&self, attribute: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        let value = self
            .attributes
            .get(&Key::from_bytes(attribute))
            .cloned()
            .unwrap_or(Value::Null);
        let Some(value) = html_attr_value(attribute, &value)? else {
            return Ok(None);
        };

        {
            let mut rendered = self.rendered()?;
            if !rendered.iter().any(|k| k == attribute) {
                rendered.push(attribute.to_vec());
            }
        }

        Ok(Some(value))
    }

    /// `all()`.
    #[must_use]
    pub fn all(&self) -> PhpArray {
        self.attributes.clone()
    }

    /// `defaults($attributes)`: the attributes with these defaults for
    /// the keys that are not set. A `MergeableInterface` value (of the
    /// attributes or of the defaults) is merged through the merge
    /// protocol; for `class`, `data-controller` and `data-action` another
    /// value is prepended with its default as `"{default} {value}"`.
    /// The attributes that `render()` printed are left out.
    ///
    /// `attributes` is an `iterable`: an array, a [`StimulusAttributes`]
    /// (its `toArray()`) or another `Traversable` object.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a value that is not iterable; what the
    /// iteration or a `mergeInto()`/`appendFrom()` call throws.
    pub fn defaults(&self, attributes: &Value) -> Result<Self, Error> {
        let mut defaults = match attributes {
            Value::Array(array) => array.clone(),
            Value::Object(o) => {
                if let Some(stimulus) = o.downcast_ref::<StimulusAttributes>() {
                    stimulus.to_array()?
                } else {
                    // iterator_to_array($attributes)
                    let entries = o
                        .traverse()
                        .ok_or_else(|| defaults_type_error(attributes))?
                        .map_err(Error::from)?;
                    let mut array = PhpArray::new();
                    for (key, value) in entries {
                        let key = Key::from_value(&key).ok_or_else(|| {
                            Error::exception(
                                "TypeError",
                                "Cannot access offset of type array on array",
                            )
                        })?;
                        array.insert(key, value);
                    }
                    array
                }
            }
            other => return Err(defaults_type_error(other)),
        };

        for (key, value) in self.attributes.iter() {
            if !isset(&defaults, key) {
                defaults.insert(key.clone(), value.clone());

                continue;
            }

            let default = defaults.get(key).cloned().unwrap_or(Value::Null);

            let merged = if is_mergeable(value) {
                merge_into(value, &default)?
            } else if is_mergeable(&default) {
                append_from(&default, value)?
            } else if PREPENDED_KEYS.contains(&key.bytes().as_ref()) {
                let mut text = to_php_string(&default)?.as_bytes().to_vec();
                text.push(b' ');
                text.extend_from_slice(to_php_string(value)?.as_bytes());
                Value::String(PhpString::from(text))
            } else {
                value.clone()
            };
            defaults.insert(key.clone(), merged);
        }

        for attribute in self.rendered()?.iter() {
            defaults.remove(&Key::from_bytes(attribute));
        }

        Ok(Self::new(defaults, self.escaper.clone()))
    }

    /// `only(...$keys)`: only these attributes.
    #[must_use]
    pub fn only(&self, keys: &[&[u8]]) -> Self {
        let mut attributes = PhpArray::new();

        for (key, value) in self.attributes.iter() {
            // in_array($key, $keys, true): an integer key is never one of
            // the string keys
            if matches!(key, Key::Str(_)) && keys.contains(&key.bytes().as_ref()) {
                attributes.insert(key.clone(), value.clone());
            }
        }

        Self::new(attributes, self.escaper.clone())
    }

    /// `without(...$keys)`: all but these attributes. As PHP's `clone`,
    /// the copy has no printed attributes.
    #[must_use]
    pub fn without(&self, keys: &[&[u8]]) -> Self {
        let mut attributes = self.attributes.clone();

        for key in keys {
            attributes.remove(&Key::from_bytes(key));
        }

        Self::new(attributes, self.escaper.clone())
    }

    /// `remove($key)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a key that is an array or an object.
    pub fn remove(&self, key: &Value) -> Result<Self, Error> {
        let mut attributes = self.attributes.clone();

        let key = Key::from_value(key).ok_or_else(|| {
            Error::exception(
                "TypeError",
                format!("Cannot unset offset of type {} on array", key.debug_type()),
            )
        })?;
        attributes.remove(&key);

        Ok(Self::new(attributes, self.escaper.clone()))
    }

    /// `nested($namespace)`: the attributes `<namespace>:<name>`, as
    /// `<name>`.
    #[must_use]
    pub fn nested(&self, namespace: &[u8]) -> Self {
        let mut attributes = PhpArray::new();

        for (key, value) in self.attributes.iter() {
            let key = key.bytes();
            if key.contains(&b':')
                && let Some((prefix, name)) = nested_match(&key)
                && prefix == namespace
            {
                attributes.insert(Key::from_bytes(name), value.clone());
            }
        }

        Self::new(attributes, self.escaper.clone())
    }

    /// `has($attribute)`: `array_key_exists()`, so `null` values count.
    #[must_use]
    pub fn has(&self, attribute: &[u8]) -> bool {
        self.attributes.contains_key(&Key::from_bytes(attribute))
    }

    /// `count()`.
    #[must_use]
    pub fn count(&self) -> usize {
        self.attributes.len()
    }

    /// A method's result for [`PhpObject::call_method`].
    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Error>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "__tostring" => self.to_html().map(Value::String),
            "render" => self.call_render(arguments),
            "all" | "getiterator" => Ok(Value::Array(self.all())),
            "defaults" => self
                .defaults(&argument(arguments, 0))
                .map(Value::new_object),
            "only" => keys_argument("only", arguments)
                .map(|keys| Value::new_object(self.only(&as_slices(&keys)))),
            "without" => keys_argument("without", arguments)
                .map(|keys| Value::new_object(self.without(&as_slices(&keys)))),
            "remove" => self.remove(&argument(arguments, 0)).map(Value::new_object),
            "nested" => string_argument(
                &format!("{CLASS}::nested"),
                1,
                "namespace",
                &argument(arguments, 0),
            )
            .map(|namespace| Value::new_object(self.nested(&namespace))),
            "has" => string_argument(
                &format!("{CLASS}::has"),
                1,
                "attribute",
                &argument(arguments, 0),
            )
            .map(|attribute| Value::Bool(self.has(&attribute))),
            "count" => Ok(Value::Int(count_value(self.count()))),
            _ => return None,
        })
    }

    fn call_render(&self, arguments: &[Value]) -> Result<Value, Error> {
        let attribute = string_argument(
            &format!("{CLASS}::render"),
            1,
            "attribute",
            &argument(arguments, 0),
        )?;
        Ok(self
            .render(&attribute)?
            .map_or(Value::Null, |v| Value::String(PhpString::from(v))))
    }
}

/// The argument at `index`; `null` when it is missing.
fn argument(arguments: &[Value], index: usize) -> Value {
    arguments.get(index).cloned().unwrap_or(Value::Null)
}

/// The `string ...$keys` arguments of `only()` and `without()`.
fn keys_argument(method: &str, arguments: &[Value]) -> Result<Vec<Vec<u8>>, Error> {
    let method = format!("{CLASS}::{method}");
    arguments
        .iter()
        .enumerate()
        .map(|(i, key)| string_argument(&method, i + 1, "keys", key))
        .collect()
}

fn as_slices(keys: &[Vec<u8>]) -> Vec<&[u8]> {
    keys.iter().map(Vec::as_slice).collect()
}

/// A count as a PHP `int`.
fn count_value(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// PHP's `TypeError` for a `defaults()` argument that is not iterable.
fn defaults_type_error(given: &Value) -> Error {
    type_error(
        &format!("{CLASS}::defaults"),
        1,
        "attributes",
        "iterable",
        given,
    )
}

impl PhpObject for ComponentAttributes {
    fn class(&self) -> &str {
        CLASS
    }

    /// No public properties.
    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `__toString()`; `None` when it fails (see [`Self::to_html`]).
    fn to_php_string(&self) -> Option<PhpString> {
        self.to_html().ok()
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "Stringable",
            "IteratorAggregate",
            "Traversable",
            "Countable",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "__toString",
            "__clone",
            "render",
            "all",
            "defaults",
            "only",
            "without",
            "remove",
            "nested",
            "getIterator",
            "has",
            "count",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.call(name, arguments)
            .map(|result| result.map_err(|e| Thrown::new(e.class(), e.message().to_vec(), 0)))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(count_value(self.count())))
    }

    /// `getIterator()`: an `ArrayIterator` over the attributes.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self
            .attributes
            .iter()
            .map(|(k, v)| (k.to_value(), v.clone()))
            .collect()))
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{is_directive, nested_match};

    #[rstest]
    #[case::simple(b"title:class", Some((&b"title"[..], &b"class"[..])))]
    #[case::two_levels(b"title:span:class", Some((&b"title"[..], &b"span:class"[..])))]
    #[case::final_newline(b"a:b\n", Some((&b"a"[..], &b"b"[..])))]
    #[case::inner_newline(b"a:b\nc", None)]
    #[case::empty_name(b"a:", None)]
    #[case::no_namespace(b":class", None)]
    #[case::at_sign(b"@a:b", None)]
    fn nested_regex(#[case] key: &[u8], #[case] expected: Option<(&[u8], &[u8])>) {
        assert_eq!(nested_match(key), expected);
    }

    #[rstest]
    #[case::alpine(b"x-on:click", true)]
    #[case::two_colons(b"x-on:click:x", false)]
    #[case::upper(b"x-On:click", false)]
    #[case::no_directive(b"x-:click", false)]
    fn alpine_regex(#[case] key: &[u8], #[case] expected: bool) {
        assert_eq!(is_directive(key, b"x-"), expected);
    }
}
