//! `PropsDeclaration`: the props of a `{% props %}` tag, in declaration
//! order.
//!
//! Upstream: symfony/ux-toolkit src/Component/PropsDeclaration.php

use crate::component::declared_prop::DeclaredProp;

/// `final class PropsDeclaration`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropsDeclaration {
    /// `$props`.
    pub props: Vec<DeclaredProp>,
}

impl PropsDeclaration {
    /// `names()`.
    pub fn names(&self) -> Vec<&str> {
        self.props.iter().map(|prop| prop.name.as_str()).collect()
    }

    /// `get($name)`.
    pub fn get(&self, name: &str) -> Option<&DeclaredProp> {
        self.props.iter().find(|prop| prop.name == name)
    }
}
