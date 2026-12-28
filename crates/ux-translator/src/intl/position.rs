//! Port of `Symfony\UX\Translator\Intl\Position`: an offset (in the
//! message's grapheme clusters), a line and a column.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/Intl/Position.php

/// `final class Position`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// `$offset`.
    pub offset: i64,
    /// `$line`.
    pub line: i64,
    /// `$column`.
    pub column: i64,
}

impl Position {
    /// `new Position($offset, $line, $column)`.
    #[must_use]
    pub const fn new(offset: i64, line: i64, column: i64) -> Self {
        Self {
            offset,
            line,
            column,
        }
    }

    /// Past `code`: a line feed starts the next line.
    pub(super) const fn advance(&mut self, code: u32) {
        if 10 == code
        /* '\n' */
        {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        self.offset += 1;
    }
}
