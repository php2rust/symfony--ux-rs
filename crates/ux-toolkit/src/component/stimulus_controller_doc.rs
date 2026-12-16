//! `StimulusControllerDoc` and its parts: the documented values,
//! targets, CSS classes, outlets and actions of a Stimulus controller.
//!
//! Upstream: symfony/ux-toolkit src/Component/StimulusControllerDoc.php src/Component/StimulusControllerValue.php src/Component/StimulusControllerTarget.php src/Component/StimulusControllerClass.php src/Component/StimulusControllerOutlet.php src/Component/StimulusControllerAction.php

/// `final class StimulusControllerValue`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StimulusControllerValue {
    /// `$name`.
    pub name: String,
    /// `$attribute`.
    pub attribute: String,
    /// `$type`.
    pub r#type: String,
    /// `$default`.
    pub default: Option<String>,
    /// `$description`.
    pub description: String,
}

/// `final class StimulusControllerTarget`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StimulusControllerTarget {
    /// `$name`.
    pub name: String,
    /// `$description`.
    pub description: String,
}

/// `final class StimulusControllerClass`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StimulusControllerClass {
    /// `$name`.
    pub name: String,
    /// `$attribute`.
    pub attribute: String,
    /// `$description`.
    pub description: String,
}

/// `final class StimulusControllerOutlet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StimulusControllerOutlet {
    /// `$name`.
    pub name: String,
    /// `$attribute`.
    pub attribute: String,
    /// `$description`.
    pub description: String,
}

/// `final class StimulusControllerAction`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StimulusControllerAction {
    /// `$name`.
    pub name: String,
    /// `$description`.
    pub description: String,
}

/// `final class StimulusControllerDoc`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StimulusControllerDoc {
    /// `$values`.
    pub values: Vec<StimulusControllerValue>,
    /// `$targets`.
    pub targets: Vec<StimulusControllerTarget>,
    /// `$classes`.
    pub classes: Vec<StimulusControllerClass>,
    /// `$outlets`.
    pub outlets: Vec<StimulusControllerOutlet>,
    /// `$actions`.
    pub actions: Vec<StimulusControllerAction>,
}

impl StimulusControllerDoc {
    /// `isEmpty()`.
    pub const fn is_empty(&self) -> bool {
        self.values.is_empty()
            && self.targets.is_empty()
            && self.classes.is_empty()
            && self.outlets.is_empty()
            && self.actions.is_empty()
    }
}
