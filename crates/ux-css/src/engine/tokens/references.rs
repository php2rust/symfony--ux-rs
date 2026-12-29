//! Port of the references of `Symfony\UX\Css\Engine\Tokens`: `{sizes.sm}`
//! and `token(sizes.sm)` in the value of a token or of a style.
//!
//! Upstream: symfony/ux-css src/Engine/Tokens.php

use php_value::Value;

use crate::engine::tokens::Tokens;
use crate::engine::{css_escaper, js_value};
use crate::exception::Error;
use crate::preg;

/// Gives the text for a reference, `None` for an unknown one.
type Resolve<'a> = &'a dyn Fn(&str) -> Result<Option<String>, Error>;

impl Tokens {
    /// `resolveReferences()`: port of
    /// `TokenDictionary::resolveReference()`: `{sizes.sm}` and
    /// `token(sizes.sm)` become the raw token value.
    pub fn resolve_references(&self, value: &str) -> Result<String, Error> {
        expand_curly_references(value, &|name| {
            self.get_value(name)
                .filter(|value| value.is_scalar())
                .map(js_value::to_string)
                .transpose()
        })
    }

    /// `expandReferences()`: port of
    /// `TokenDictionary::expandReferenceInValue()`: `{colors.red.300}` and
    /// `token(colors.red.300, blue)` become CSS variables; an error when a
    /// color mix is invalid.
    pub fn expand_references(&self, value: &str) -> Result<String, Error> {
        expand_token_functions(value, &|path| {
            if path.is_empty() {
                return Ok(None);
            }
            if path.contains('/') {
                return self
                    .mix_reference(path, |name| self.get_var(name))
                    .map(Some);
            }
            Ok(Some(match self.get_var(path) {
                Some(resolved) if !resolved.is_empty() => resolved.to_owned(),
                _ if preg::is_match(r"/\w+\.\w+/", path) => css_escaper::escape(path),
                _ => path.to_owned(),
            }))
        })
    }

    /// A reference with an opacity, mixed.
    fn mix_reference<'a>(
        &self,
        path: &str,
        resolve_color: impl Fn(&str) -> Option<&'a str>,
    ) -> Result<String, Error> {
        self.mix(path, resolve_color)?
            .map(|mix| mix.value)
            .map_err(|value| {
                Error::InvalidArgument(format!("Invalid color mix at \"{path}\": \"{value}\""))
            })
    }

    /// `mixColorReferences()`.
    pub(super) fn mix_color_references(&self, value: &Value) -> Result<Value, Error> {
        let text = match value {
            Value::String(text) if text.as_bytes().contains(&b'/') => {
                js_value::text(text.as_bytes())?
            }
            value => return Ok(value.clone()),
        };
        let mixed = expand_curly_references(text, &|path| {
            self.mix_reference(path, |name| self.find(name)?.var_ref.as_deref())
                .map(Some)
        })?;
        Ok(Value::from(mixed))
    }

    /// `addReferences()`.
    pub(super) fn add_references(&mut self) -> Result<(), Error> {
        for token in self.all_tokens.clone() {
            let Value::String(value) = &self.tokens[token].value else {
                continue;
            };
            self.tokens[token].references = references(js_value::text(value.as_bytes())?)
                .into_iter()
                .filter_map(|reference| {
                    let token = *self.by_name.get(&reference)?;
                    Some((reference, token))
                })
                .collect();
        }
        Ok(())
    }

    /// `expandTokenReferences()`.
    pub(super) fn expand_token_references(
        &mut self,
        token: usize,
        visiting: &mut Vec<String>,
    ) -> Result<Value, Error> {
        let this = &self.tokens[token];
        if this.references.is_empty() {
            return Ok(this
                .var_ref
                .as_deref()
                .map_or_else(|| this.value.clone(), Value::from));
        }
        if visiting.contains(&this.name) {
            return Err(Error::InvalidArgument(format!(
                "The \"{}\" token references itself.",
                this.name
            )));
        }
        visiting.push(this.name.clone());
        for (name, reference) in this.references.clone() {
            if self.tokens[reference].is_conditional() {
                continue;
            }
            let expanded = self.expand_token_references(reference, visiting)?;
            let value = js_value::to_string(&self.tokens[token].value)?
                .replace(&format!("{{{name}}}"), &js_value::to_string(&expanded)?);
            self.tokens[token].value = Value::from(value);
        }
        visiting.pop();
        self.tokens[token].references.clear();
        Ok(self.tokens[token].value.clone())
    }

    /// `addConditionalCssVariables()`.
    pub(super) fn add_conditional_css_variables(&mut self, token: usize) -> Result<(), Error> {
        let Value::String(value) = &self.tokens[token].value else {
            return Ok(());
        };
        let mut value = js_value::text(value.as_bytes())?.to_owned();
        let references = references(&value);
        if references.is_empty() {
            return Ok(());
        }
        self.tokens[token].value = if references.iter().any(|reference| reference.contains('/')) {
            self.mix_color_references(&Value::from(value))?
        } else {
            for reference in references {
                let path: Vec<&str> = reference.split('.').collect();
                let (_, var_ref) = self.css_var(&path);
                value = value.replace(&format!("{{{reference}}}"), &var_ref);
            }
            Value::from(value)
        };
        Ok(())
    }
}

