//! `ComponentDoc`: the documented props and blocks of a component.
//!
//! Upstream: symfony/ux-toolkit src/Component/ComponentDoc.php

use crate::component::block::Block;
use crate::component::prop::Prop;

/// `final class ComponentDoc`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentDoc {
    /// `$props`.
    pub props: Vec<Prop>,
    /// `$blocks`.
    pub blocks: Vec<Block>,
}
