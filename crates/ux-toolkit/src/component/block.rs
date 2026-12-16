//! `Block`: a documented block of a component.
//!
//! Upstream: symfony/ux-toolkit src/Component/Block.php

use crate::assert::Assert;
use crate::exception::Result;

/// `final class Block`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// `$name`.
    pub name: String,
    /// `$description`.
    pub description: String,
}

impl Block {
    /// `new Block($name, $description)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for an invalid block name.
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Result<Self> {
        let name = name.into();
        Assert::block_name(&name)?;
        Ok(Self {
            name,
            description: description.into(),
        })
    }
}
