//! Port of src/CalendarLink.php: a PHP object, so that templates read
//! its properties and print it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/CalendarLink.php

use php_value::{PhpArray, PhpObject, PhpString, Value, php_array};

/// `CalendarLink::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\CalendarLink";

/// `final class CalendarLink implements \Stringable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarLink {
    /// `$provider`.
    pub provider: String,
    /// `$label`.
    pub label: String,
    /// `$url`.
    pub url: String,
}

impl CalendarLink {
    /// `new CalendarLink($provider, $label, $url)`.
    #[must_use]
    pub fn new(provider: &str, label: &str, url: String) -> Self {
        Self {
            provider: provider.to_owned(),
            label: label.to_owned(),
            url,
        }
    }
}

impl PhpObject for CalendarLink {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        php_array![
            "provider" => self.provider.as_str(),
            "label" => self.label.as_str(),
            "url" => self.url.as_str(),
        ]
    }

    /// `__toString()`.
    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.url.as_str()))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Stringable")
    }
}

impl From<CalendarLink> for Value {
    fn from(link: CalendarLink) -> Self {
        Self::new_object(link)
    }
}
