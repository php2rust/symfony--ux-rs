//! `Prop`: a documented prop of a component.
//!
//! Upstream: symfony/ux-toolkit src/Component/Prop.php

use crate::assert::Assert;
use crate::exception::Result;

/// `final class Prop`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prop {
    /// `$name`.
    pub name: String,
    /// `$type`.
    pub r#type: String,
    /// `$description`.
    pub description: String,
    /// The default value sourced from the `{%- props -%}` declaration,
    /// rendered in its canonical form, or `None` when the prop is required
    /// (no default declared).
    pub default: Option<String>,
}

impl Prop {
    /// `new Prop($name, $type, $description, $default)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for an invalid prop name.
    pub fn new(
        name: impl Into<String>,
        r#type: impl Into<String>,
        description: impl Into<String>,
        default: Option<String>,
    ) -> Result<Self> {
        let name = name.into();
        Assert::prop_name(&name)?;
        Ok(Self {
            name,
            r#type: r#type.into(),
            description: description.into(),
            default,
        })
    }
}
