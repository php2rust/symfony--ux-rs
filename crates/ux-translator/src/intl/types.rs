//! Port of `Symfony\UX\Translator\Intl\Type`: the node types of a parsed
//! message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-translator src/Intl/Type.php

/// `Type::LITERAL`.
pub const LITERAL: &str = "literal";
/// `Type::ARGUMENT`.
pub const ARGUMENT: &str = "argument";
/// `Type::NUMBER`.
pub const NUMBER: &str = "number";
/// `Type::DATE`.
pub const DATE: &str = "date";
/// `Type::TIME`.
pub const TIME: &str = "time";
/// `Type::SELECT`.
pub const SELECT: &str = "select";
/// `Type::PLURAL`.
pub const PLURAL: &str = "plural";
/// `Type::POUND`.
pub const POUND: &str = "pound";
/// `Type::TAG`.
pub const TAG: &str = "tag";
