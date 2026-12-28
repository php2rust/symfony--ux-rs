//! `DiffHighlighter`: console-formatted lines of a unified diff, with the
//! changed part of each modified line in reverse video.
//!
//! Upstream: symfony/ux-toolkit src/Installer/DiffHighlighter.php

use symfony_console::formatter::output_formatter::OutputFormatter;

use crate::assert::show_control_characters;

/// `CONTROL_CHARACTERS`: a tabulation and the carriage return of a line
/// end stay as they are.
const CONTROL_CHARACTERS: &str = "/[\\x00-\\x08\\x0B\\x0C\\x0E-\\x1F\\x7F]|\\r(?!$)|\\xC2[\\x80-\\x9F]|\\xD8\\x9C|\\xE2\\x80[\\x8E\\x8F\\xAA-\\xAE]|\\xE2\\x81[\\xA6-\\xA9]/";

/// `final class DiffHighlighter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DiffHighlighter;

impl DiffHighlighter {
    /// `highlight($diff)`.
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn highlight(self, diff: &str) -> Vec<String> {
        let mut lines = Vec::new();
        let mut removed_lines: Vec<String> = Vec::new();
        let mut added_lines: Vec<String> = Vec::new();
        let mut in_hunks = false;

        for line in diff.trim_end_matches('\n').split('\n') {
            in_hunks = in_hunks || line.starts_with("@@ ");
            if !in_hunks {
                if line.starts_with("Binary files ") {
                    lines.push("<fg=yellow>Binary files differ</>".to_owned());
                }
                continue;
            }

            let line = show_control_characters(CONTROL_CHARACTERS, line);
            if let Some(removed) = line.strip_prefix('-') {
                removed_lines.push(removed.to_owned());
                continue;
            }
            if let Some(added) = line.strip_prefix('+') {
                added_lines.push(added.to_owned());
                continue;
            }
            lines.extend(highlight_block(&removed_lines, &added_lines));
            removed_lines.clear();
            added_lines.clear();
            let escaped_line = OutputFormatter::escape(&line);
            lines.push(if line.starts_with("@@ ") {
                format!("<fg=cyan>{escaped_line}</>")
            } else {
                escaped_line
            });
        }
        lines.extend(highlight_block(&removed_lines, &added_lines));

        lines
    }
}

fn highlight_block(removed_lines: &[String], added_lines: &[String]) -> Vec<String> {
    let comparable = removed_lines.len() == added_lines.len();
    let mut lines = Vec::new();
    for (i, removed_line) in removed_lines.iter().enumerate() {
        let other = comparable.then(|| added_lines[i].as_str());
        lines.push(highlight_line('-', "red", removed_line, other));
    }
    for (i, added_line) in added_lines.iter().enumerate() {
        let other = comparable.then(|| removed_lines[i].as_str());
        lines.push(highlight_line('+', "green", added_line, other));
    }
    lines
}

fn highlight_line(sign: char, color: &str, line: &str, other_line: Option<&str>) -> String {
    let chars: Vec<char> = line.chars().collect();
    let other_chars: Vec<char> = other_line.unwrap_or_default().chars().collect();

    let mut start_length = 0;
    let max_length = chars.len().min(other_chars.len());
    while start_length < max_length && chars[start_length] == other_chars[start_length] {
        start_length += 1;
    }

    // Count the equal characters at the end, from the last ones back.
    let max_length = max_length - start_length;
    let end_length = chars
        .iter()
        .rev()
        .zip(other_chars.iter().rev())
        .take(max_length)
        .take_while(|(char, other_char)| char == other_char)
        .count();

    let changed_length = chars.len() - start_length - end_length;
    if changed_length == 0 || changed_length == chars.len() {
        return format!(
            "<fg={color}>{}</>",
            OutputFormatter::escape(&format!("{sign}{line}"))
        );
    }

    let start: String = chars[..start_length].iter().collect();
    let changed: String = chars[start_length..start_length + changed_length]
        .iter()
        .collect();
    let end: String = chars[start_length + changed_length..].iter().collect();

    let mut parts = vec![
        format!(
            "<fg={color}>{}</>",
            OutputFormatter::escape(&format!("{sign}{start}"))
        ),
        format!(
            "<fg={color};options=reverse>{}</>",
            OutputFormatter::escape(&changed)
        ),
    ];
    if !end.is_empty() {
        parts.push(format!("<fg={color}>{}</>", OutputFormatter::escape(&end)));
    }
    parts.concat()
}
