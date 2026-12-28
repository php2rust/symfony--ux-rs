//! The `Symfony\UX\Translator\MessageParameters` namespace: what
//! parameters a message takes, and their TypeScript type.
//!
//! Upstream: none

pub mod extractor;
pub mod printer;

use php_value::Key;

/// A parameter of a message: `['type' => 'number']`, `['type' =>
/// 'string', 'values' => [...]]` or `['type' => 'date']`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parameter {
    /// `['type' => 'number']`.
    Number,
    /// `['type' => 'string']`, with `'values'` (the keys of a select
    /// argument's options) when there are some.
    String {
        /// `'values'`, or `None` when the array has no such key.
        values: Option<Vec<Key>>,
    },
    /// `['type' => 'date']`.
    Date,
}

/// The parameters array that an extractor returns: the names (PHP array
/// keys, so a numeric name is an int) in the order PHP keeps them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parameters(Vec<(Key, Parameter)>);

impl Parameters {
    /// `[]`.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// `$parameters[$name] = $parameter`: a name that is there already
    /// keeps its place.
    pub fn set(&mut self, name: Key, parameter: Parameter) {
        if let Some(entry) = self.0.iter_mut().find(|(key, _)| *key == name) {
            entry.1 = parameter;
        } else {
            self.0.push((name, parameter));
        }
    }

    /// `$parameters[$name] ??= $parameter`.
    pub fn set_default(&mut self, name: Key, parameter: Parameter) {
        if !self.0.iter().any(|(key, _)| *key == name) {
            self.0.push((name, parameter));
        }
    }

    /// `[] === $parameters`.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The names and parameters, in order.
    pub fn iter(&self) -> impl Iterator<Item = &(Key, Parameter)> {
        self.0.iter()
    }
}

impl FromIterator<(Key, Parameter)> for Parameters {
    fn from_iter<I: IntoIterator<Item = (Key, Parameter)>>(iter: I) -> Self {
        let mut parameters = Self::new();
        for (name, parameter) in iter {
            parameters.set(name, parameter);
        }
        parameters
    }
}
