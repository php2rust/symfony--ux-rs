//! `Type`: the kinds of registry.
//!
//! Upstream: symfony/ux-toolkit src/Registry/Type.php

/// `enum Type: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Type {
    /// `Local = 'local'`.
    Local,
    /// `GitHub = 'github'`.
    GitHub,
}

impl Type {
    /// `->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::GitHub => "github",
        }
    }
}
