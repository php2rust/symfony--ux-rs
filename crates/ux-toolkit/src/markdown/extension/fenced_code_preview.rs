//! `FencedCodePreviewExtension`: a fenced code block whose info string
//! opts into a preview (`twig {"preview": true}`) becomes "Preview" and
//! "Code" tabs.
//!
//! Upstream: symfony/ux-toolkit src/Markdown/Extension/FencedCodePreview/FencedCodePreviewExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "league/commonmark keeps its listeners as Rc"
)]

use std::rc::Rc;

use league_commonmark::environment::{Environment, ExtensionInterface};
use league_commonmark::event::{DOCUMENT_PARSED_EVENT, DocumentParsedEvent, EventInterface};
use league_commonmark::exception::Result;
use league_commonmark::extension::common_mark::node::block::FencedCode;
use php_value::json::decode_assoc;
use php_value::{Key, Value};

use crate::markdown::{CodeOptions, PreviewTabsBuilder};
use crate::regex;

/// `final class FencedCodePreviewExtension implements ExtensionInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct FencedCodePreviewExtension;

impl FencedCodePreviewExtension {
    /// `new FencedCodePreviewExtension()`.
    pub const fn new() -> Self {
        // Assert::commonMarkAvailable(): league/commonmark is linked in.
        Self
    }

    /// `onDocumentParsed($event)`.
    ///
    /// # Errors
    ///
    /// When a node cannot be replaced (never for parsed nodes).
    pub fn on_document_parsed(event: &DocumentParsedEvent) -> Result<()> {
        // Collect first, then mutate: replacing nodes while iterating the document is unsafe.
        let mut previews = Vec::new();
        for node in event.get_document().iterator(0) {
            let info = node.downcast::<FencedCode>().map(|code| code.info.clone());
            if let Some(info) = info
                && let Some(parsed) = parse_preview_info(info.as_deref())
            {
                previews.push((node, parsed));
            }
        }

        for (node, (language, options)) in previews {
            let literal = node.literal().unwrap_or_default();
            node.replace_with(&PreviewTabsBuilder::build(&literal, &options, &language)?)?;
        }

        Ok(())
    }
}

impl ExtensionInterface for FencedCodePreviewExtension {
    fn register(&self, environment: &Environment) -> Result<()> {
        environment.add_event_listener(
            DOCUMENT_PARSED_EVENT,
            Rc::new(|event: &mut dyn EventInterface| {
                event
                    .downcast_mut::<DocumentParsedEvent>()
                    .map_or(Ok(()), |event| Self::on_document_parsed(event))
            }),
            0,
        )?;
        Ok(())
    }
}

/// `parsePreviewInfo($info)`: `[language, options]` when the info string
/// opts into a preview.
fn parse_preview_info(info: Option<&str>) -> Option<(String, CodeOptions)> {
    let info = info.filter(|info| !info.is_empty())?;

    let matches = regex::first(r"/^(?<language>\S+)\s+(?<json>\{.*\})$/s", info)?;

    // The preview opt-in is a routing trigger, not a CodeOptions field: only `"preview": true` blocks
    // become tabs; every other JSON info string (e.g. a `filename`) stays a plain fenced block.
    let Ok(Value::Array(decoded)) = decode_assoc(matches.name("json").as_bytes(), 512, false)
    else {
        return None;
    };
    if !matches!(decoded.get(&Key::from("preview")), Some(Value::Bool(true))) {
        return None;
    }

    Some((
        matches.name("language").to_owned(),
        CodeOptions::from_decoded(&decoded),
    ))
}
