//! `CursorOrder`: the order a cursor adapter uses, either fields and a
//! direction (local queries) or an opaque identity (remote sources), with
//! the fingerprint that signed cursor tokens carry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Cursor/CursorOrder.php

use php_value::{PhpArray, Value};

use crate::php::{json_encode, sha256};
use crate::{Error, Result};

/// `'ASC'` or `'DESC'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorDirection {
    /// `'ASC'`.
    Asc,
    /// `'DESC'`.
    Desc,
}

impl CursorDirection {
    /// The direction as PHP writes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Asc => "ASC",
            Self::Desc => "DESC",
        }
    }
}

/// `CursorOrder`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorOrder {
    fingerprint_input: String,
    fields: Option<Vec<String>>,
    direction: Option<CursorDirection>,
}

impl CursorOrder {
    /// `CursorOrder::byFields($fields, $direction)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for no fields, an empty field, or a
    /// direction other than ASC or DESC (in any case).
    pub fn by_fields<S: AsRef<str>>(fields: &[S], direction: &str) -> Result<Self> {
        let fields: Vec<String> = fields.iter().map(|f| f.as_ref().to_owned()).collect();
        if fields.is_empty() || fields.iter().any(String::is_empty) {
            return Err(Error::invalid_argument(
                "Cursor order fields must be non-empty strings.",
            ));
        }
        let direction = match direction.to_ascii_uppercase().as_str() {
            "ASC" => CursorDirection::Asc,
            "DESC" => CursorDirection::Desc,
            _ => {
                return Err(Error::invalid_argument(
                    "Cursor order direction must be \"ASC\" or \"DESC\".",
                ));
            }
        };
        let mut input = PhpArray::new();
        input.insert("type", Value::from("fields"));
        input.insert(
            "fields",
            Value::Array(PhpArray::list(
                fields.iter().map(|f| Value::from(f.as_str())),
            )),
        );
        input.insert("direction", Value::from(direction.as_str()));
        Ok(Self {
            fingerprint_input: json_encode(&Value::Array(input))?,
            fields: Some(fields),
            direction: Some(direction),
        })
    }

    /// `CursorOrder::byIdentity($identity)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty identity.
    pub fn by_identity(identity: &str) -> Result<Self> {
        if identity.is_empty() {
            return Err(Error::invalid_argument(
                "Cursor order identity must not be empty.",
            ));
        }
        let mut input = PhpArray::new();
        input.insert("type", Value::from("opaque"));
        input.insert("identity", Value::from(identity));
        Ok(Self {
            fingerprint_input: json_encode(&Value::Array(input))?,
            fields: None,
            direction: None,
        })
    }

    /// `getFields()`: `None` for an opaque order.
    pub fn get_fields(&self) -> Option<&[String]> {
        self.fields.as_deref()
    }

    /// `getDirection()`: `None` for an opaque order.
    pub const fn get_direction(&self) -> Option<CursorDirection> {
        self.direction
    }

    /// `getFingerprint()`.
    pub fn get_fingerprint(&self) -> String {
        sha256(self.fingerprint_input.as_bytes())
    }
}