/// `getReferences()`.
fn references(value: &str) -> Vec<String> {
    let mut references = Vec::new();
    let mut rest = value;
    while let Some((_, after)) = rest.split_once('{') {
        let Some((reference, after)) = after.split_once('}') else {
            break;
        };
        references.push(js_value::trim(&reference.replace('{', "")).to_owned());
        rest = after;
    }
    references
}

/// The text without its last character.
fn without_last(text: &str) -> &str {
    let mut chars = text.chars();
    chars.next_back();
    chars.as_str()
}

/// `expandCurlyReferences()`: port of `expandReferences()`
/// (packages/token-dictionary/src/utils.ts).
fn expand_curly_references(value: &str, resolve: Resolve<'_>) -> Result<String, Error> {
    let resolve_or_escape = |reference: &str| {
        Ok::<_, Error>(resolve(reference)?.unwrap_or_else(|| css_escaper::escape(reference)))
    };
    let mut expanded = value.to_owned();
    for reference in references(value) {
        expanded = expanded.replace(&format!("{{{reference}}}"), &resolve_or_escape(&reference)?);
    }
    if !expanded.contains("token(") {
        return Ok(expanded);
    }
    preg::try_replace_callback(r"/token\(([^)]+)\)/", &expanded, |groups| {
        let mut resolved = Vec::new();
        let arguments = groups.get(1).copied().unwrap_or_default();
        for part in arguments.split(',').take(2).map(js_value::trim) {
            if !part.is_empty() {
                resolved.push(resolve_or_escape(part)?);
            }
        }
        Ok(match resolved.as_slice() {
            [] => String::new(),
            [only] => only.clone(),
            [token, fallback, ..] => token.strip_suffix(')').map_or_else(
                || format!("var({token}, {fallback})"),
                |open| format!("{open}, {fallback})"),
            ),
        })
    })
}

/// The `$state` of `expandTokenFunctions()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Char,
    Token,
    Fallback,
}

/// `expandTokenFunctions()`: port of `expandTokenReferences()`
/// (packages/token-dictionary/src/expand-token-references.ts).
fn expand_token_functions(value: &str, resolve: Resolve<'_>) -> Result<String, Error> {
    let mut expanded = String::new();
    let mut rest = value;
    let mut state = State::Char;
    let mut token_path = String::new();
    let mut fallback = String::new();
    let mut states: Vec<State> = Vec::new();

    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        if c == '{' {
            let Some((path, after)) = after.split_once('}') else {
                break;
            };
            expanded.push_str(&resolve(path)?.unwrap_or_else(|| path.to_owned()));
            rest = after;
            continue;
        }

        if state == State::Token && c == ',' {
            state = State::Fallback;
            states.push(state);
            if let Some(resolved) = resolve(&token_path)?
                && let Some(open) = resolved.strip_suffix(')')
            {
                expanded.push_str(open);
            }
            token_path.clear();
            fallback.clear();
            continue;
        }

        if state == State::Fallback && c == '(' && fallback == ", var" {
            let end = closing_parenthesis(after);
            expanded.push_str(", var(");
            expanded.push_str(&after[..end]);
            expanded.push(')');
            rest = after.get(end + 1..).unwrap_or_default();
            state = states.pop().unwrap_or(state);
            fallback.clear();
            continue;
        }

        if state != State::Char {
            rest = after;
            if c == ')' {
                fallback.push(c);
                push_resolved(&mut expanded, &token_path, &fallback, resolve)?;
                token_path.clear();
                fallback.clear();
                states.pop();
                state = State::Char;
            } else if state == State::Token {
                token_path.push(c);
            } else {
                fallback.push(c);
            }
            continue;
        }

        if let Some((before, after)) = rest.split_once("token(") {
            expanded.push_str(before);
            rest = after;
            state = State::Token;
            states.push(state);
            continue;
        }

        expanded.push(c);
        rest = after;
    }
    Ok(expanded)
}

/// Writes a `token()` call that ends: `fallback` is the text from its
/// comma, or from its closing parenthesis.
fn push_resolved(
    expanded: &mut String,
    token_path: &str,
    fallback: &str,
    resolve: Resolve<'_>,
) -> Result<(), Error> {
    let resolved = if token_path.is_empty() {
        String::new()
    } else {
        resolve(token_path)?.unwrap_or_else(|| css_escaper::escape(token_path))
    };
    let mut fallback = js_value::trim(fallback.get(1..).unwrap_or_default()).to_owned();
    if !fallback.starts_with("token(") && fallback.ends_with(')') {
        fallback.pop();
    }
    if fallback.contains("token(") {
        let parsed = expand_token_functions(&fallback, resolve)?;
        if !parsed.is_empty() {
            without_last(&parsed).clone_into(&mut fallback);
        }
    } else if !fallback.is_empty()
        && let Some(resolved) = resolve(&fallback)?
        && !resolved.is_empty()
    {
        fallback = resolved;
    }

    if fallback.is_empty() {
        expanded.push_str(if resolved.is_empty() { ")" } else { &resolved });
    } else if expanded
        .chars()
        .next_back()
        .is_some_and(|c| !js_value::is_whitespace(c))
    {
        expanded.push_str(without_last(&resolved));
        expanded.push_str(", ");
        expanded.push_str(&fallback);
        expanded.push(')');
    } else {
        expanded.push_str(&fallback);
    }
    Ok(())
}

/// `closingParenthesis()`.
fn closing_parenthesis(value: &str) -> usize {
    let mut depth = 1_usize;
    for (index, b) in value.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return index;
                }
            }
            _ => {}
        }
    }
    value.len()
}
