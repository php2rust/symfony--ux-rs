//! `Fit`: the resize behaviours every supported provider implements.
//!
//! Upstream: symfony/ux-image src/Fit.php

use php_value::object::EnumCase;
use php_value::{PhpObject, Value};

/// `enum Fit: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// `case Cover`.
    Cover,
    /// `case Contain`.
    Contain,
}

impl Fit {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\UX\\Image\\Fit";

    /// `Fit::cases()`.
    pub const CASES: [Self; 2] = [Self::Cover, Self::Contain];

    /// `->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Cover => "cover",
            Self::Contain => "contain",
        }
    }

    /// `->name`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cover => "Cover",
            Self::Contain => "Contain",
        }
    }

    /// `Fit::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::CASES.into_iter().find(|fit| fit.value() == value)
    }

    /// The case as a PHP value (an enum case object).
    pub fn to_value(self) -> Value {
        let cases: Vec<_> = Self::CASES
            .iter()
            .map(|fit| (fit.name().to_owned(), Some(Value::from(fit.value()))))
            .collect();
        let case = EnumCase::declare(Self::CLASS, &cases)
            .into_iter()
            .find(|case| case.name() == self.name());
        case.map_or(Value::Null, |case| Value::Object(case.object()))
    }

    /// The case a PHP value holds, when it is a `Fit` case object.
    pub fn from_php(value: &Value) -> Option<Self> {
        let case = value.as_object()?.downcast_ref::<EnumCase>()?;
        if !case.instance_of(Self::CLASS) {
            return None;
        }
        Self::CASES
            .into_iter()
            .find(|fit| fit.name() == case.name())
    }
}
