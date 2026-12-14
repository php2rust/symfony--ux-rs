//! `PaginationInfoFormatter`: "Showing 11-20 of 100" and the other info
//! messages, translated.
//!
//! Message ids are the natural English messages: without a translator,
//! `TranslatorTrait` renders them as they are, including "%count%"
//! pluralization.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-pagination src/PaginationInfoFormatter.php

#![expect(
    clippy::disallowed_types,
    reason = "the translator is a shared service (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_translation_contracts::{TranslatorInterface, TranslatorTrait};

use crate::Result;
use crate::pagination_interface::{CursorPaginationInterface, NumberedPaginationInterface};

/// The translation domain.
const DOMAIN: &str = "UXPaginationBundle";

/// `PaginationInfoFormatter`.
#[derive(Clone)]
pub struct PaginationInfoFormatter {
    translator: Arc<dyn TranslatorInterface>,
}

impl fmt::Debug for PaginationInfoFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaginationInfoFormatter")
            .finish_non_exhaustive()
    }
}

impl Default for PaginationInfoFormatter {
    fn default() -> Self {
        Self::new(None)
    }
}

impl PaginationInfoFormatter {
    /// The class.
    pub const CLASS: &'static str = "Symfony\\UX\\Pagination\\PaginationInfoFormatter";

    /// `new PaginationInfoFormatter($translator)`.
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        Self {
            translator: translator.unwrap_or_else(|| Arc::new(TranslatorTrait::new())),
        }
    }

    /// `$translator->trans($id, $parameters, 'UXPaginationBundle')`.
    fn trans(&self, id: &str, parameters: &[(&str, i64)]) -> Result<String> {
        let mut array = PhpArray::new();
        for &(name, value) in parameters {
            array.insert(name, Value::Int(value));
        }
        let message = self
            .translator
            .trans(Some(id.as_bytes()), &array, Some(DOMAIN), None)?;
        Ok(message.to_string_lossy().into_owned())
    }

    /// `format($pagination)`: the info message of offset pagination.
    pub fn format(&self, pagination: &dyn NumberedPaginationInterface) -> Result<String> {
        if pagination.count()? == 0 {
            return self.trans("No items", &[]);
        }
        let start = pagination.get_first_item_number()?.unwrap_or_default();
        let end = pagination.get_last_item_number()?.unwrap_or_default();
        if let Some(total) = pagination.get_total_items()? {
            return self.trans(
                "Showing %start%-%end% of %total%",
                &[("%start%", start), ("%end%", end), ("%total%", total)],
            );
        }
        self.trans(
            "Showing %start%-%end%",
            &[("%start%", start), ("%end%", end)],
        )
    }

    /// `formatCursor($pagination)`: the info message of cursor
    /// pagination.
    pub fn format_cursor(&self, pagination: &dyn CursorPaginationInterface) -> Result<String> {
        let count = pagination.count()?;
        if count == 0 {
            return self.trans("No items", &[]);
        }
        if pagination.has_next()? {
            return self.trans(
                "Showing %count% item|Showing %count% items",
                &[("%count%", count)],
            );
        }
        self.trans(
            "Showing %count% item (last page)|Showing %count% items (last page)",
            &[("%count%", count)],
        )
    }
}
