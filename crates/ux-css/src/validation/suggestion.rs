//! Port of `Symfony\UX\Css\Validation\Suggestion` (internal).
//!
//! Upstream: symfony/ux-css src/Validation/Suggestion.php

use php_value::string::levenshtein;

/// `didYouMean()`: ` Did you mean "…"?` with the closest candidate, or an
/// empty string when none is close enough.
pub fn did_you_mean<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> String {
    let mut best: Option<(&str, usize)> = None;
    for candidate in candidates {
        let distance = levenshtein(name.as_bytes(), candidate.as_bytes());
        if best.is_none_or(|(_, closest)| distance < closest)
            // `$distance <= max(2, \strlen($name) / 3)`
            && (distance <= 2 || distance * 3 <= name.len() || candidate.contains(name))
        {
            best = Some((candidate, distance));
        }
    }
    best.map_or_else(String::new, |(best, _)| {
        format!(" Did you mean \"{best}\"?")
    })
}
