//! `StimulusControllerSource`: what the source of a Stimulus controller
//! declares (values, targets, classes, outlets) and documents (its
//! docblock tags), read with regular expressions.
//!
//! Upstream: symfony/ux-toolkit src/Component/StimulusControllerSource.php

use crate::component::component_doc_scanner::php_trim;
use crate::regex;

const RE_DOCBLOCK: &str = "#/\\*\\*(?P<body>.*?)\\*/#s";
// The description ends only at the next annotation *line* (\R\h*@), so an `@` mid-sentence isn't a boundary.
const RE_TAG: &str = "/@(?P<tag>value|target|action|css-class|outlet)\\h+(?P<name>[A-Za-z_$][\\w$-]*)(?P<description>(?:(?!\\R\\h*@[a-zA-Z]).)*)/s";
const RE_VALUES: &str = "/static\\s+values\\s*=\\s*\\{(?P<body>(?:[^{}]|\\{[^{}]*\\})*)\\}/s";
const RE_VALUE_ENTRY: &str =
    "/(?P<name>[A-Za-z_$][\\w$]*)\\s*:\\s*(?P<type>\\{[^{}]*\\}|[A-Za-z_$][\\w$]*)/";
const RE_TARGETS: &str = "/static\\s+targets\\s*=\\s*\\[(?P<body>[^\\]]*)\\]/s";
const RE_CLASSES: &str = "/static\\s+classes\\s*=\\s*\\[(?P<body>[^\\]]*)\\]/s";
const RE_OUTLETS: &str = "/static\\s+outlets\\s*=\\s*\\[(?P<body>[^\\]]*)\\]/s";
const RE_STRING: &str = "/['\"](?P<value>[^'\"]+)['\"]/";

/// Names to descriptions, in the order PHP's array keeps them.
pub type Described = Vec<(String, String)>;

/// What [`StimulusControllerSource::tags`] returns: one map per tag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StimulusTags {
    /// `@value` tags.
    pub value: Described,
    /// `@target` tags.
    pub target: Described,
    /// `@action` tags.
    pub action: Described,
    /// `@css-class` tags.
    pub class: Described,
    /// `@outlet` tags.
    pub outlet: Described,
}

impl StimulusTags {
    /// No tag at all.
    pub const fn is_empty(&self) -> bool {
        self.value.is_empty()
            && self.target.is_empty()
            && self.action.is_empty()
            && self.class.is_empty()
            && self.outlet.is_empty()
    }
}

/// `$tags[$name] ?? ''`.
pub fn described<'a>(tags: &'a Described, name: &str) -> &'a str {
    tags.iter()
        .find(|(n, _)| n == name)
        .map_or("", |(_, d)| d.as_str())
}

/// `$map[$key] = $value` on an ordered map.
fn set(map: &mut Described, key: &str, value: String) {
    if let Some(entry) = map.iter_mut().find(|(k, _)| k == key) {
        entry.1 = value;
    } else {
        map.push((key.to_owned(), value));
    }
}

/// One entry of `static values = {...}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueEntry {
    /// `name`.
    pub name: String,
    /// `type`.
    pub r#type: String,
    /// `default`.
    pub default: Option<String>,
}

/// `final class StimulusControllerSource`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StimulusControllerSource {
    source: String,
}

impl StimulusControllerSource {
    /// `new StimulusControllerSource($source)`.
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
        }
    }

    /// `tags()`.
    pub fn tags(&self) -> StimulusTags {
        let mut tags = StimulusTags::default();

        // Parse each docblock independently so a tag's description is bounded by its own block and
        // cannot swallow trailing prose from an unrelated method docblock elsewhere in the file.
        for block in regex::all(RE_DOCBLOCK, &self.source) {
            let body = regex::replace("/^\\h*\\*\\h?/m", "", block.name("body"));
            for tag in regex::all(RE_TAG, &body) {
                // The docblock tag is `@css-class` (avoiding a clash with JSDoc's `@class`); internally it maps to the `class` group.
                let map = match tag.name("tag") {
                    "value" => &mut tags.value,
                    "target" => &mut tags.target,
                    "action" => &mut tags.action,
                    "css-class" => &mut tags.class,
                    _ => &mut tags.outlet,
                };
                let description =
                    php_trim(&regex::replace("/\\s+/", " ", tag.name("description"))).to_owned();
                set(map, tag.name("name"), description);
            }
        }

        tags
    }

    /// `values()`.
    pub fn values(&self) -> Vec<ValueEntry> {
        let Some(matches) = regex::first(RE_VALUES, &self.source) else {
            return Vec::new();
        };
        regex::all(RE_VALUE_ENTRY, matches.name("body"))
            .iter()
            .map(|entry| {
                let (r#type, default) = Self::normalize_value_type(entry.name("type"));
                ValueEntry {
                    name: entry.name("name").to_owned(),
                    r#type,
                    default,
                }
            })
            .collect()
    }

    /// `targets()`.
    pub fn targets(&self) -> Vec<String> {
        self.strings(RE_TARGETS)
    }

    /// `classes()`.
    pub fn classes(&self) -> Vec<String> {
        self.strings(RE_CLASSES)
    }

    /// `outlets()`.
    pub fn outlets(&self) -> Vec<String> {
        self.strings(RE_OUTLETS)
    }

    fn strings(&self, pattern: &str) -> Vec<String> {
        let Some(matches) = regex::first(pattern, &self.source) else {
            return Vec::new();
        };
        regex::all(RE_STRING, matches.name("body"))
            .iter()
            .map(|string| string.name("value").to_owned())
            .collect()
    }

    /// `normalizeValueType()`: the type and default of `{type: X,
    /// default: Y}`, or a bare type.
    fn normalize_value_type(r#type: &str) -> (String, Option<String>) {
        if !r#type.starts_with('{') {
            return (r#type.to_owned(), None);
        }

        let resolved = regex::first("/type\\s*:\\s*(?P<type>[A-Za-z_$][\\w$]*)/", r#type)
            .map_or_else(|| "mixed".to_owned(), |m| m.name("type").to_owned());
        let default = regex::first("/default\\s*:\\s*(?P<default>[^,}]+)/", r#type)
            .map(|m| php_trim(m.name("default")).to_owned());

        (resolved, default)
    }
}
