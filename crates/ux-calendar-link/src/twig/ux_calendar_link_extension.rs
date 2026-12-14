//! Port of src/Twig/UXCalendarLinkExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-calendar-link src/Twig/UXCalendarLinkExtension.php

use std::any::Any;

use twig::TwigCallable;
use twig::extension::Extension;

use crate::twig::callables;

/// `UXCalendarLinkExtension::class`.
pub const CLASS: &str = "Symfony\\UX\\CalendarLink\\Twig\\UXCalendarLinkExtension";

/// `final class UXCalendarLinkExtension extends AbstractExtension`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UxCalendarLinkExtension;

impl Extension for UxCalendarLinkExtension {
    fn name(&self) -> &'static str {
        CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
