//! The `preg_*` calls of the package, on valid UTF-8 text and on patterns
//! the package writes.
//!
//! Upstream: none

use std::convert::Infallible;

use php_pcre::Pcre;

/// `preg_match($pattern, $subject)` as a condition.
pub fn is_match(pattern: &str, subject: &str) -> bool {
    Pcre::new(pattern.as_bytes())
        .ok()
        .and_then(|pcre| pcre.is_match(subject.as_bytes()).ok())
        .unwrap_or(false)
}

/// `preg_match($pattern, $subject, $matches)`: the groups, `""` for a group
/// that did not take part.
pub fn captures<'a>(pattern: &str, subject: &'a str) -> Option<Vec<&'a str>> {
    let groups = Pcre::new(pattern.as_bytes())
        .ok()?
        .captures_from(subject.as_bytes(), 0)
        .ok()??;
    Some(
        groups
            .iter()
            .map(|group| {
                group
                    .and_then(|(start, end)| subject.get(start..end))
                    .unwrap_or_default()
            })
            .collect(),
    )
}

/// `preg_replace($pattern, $replacement, $subject)`, for a replacement
/// without references.
pub fn replace(pattern: &str, replacement: &str, subject: &str) -> String {
    replace_callback(pattern, subject, |_| replacement.to_owned())
}

/// `preg_replace_callback($pattern, $callback, $subject)`.
pub fn replace_callback(
    pattern: &str,
    subject: &str,
    mut callback: impl FnMut(&[&str]) -> String,
) -> String {
    let replaced: Result<String, Infallible> =
        try_replace_callback(pattern, subject, |groups| Ok(callback(groups)));
    match replaced {
        Ok(replaced) => replaced,
    }
}

/// `preg_replace_callback($pattern, $callback, $subject)`, for a callback
/// that may throw.
pub fn try_replace_callback<E>(
    pattern: &str,
    subject: &str,
    mut callback: impl FnMut(&[&str]) -> Result<String, E>,
) -> Result<String, E> {
    let matches = Pcre::new(pattern.as_bytes())
        .ok()
        .and_then(|pcre| pcre.captures_all(subject.as_bytes()).ok())
        .unwrap_or_default();
    let mut replaced = String::with_capacity(subject.len());
    let mut last = 0;
    for groups in matches {
        let Some(Some((start, end))) = groups.first().copied() else {
            continue;
        };
        let texts: Vec<&str> = groups
            .iter()
            .map(|group| {
                group
                    .and_then(|(start, end)| subject.get(start..end))
                    .unwrap_or_default()
            })
            .collect();
        replaced.push_str(subject.get(last..start).unwrap_or_default());
        replaced.push_str(&callback(&texts)?);
        last = end;
    }
    replaced.push_str(subject.get(last..).unwrap_or_default());
    Ok(replaced)
}
