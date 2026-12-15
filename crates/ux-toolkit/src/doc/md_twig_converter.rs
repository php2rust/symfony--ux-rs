//! `MdTwigConverter`: turns a recipe's `.md.twig` documentation into the
//! README.md body with `::: example` directives.
//!
//! Upstream: symfony/ux-toolkit src/Doc/MdTwigConverter.php

use php_value::Value;
use php_value::json::encode;

use crate::regex;

/// `final class MdTwigConverter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MdTwigConverter;

impl MdTwigConverter {
    /// `convert($mdTwig, $name, $description)`.
    pub fn convert(md_twig: &str, name: &str, description: &str) -> String {
        let mut blocks: Vec<(String, String)> = Vec::new();
        for captures in regex::all(
            r"/\{%\s*block\s+(?<name>\w+)\s*%\}(?<content>.*?)\{%\s*endblock\b[^%]*%\}/s",
            md_twig,
        ) {
            let content = convert_helpers(php_trim(captures.name("content")));
            let block_name = captures.name("name").to_owned();
            if let Some(block) = blocks.iter_mut().find(|(n, _)| *n == block_name) {
                block.1 = content;
            } else {
                blocks.push((block_name, content));
            }
        }
        let block = |name: &str| {
            blocks
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, content)| content.as_str())
        };

        let mut parts = vec![
            format!("# {name}"),
            php_trim(description).to_owned(),
            block("demo").unwrap_or("::: example Demo").to_owned(),
            "## Installation\n\n::: installation".to_owned(),
        ];
        if let Some(usage) = block("usage") {
            parts.push(format!("## Usage\n\n{usage}"));
        }
        if let Some(accessibility) = block("accessibility") {
            parts.push(format!("## Accessibility\n\n{accessibility}"));
        }
        if let Some(examples) = block("examples") {
            parts.push(format!("## Examples\n\n{examples}"));
        }
        parts.push("## API Reference\n\n::: api-reference".to_owned());

        parts.join("\n\n") + "\n"
    }
}

/// `trim($s)` with PHP's default characters.
fn php_trim(s: &str) -> &str {
    s.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

fn convert_helpers(content: &str) -> String {
    let content = regex::replace_callback(
        r#"/\{\{\s*toolkit_code_example\([^,]+,\s*[^,]+,\s*(['"])(?<name>[^'"]*)\1\s*(?:,\s*(?<options>\{[^}]*\}))?\s*\)\s*\}\}/"#,
        content,
        |m| {
            format!(
                "::: example {}{}",
                m.name("name"),
                options(m.name("options"))
            )
        },
    );

    let content = regex::replace_callback(
        r"/\{\{\s*toolkit_code_demo\([^)]*?(?:,\s*(?<options>\{[^}]*\}))?\s*\)\s*\}\}/",
        &content,
        |m| format!("::: example Demo{}", options(m.name("options"))),
    );

    regex::replace(
        r"/\{\{\s*toolkit_code_usage\([^)]*\)\s*\}\}/",
        "::: example Usage",
        &content,
    )
}

/// `json_encode($value)`.
fn json(value: &str) -> String {
    encode(&Value::from(value), 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

fn options(twig_map: &str) -> String {
    let inner = twig_map.trim_matches(['{', '}', ' ', '\t']);
    if inner.is_empty() {
        return String::new();
    }

    let mut pairs = Vec::new();
    for pair in regex::split(r"/\s*,\s*/", inner, 0) {
        let Some(matches) = regex::first(r"/^(?<key>\w+)\s*:\s*(?<value>.+)$/", php_trim(&pair))
        else {
            continue;
        };

        let mut value = php_trim(matches.name("value")).to_owned();
        if let Some(string_value) = regex::first(r#"/^(['"])(.*)\1$/s"#, &value) {
            value = json(string_value.get(2));
        }

        pairs.push(format!("{}: {value}", json(matches.name("key"))));
    }

    if pairs.is_empty() {
        String::new()
    } else {
        format!(" {{{}}}", pairs.join(", "))
    }
}
