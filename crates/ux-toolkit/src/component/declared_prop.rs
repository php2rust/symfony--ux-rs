//! `DeclaredProp`: a prop of a `{% props %}` declaration.
//!
//! Upstream: symfony/ux-toolkit src/Component/DeclaredProp.php

/// `final class DeclaredProp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredProp {
    /// `$name`.
    pub name: String,
    /// `$hasDefault`.
    pub has_default: bool,
    /// The default value rendered in its canonical form: strings are
    /// single-quoted (`'default'`, `''`), while booleans, numbers, `null`,
    /// arrays and hashes stay bare. `None` when the prop has no default
    /// (i.e. it is required), or when the default is not a literal.
    pub default: Option<String>,
    /// The raw `## <type> <description>` documentation attached to the
    /// prop (Twig 3.29+), or `None` when the prop carries no documentation
    /// comment.
    pub documentation: Option<String>,
}
