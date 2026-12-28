//! `StimulusIdentifierRewriter`: prefixes the identifiers of the installed
//! Stimulus controllers in the copied files.
//!
//! Upstream: symfony/ux-toolkit src/Installer/StimulusIdentifierRewriter.php

use std::fs;

use crate::component::StimulusController;
use crate::exception::{Error, Result};
use crate::installer::InstallationDirectories;
use crate::kit::Kit;
use crate::recipe::recipe::join;
use crate::regex;

/// `final class StimulusIdentifierRewriter`.
///
/// It prefixes the references to the Stimulus controllers of a kit, once they are installed in a
/// sub-directory of the controllers root (e.g. `data-controller="dialog"`
/// becomes `data-controller="ui--dialog"`).
///
/// Only the places where Stimulus reads an identifier are rewritten:
/// `data-controller` values, the controllers and dispatched events of
/// `data-action` descriptors, `data-<identifier>-*` attribute names, the
/// `stimulus_*()` Twig functions and
/// `getControllerForElementAndIdentifier()`. Events created with
/// `new CustomEvent()` are left untouched, as they do not depend on the
/// identifier of their controller.
#[derive(Debug, Clone, Default)]
pub struct StimulusIdentifierRewriter {
    identifiers: Vec<(String, Vec<String>)>,
    prefix: String,
    identifiers_pattern: String,
}

impl StimulusIdentifierRewriter {
    /// `new StimulusIdentifierRewriter($identifiers, $prefix)`: the
    /// identifiers of the controllers to prefix, each with the events its
    /// controller dispatches.
    pub fn new(identifiers: Vec<(String, Vec<String>)>, prefix: impl Into<String>) -> Self {
        let identifiers_pattern = identifiers
            .iter()
            .map(|(identifier, _)| regex::quote(identifier))
            .collect::<Vec<_>>()
            .join("|");
        Self {
            identifiers,
            prefix: prefix.into(),
            identifiers_pattern,
        }
    }

    /// `forKit($kit, $prefix)`: prefixes the controllers that the recipes of
    /// the kit install through the `%CONTROLLERS_DIR%` placeholder.
    ///
    /// # Errors
    ///
    /// The errors of [`Recipe::get_files`](crate::recipe::Recipe::get_files),
    /// or a `\RuntimeException` for a controller that cannot be read.
    pub fn for_kit(kit: &Kit, prefix: &str) -> Result<Self> {
        if prefix.is_empty() {
            return Ok(Self::default());
        }

        let mut identifiers: Vec<(String, Vec<String>)> = Vec::new();
        for recipe in kit.get_recipes(None) {
            for file in recipe.get_files()? {
                let destination = &file.destination_relative_path_name;
                if !destination
                    .strip_prefix(InstallationDirectories::CONTROLLERS_DIR_PLACEHOLDER)
                    .is_some_and(|path| path.starts_with('/'))
                    || !StimulusController::is_filename(destination)
                {
                    continue;
                }

                let path = join(&[&recipe.absolute_path, &file.source_relative_path_name])?;
                let contents = fs::read(&path).map_err(|e| Error::runtime(e.to_string()))?;
                // "this.dispatch('select'", whose event is then sent as "<identifier>:select"
                let events = regex::all(
                    "/\\bthis\\.dispatch\\(\\s*(['\"])([\\w:-]+)\\1/",
                    &String::from_utf8_lossy(&contents),
                )
                .iter()
                .map(|found| found.get(2).to_owned())
                .collect();

                let identifier = StimulusController::identifier(destination);
                if let Some(known) = identifiers.iter_mut().find(|(name, _)| *name == identifier) {
                    known.1 = events;
                } else {
                    identifiers.push((identifier, events));
                }
            }
        }

        Ok(Self::new(identifiers, prefix))
    }

    /// `rewrite($contents)`.
    pub fn rewrite(&self, contents: &str) -> String {
        if self.prefix.is_empty() || self.identifiers.is_empty() {
            return contents.to_owned();
        }

        // "data-dialog-target" and "data-dialog-<name>-value|class|param", but not "data-dialog="modal""
        let contents = regex::replace_callback(
            &format!(
                "/(?<![\\w-])data-({})-(?=target(?![\\w-])|[a-z0-9-]+?-(?:value|class|param)(?![\\w-]))/",
                self.identifiers_pattern
            ),
            contents,
            |found| format!("data-{}{}-", self.prefix, found.get(1)),
        );

        // data-controller="dialog live", 'data-controller': 'dialog', [data-controller~="dialog"], setAttribute('data-controller', 'dialog')
        let contents = regex::replace_callback(
            "/(data-controller['\"]?\\s*(?:~=|=|:|,)\\s*)(['\"])(.*?)\\2/s",
            &contents,
            |found| quoted(found, &self.rewrite_controllers(found.get(3))),
        );

        // data-action="click->dialog#open", 'data-action': 'click->dialog#open', setAttribute('data-action', 'click->dialog#open')
        let contents = regex::replace_callback(
            "/(data-action['\"]?\\s*(?:=|:|,)\\s*)(['\"])(.*?)\\2/s",
            &contents,
            |found| quoted(found, &self.rewrite_actions(found.get(3))),
        );

        let contents = self.rewrite_expressions(contents);

        // stimulus_controller('dialog', stimulus_action('dialog', stimulus_target('dialog' and getControllerForElementAndIdentifier(element, 'dialog'
        regex::replace_callback(
            "/(\\bstimulus_(?:controller|action|target)\\(\\s*|\\bgetControllerForElementAndIdentifier\\([^,()]*,\\s*)(['\"])([\\w-]+)\\2/",
            &contents,
            |found| quoted(found, &self.prefix_identifier(found.get(3))),
        )
    }

