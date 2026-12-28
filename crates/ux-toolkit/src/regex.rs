//! `preg_match()`, `preg_match_all()`, `preg_replace()` and `preg_split()`
//! over [`php_pcre::Pcre`], with named groups, for the patterns of the
//! Toolkit (all of them valid: a pattern that does not compile matches
//! nothing).
//!
//! Upstream: none

use php_pcre::{Pcre, preg_quote};

/// The groups of one match.
#[derive(Debug, Clone)]
pub struct Captures {
    start: usize,
    groups: Vec<Option<String>>,
    names: Vec<Option<Vec<u8>>>,
}

impl Captures {
    /// The byte offset of the whole match (`PREG_OFFSET_CAPTURE`).
    pub const fn start(&self) -> usize {
        self.start
    }

    /// `$matches[$i]`; `""` for a group that did not take part.
    pub fn get(&self, i: usize) -> &str {
        self.groups.get(i).and_then(Option::as_deref).unwrap_or("")
    }

    /// `$matches[$name]`; `""` for a group that did not take part.
    pub fn name(&self, name: &str) -> &str {
        self.names
            .iter()
            .position(|n| n.as_deref() == Some(name.as_bytes()))
            .map_or("", |i| self.get(i))
    }
}

fn compile(pattern: &str) -> Option<Pcre> {
    Pcre::new(pattern.as_bytes()).ok()
}

fn captures_at(re: &Pcre, subject: &str, offset: usize) -> Option<(Captures, usize, usize)> {
    let groups = re.captures_from(subject.as_bytes(), offset).ok()??;
    let (start, end) = (*groups.first()?)?;
    let names = re
        .group_names()
        .into_iter()
        .map(|n| n.map(<[u8]>::to_vec))
        .collect();
    let groups = groups
        .iter()
        .map(|g| g.and_then(|(s, e)| subject.get(s..e)).map(str::to_owned))
        .collect();
    Some((
        Captures {
            start,
            groups,
            names,
        },
        start,
        end,
    ))
}

/// `preg_match($pattern, $subject, $matches)`.
pub fn first(pattern: &str, subject: &str) -> Option<Captures> {
    let re = compile(pattern)?;
    captures_at(&re, subject, 0).map(|(captures, _, _)| captures)
}

/// `preg_match($pattern, $subject) === 1`.
pub fn is_match(pattern: &str, subject: &str) -> bool {
    first(pattern, subject).is_some()
}

/// `preg_match_all($pattern, $subject, $matches, PREG_SET_ORDER)`.
pub fn all(pattern: &str, subject: &str) -> Vec<Captures> {
    let Some(re) = compile(pattern) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut offset = 0;
    while offset <= subject.len() {
        let Some((captures, start, end)) = captures_at(&re, subject, offset) else {
            break;
        };
        out.push(captures);
        offset = if end == start {
            next_char(subject, end)
        } else {
            end
        };
    }
    out
}

/// The byte offset of the character after the one at `at`.
fn next_char(subject: &str, at: usize) -> usize {
    subject
        .get(at..)
        .and_then(|rest| rest.chars().next())
        .map_or(at + 1, |c| at + c.len_utf8())
}

/// `preg_replace_callback($pattern, $callback, $subject)`.
pub fn replace_callback(
    pattern: &str,
    subject: &str,
    mut callback: impl FnMut(&Captures) -> String,
) -> String {
    let Some(re) = compile(pattern) else {
        return subject.to_owned();
    };
    let mut out = String::new();
    let mut last = 0;
    let mut offset = 0;
    while offset <= subject.len() {
        let Some((captures, start, end)) = captures_at(&re, subject, offset) else {
            break;
        };
        out.push_str(subject.get(last..start).unwrap_or_default());
        out.push_str(&callback(&captures));
        last = end;
        offset = if end == start {
            next_char(subject, end)
        } else {
            end
        };
    }
    out.push_str(subject.get(last..).unwrap_or_default());
    out
}

/// `preg_quote($text, '/')`.
pub fn quote(text: &str) -> String {
    String::from_utf8_lossy(&preg_quote(text.as_bytes(), Some(b'/'))).into_owned()
}

/// `preg_replace($pattern, $replacement, $subject)`.
pub fn replace(pattern: &str, replacement: &str, subject: &str) -> String {
    compile(pattern)
        .and_then(|re| re.replace(subject.as_bytes(), replacement.as_bytes()).ok())
        .map_or_else(
            || subject.to_owned(),
            |out| String::from_utf8_lossy(&out).into_owned(),
        )
}

/// `preg_split($pattern, $subject, $limit)` (`$limit` 0 or -1 for no
/// limit).
pub fn split(pattern: &str, subject: &str, limit: usize) -> Vec<String> {
    let Some(re) = compile(pattern) else {
        return vec![subject.to_owned()];
    };
    let mut out = Vec::new();
    let mut last = 0;
    let mut offset = 0;
    while offset <= subject.len() && (limit == 0 || out.len() + 1 < limit) {
        let Some((_, start, end)) = captures_at(&re, subject, offset) else {
            break;
        };
        if end == start {
            // An empty match at the place a piece starts splits nothing.
            if start == last {
                offset = next_char(subject, start);
                continue;
            }
        }
        out.push(subject.get(last..start).unwrap_or_default().to_owned());
        last = end;
        offset = if end == start {
            next_char(subject, end)
        } else {
            end
        };
    }
    out.push(subject.get(last..).unwrap_or_default().to_owned());
    out
}
