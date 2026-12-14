//! Port of `Symfony\UX\Router\JavaScriptRegexConverter`: a route
//! requirement (a PCRE pattern body) as a JavaScript regex body, or
//! `None` when JavaScript cannot match the same strings.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-router src/JavaScriptRegexConverter.php

/// `JavaScriptRegexConverter::class`.
pub const CLASS: &str = "Symfony\\UX\\Router\\JavaScriptRegexConverter";

/// `SUPPORTED_LETTER_ESCAPES`.
const SUPPORTED_LETTER_ESCAPES: &[u8] = b"bBcdDfnrsStwWx";

/// `UNICODE_WORD`.
const UNICODE_WORD: &str = "\\p{L}\\p{N}\\p{Mn}\\p{Pc}";

/// `convert($regex, $utf8)`.
#[must_use]
pub fn convert(regex: &[u8], utf8: bool) -> Option<Vec<u8>> {
    let regex = remove_look_arounds(regex);
    let length = regex.len();
    let mut result = Vec::with_capacity(length);
    let mut quantified = false;
    let mut i = 0;
    while i < length {
        let char = regex[i];
        if b'\\' == char {
            let (escape, len) = read_escape(&regex, i, utf8, false)?;
            result.extend_from_slice(&escape);
            i += len;
            quantified = false;
            continue;
        }

        if b'[' == char {
            let (class, len) = read_character_class(&regex, i, utf8)?;
            result.extend_from_slice(&class);
            i += len;
            quantified = false;
            continue;
        }

        if b'(' == char && Some(&b'?') == regex.get(i + 1) {
            // preg_match('/^(?::|<[A-Za-z])/', substr($regex, $i + 2, 2))
            let next = regex.get(i + 2..).unwrap_or_default();
            let supported = next.first() == Some(&b':')
                || (next.first() == Some(&b'<')
                    && next.get(1).is_some_and(u8::is_ascii_alphabetic));
            if !supported {
                return None;
            }
            result.extend_from_slice(b"(?");
            i += 2;
            quantified = false;
            continue;
        }

        if b'+' == char && quantified {
            quantified = false;
            i += 1;
            continue;
        }

        result.push(char);
        quantified = b"*+?}".contains(&char);
        i += 1;
    }

    Some(result)
}

/// `readEscape($regex, $offset, $utf8, $inClass)`: the converted escape
/// and its length in the source regex.
#[expect(clippy::fn_params_excessive_bools, reason = "upstream's parameters")]
fn read_escape(
    regex: &[u8],
    offset: usize,
    utf8: bool,
    in_class: bool,
) -> Option<(Vec<u8>, usize)> {
    let next = *regex.get(offset + 1)?;

    if !next.is_ascii_alphabetic() {
        return Some((vec![b'\\', next], 2));
    }

    if (b'p' == next || b'P' == next) && utf8 && Some(&b'{') == regex.get(offset + 2) {
        let end = regex
            .get(offset + 3..)?
            .iter()
            .position(|&c| c == b'}')
            .map(|p| p + offset + 3)?;
        return Some((regex[offset..=end].to_vec(), end - offset + 1));
    }

    if (b'x' == next && Some(&b'{') == regex.get(offset + 2))
        || !SUPPORTED_LETTER_ESCAPES.contains(&next)
    {
        return None;
    }

    if !utf8 {
        return Some((vec![b'\\', next], 2));
    }

    // With the "u" modifier, \w and \d match Unicode letters and digits in PCRE, but only ASCII ones in JavaScript
    let converted = match next {
        b'd' => "\\p{Nd}".to_owned(),
        b'D' => "\\P{Nd}".to_owned(),
        b'w' if in_class => UNICODE_WORD.to_owned(),
        b'w' => format!("[{UNICODE_WORD}]"),
        b'W' if in_class => return None,
        b'W' => format!("[^{UNICODE_WORD}]"),
        b'b' if in_class => "\\b".to_owned(),
        b'b' | b'B' => return None,
        _ => return Some((vec![b'\\', next], 2)),
    };
    Some((converted.into_bytes(), 2))
}

/// `readCharacterClass($regex, $offset, $utf8)`: the converted class and
/// its length in the source regex.
fn read_character_class(regex: &[u8], offset: usize, utf8: bool) -> Option<(Vec<u8>, usize)> {
    let length = regex.len();
    let mut converted = vec![b'['];
    let mut i = offset + 1;

    if Some(&b'^') == regex.get(i) {
        converted.push(b'^');
        i += 1;
    }

    // PCRE reads a leading "]" as a literal, JavaScript in unicode mode reads it as the end of an empty class
    if Some(&b']') == regex.get(i) {
        converted.extend_from_slice(b"\\]");
        i += 1;
    }

    while i < length {
        let char = regex[i];
        if b']' == char {
            converted.push(b']');
            return Some((converted, i - offset + 1));
        }

        if b'[' == char && Some(&b':') == regex.get(i + 1) {
            return None;
        }

        if b'\\' == char {
            let (escape, len) = read_escape(regex, i, utf8, true)?;
            converted.extend_from_slice(&escape);
            i += len;
            continue;
        }

        converted.push(char);
        i += 1;
    }

    None
}

/// The end of a look-around group's body starting at `i`:
/// `(?:[^()\\]+|\\.|\((?1)\))*`, whose alternatives start with different
/// bytes, so it reads without backtracking.
fn group_body(s: &[u8], mut i: usize) -> usize {
    loop {
        match s.get(i) {
            Some(b'(') => match nested_group(s, i) {
                Some(end) => i = end,
                None => return i,
            },
            Some(b')') | None => return i,
            Some(b'\\') => match s.get(i + 1) {
                Some(&c) if c != b'\n' => i += 2,
                _ => return i,
            },
            Some(_) => i += 1,
        }
    }
}

/// `\((?1)\)` at `i`: the end after its `)`.
fn nested_group(s: &[u8], i: usize) -> Option<usize> {
    let end = group_body(s, i + 1);
    (s.get(end) == Some(&b')')).then_some(end + 1)
}

/// `preg_replace(self::LOOKAROUND_REGEX, '', $regex)` with
/// `LOOKAROUND_REGEX` `/\(\?(?:=|<=|!|<!)((?:[^()\\\\]+|\\\\.|\((?1)\))*)\)/`:
/// removes look-ahead and look-behind groups. The pattern recurses
/// (`(?1)`), which php2rust-regex does not translate, so it is read by
/// hand, as symfony-routing's `UrlGenerator` reads the same pattern.
fn remove_look_arounds(regex: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(regex.len());
    let mut i = 0;
    while i < regex.len() {
        let rest = &regex[i..];
        let opener = [&b"(?="[..], b"(?<=", b"(?!", b"(?<!"]
            .into_iter()
            .find(|o| rest.starts_with(o));
        if let Some(opener) = opener {
            let end = group_body(regex, i + opener.len());
            if regex.get(end) == Some(&b')') {
                i = end + 1;
                continue;
            }
        }
        out.push(regex[i]);
        i += 1;
    }
    out
}
