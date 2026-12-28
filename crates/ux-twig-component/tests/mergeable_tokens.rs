//! The runtime of `mergeable_extension.rs`: `MergeableExtension::mergeableTokens()`
//! and the anonymous class it returns, a token list that implements
//! twig/html-extra's merge protocol.
//!
//! Upstream: symfony/ux-twig-component tests/Fixtures/MergeableExtension.php

use php_value::value::new_object;
use php_value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};
use twig::runtime::{Call, R, to_php_string};
use twig_html_extra::html_attr::{ATTRIBUTE_VALUE_INTERFACE, MERGEABLE_INTERFACE};

/// `new class([...]) implements \Stringable, AttributeValueInterface,
/// MergeableInterface`.
#[derive(Debug)]
struct Tokens(Vec<Vec<u8>>);

impl Tokens {
    /// `is_iterable($v) ? [...$v] : array_filter([(string) $v], 'strlen')`
    /// (`strlen` only for `appendFrom()`'s and `mergeInto()`'s scalars).
    fn of(value: &Value, filter_empty: bool) -> Result<Vec<Vec<u8>>, Thrown> {
        let string = |value: &Value| -> Result<Vec<u8>, Thrown> {
            to_php_string(value)
                .map(|s| s.as_bytes().to_vec())
                .map_err(|e| {
                    Thrown::new(
                        e.class(),
                        String::from_utf8_lossy(e.message()).into_owned(),
                        0,
                    )
                })
        };
        if let Value::Array(values) = value {
            return values.values().map(string).collect();
        }
        if let Value::Object(o) = value
            && let Some(traversed) = o.traverse()
        {
            return traversed?.iter().map(|(_, v)| string(v)).collect();
        }
        let text = string(value)?;
        Ok(if filter_empty && text.is_empty() {
            Vec::new()
        } else {
            vec![text]
        })
    }

    /// `getValue()`.
    fn value(&self) -> Value {
        if self.0.is_empty() {
            Value::Null
        } else {
            Value::String(PhpString::from(self.0.join(&b' ')))
        }
    }
}

impl PhpObject for Tokens {
    fn class(&self) -> &'static str {
        "Stringable@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0.join(&b' ')))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Stringable" || class == ATTRIBUTE_VALUE_INTERFACE || class == MERGEABLE_INTERFACE
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or(Value::Null);
        let other = |value: &Value| -> Result<Vec<Vec<u8>>, Thrown> {
            if let Value::Object(o) = value
                && let Some(other) = o.downcast_ref::<Self>()
            {
                return Ok(other.0.clone());
            }
            Self::of(value, true)
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "getvalue" => Ok(self.value()),
            // `$previous instanceof self ? $previous->tokens : array_filter([(string) $previous], 'strlen')`
            "mergeinto" => match argument {
                Value::Object(ref o) if o.downcast_ref::<Self>().is_some() => other(&argument),
                Value::Array(_) => Ok(vec![b"Array".to_vec()]),
                ref scalar => Self::of(scalar, true),
            }
            .map(|mut tokens| {
                tokens.extend(self.0.iter().cloned());
                Value::new_object(Self(tokens))
            }),
            "appendfrom" => other(&argument).map(|tokens| {
                let mut merged = self.0.clone();
                merged.extend(tokens);
                Value::new_object(Self(merged))
            }),
            _ => return None,
        })
    }
}

/// `mergeableTokens($tokens)`.
pub fn mergeable_tokens(_call: &Call<'_>, mut arguments: Vec<Value>) -> R {
    let tokens = if arguments.is_empty() {
        Value::Null
    } else {
        arguments.swap_remove(0)
    };
    let tokens = match &tokens {
        Value::Array(_) | Value::Object(_) => Tokens::of(&tokens, false),
        other => to_php_string(other)
            .map(|s| vec![s.as_bytes().to_vec()])
            .map_err(|e| {
                Thrown::new(
                    e.class(),
                    String::from_utf8_lossy(e.message()).into_owned(),
                    0,
                )
            }),
    };
    match tokens {
        Ok(tokens) => Ok(Value::new_object(Tokens(tokens))),
        Err(e) => Err(twig::Error::exception(
            &e.class,
            e.message.to_string_lossy().into_owned(),
        )),
    }
}

/// `MergeableExtension::mergeableTokens($value)` for a string.
pub fn mergeable_tokens_of(value: &str) -> Object {
    new_object(Tokens(vec![value.as_bytes().to_vec()]))
}