    /// Rewrites the strings of the Twig expressions given to
    /// `data-controller` and `data-action` in a hash, e.g.
    /// `['click->dialog#open']|join(' ')`, `interactive ? 'dialog' : false`
    /// or `('click->dialog#' ~ method)`.
    fn rewrite_expressions(&self, mut contents: String) -> String {
        let matches = regex::all(
            "/(['\"])data-(controller|action)\\1\\s*:\\s*(?!['\"\\s])/",
            &contents,
        );

        for found in matches.iter().rev() {
            let start = found.start() + found.get(0).len();
            let end = find_expression_end(contents.as_bytes(), start);
            let is_controller = found.get(2) == "controller";

            let expression = regex::replace_callback(
                "/(['\"])((?:\\\\.|(?!\\1).)*)\\1/s",
                contents.get(start..end).unwrap_or_default(),
                |string| {
                    let quote = string.get(1);
                    let value = if is_controller {
                        self.rewrite_controllers(string.get(2))
                    } else {
                        self.rewrite_actions(string.get(2))
                    };
                    format!("{quote}{value}{quote}")
                },
            );
            contents.replace_range(start..end, &expression);
        }

        contents
    }

    fn rewrite_controllers(&self, controllers: &str) -> String {
        // each identifier of "dialog live", separated by whitespace
        regex::replace_callback("/(?<=^|\\s)[\\w-]+(?=\\s|$)/", controllers, |found| {
            self.prefix_identifier(found.get(0))
        })
    }

    /// Rewrites descriptors shaped like `[<event>->]<identifier>#<method>`,
    /// where the event of a controller dispatching it with
    /// `this.dispatch()` is prefixed by its identifier.
    fn rewrite_actions(&self, actions: &str) -> String {
        // "keydown.esc@window->dialog#close" and "dialog#close": the optional event, then the identifier before "#"
        regex::replace_callback(
            "/(?<=^|\\s)(?:([^\\s>]+?)->)?([\\w-]+)(?=#)/",
            actions,
            |found| {
                let identifier = self.prefix_identifier(found.get(2));
                match found.get(1) {
                    "" => identifier,
                    event => format!("{}->{identifier}", self.rewrite_event(event)),
                }
            },
        )
    }

    fn rewrite_event(&self, event: &str) -> String {
        // "calendar:select", optionally followed by a key filter or a global target, e.g. "calendar:select@window"
        let is_dispatched =
            regex::first("/^([\\w-]+):([\\w-]+)(.*)$/s", event).is_some_and(|found| {
                self.identifiers.iter().any(|(identifier, events)| {
                    identifier == found.get(1) && events.iter().any(|name| name == found.get(2))
                })
            });
        if is_dispatched {
            format!("{}{event}", self.prefix)
        } else {
            event.to_owned()
        }
    }

    fn prefix_identifier(&self, identifier: &str) -> String {
        if self
            .identifiers
            .iter()
            .any(|(known, _)| known == identifier)
        {
            format!("{}{identifier}", self.prefix)
        } else {
            identifier.to_owned()
        }
    }
}

/// `$matches[1].$matches[2].$value.$matches[2]`.
fn quoted(found: &regex::Captures, value: &str) -> String {
    format!("{}{}{value}{}", found.get(1), found.get(2), found.get(2))
}

/// The end of the expression starting at the offset, which ends with the
/// entry of its hash.
fn find_expression_end(contents: &[u8], offset: usize) -> usize {
    let mut depth = 0_usize;
    let mut i = offset;
    while let Some(&char) = contents.get(i) {
        match char {
            b'\'' | b'"' => {
                i += 1;
                while contents.get(i).is_some_and(|c| *c != char) {
                    if contents[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                let Some(outer) = depth.checked_sub(1) else {
                    break;
                };
                depth = outer;
            }
            b',' if depth == 0 => break,
            _ => {}
        }
        i += 1;
    }

    i.min(contents.len())
}
