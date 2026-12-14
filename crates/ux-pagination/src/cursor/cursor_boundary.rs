//! `CursorBoundary`: the values of the item a cursor points from, and the
//! direction it points to.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/Cursor/CursorBoundary.php

use php_value::Value;

/// `CursorBoundary`.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorBoundary {
    /// `$values`: ints, strings and floats.
    pub values: Vec<Value>,
    /// `$forward`: `true` for a "next" cursor.
    pub forward: bool,
}

impl CursorBoundary {
    /// `new CursorBoundary($values)`: a boundary that points forward.
    pub const fn new(values: Vec<Value>) -> Self {
        Self {
            values,
            forward: true,
        }
    }

    /// `new CursorBoundary($values, false)`: a boundary that points back.
    pub const fn backward(values: Vec<Value>) -> Self {
        Self {
            values,
            forward: false,
        }
    }

    /// `getValues()`.
    pub fn get_values(&self) -> &[Value] {
        &self.values
    }

    /// `pointsForward()`.
    pub const fn points_forward(&self) -> bool {
        self.forward
    }
}
