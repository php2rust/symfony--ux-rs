//! Port of `Symfony\UX\Turbo\Broadcaster\TwigBroadcaster`: renders the
//! entity's Turbo Stream template block of the action, then gives the
//! options to the broadcaster it decorates.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-turbo src/Broadcaster/TwigBroadcaster.php

#![expect(
    clippy::disallowed_types,
    reason = "the environment and the decorated broadcaster are shared"
)]

use std::fmt;
use std::rc::Rc;

use php_value::{Key, PhpArray, PhpString, Value};
use twig::Environment;

use super::broadcaster_interface::BroadcasterInterface;
use super::id_accessor::IdAccessor;
pub use crate::classes::TWIG_BROADCASTER as CLASS;
use crate::doctrine::class_util::get_entity_class;
use crate::error::{Error, Result};

/// `final class TwigBroadcaster implements BroadcasterInterface`.
pub struct TwigBroadcaster {
    broadcaster: Rc<dyn BroadcasterInterface>,
    twig: Rc<Environment>,
    template_prefixes: PhpArray,
    id_accessor: IdAccessor,
}

impl fmt::Debug for TwigBroadcaster {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwigBroadcaster")
            .field("broadcaster", &self.broadcaster)
            .field("template_prefixes", &self.template_prefixes)
            .finish_non_exhaustive()
    }
}

/// A Twig error as the exception it is.
pub(crate) fn twig_exception(error: &twig::Error) -> Error {
    Error::new(
        error.class().to_owned(),
        String::from_utf8_lossy(error.message()).into_owned(),
    )
}

/// `(array) $value`.
fn to_list(value: &Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(array) => array.values().cloned().collect(),
        other => vec![other.clone()],
    }
}

/// `implode('-', $values)`.
pub(crate) fn implode(values: &[Value]) -> String {
    values
        .iter()
        .map(|v| {
            v.to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        })
        .collect::<Vec<_>>()
        .join("-")
}

impl TwigBroadcaster {
    /// `new TwigBroadcaster($broadcaster, $twig, $templatePrefixes,
    /// $idAccessor)`: a new `IdAccessor` when none is given.
    #[must_use]
    pub fn new(
        broadcaster: Rc<dyn BroadcasterInterface>,
        twig: Rc<Environment>,
        template_prefixes: PhpArray,
        id_accessor: Option<IdAccessor>,
    ) -> Self {
        Self {
            broadcaster,
            twig,
            template_prefixes,
            id_accessor: id_accessor.unwrap_or_default(),
        }
    }
}

impl BroadcasterInterface for TwigBroadcaster {
    fn broadcast(&self, entity: &Value, action: &str, options: &PhpArray) -> Result<()> {
        let mut options = options.clone();
        let has_id = options
            .get(&Key::from("id"))
            .is_some_and(|id| !id.is_null());
        if !has_id && let Some(id) = self.id_accessor.get_entity_id(entity)? {
            options.insert("id", Value::Array(id));
        }

        let class = get_entity_class(entity);
        let template = options
            .get(&Key::from("template"))
            .filter(|t| !t.is_null())
            .map(|template| {
                template
                    .to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
            });
        let template = template.unwrap_or_else(|| {
            let mut template = class;
            for (namespace, prefix) in self.template_prefixes.iter() {
                let namespace = namespace
                    .to_value()
                    .to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                if template.starts_with(&namespace) {
                    let prefix = prefix
                        .to_php_string()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                    template = format!("{prefix}{}", &template[namespace.len()..]);
                    break;
                }
            }
            format!("{}.stream.html.twig", template.replace('\\', "/"))
        });

        let id = options.get(&Key::from("id")).cloned().unwrap_or_default();
        let mut context = PhpArray::new();
        context.insert("entity", entity.clone());
        context.insert("action", Value::from(action));
        context.insert("id", Value::from(implode(&to_list(&id))));
        // `[...] + $options`: the options do not replace these keys.
        for (key, value) in options.iter() {
            if !context.contains_key(key) {
                context.insert(key.clone(), value.clone());
            }
        }

        let rendered = self
            .twig
            .load(template.as_bytes())
            .and_then(|wrapper| wrapper.render_block(&self.twig, action.as_bytes(), context))
            .map_err(|e| twig_exception(&e))?;
        options.insert("rendered_action", Value::String(PhpString::from(rendered)));

        self.broadcaster.broadcast(entity, action, &options)
    }
}
