//! Port of `Symfony\UX\Inspector\EventListener\InjectInspectorListener`:
//! appends the `<ux-inspector>` element and its module script to HTML
//! pages.
//!
//! Injection is limited to main, non-download, `text/html` responses
//! outside the excluded paths: an XHR, a redirection, a Turbo Frame
//! request or a Turbo Stream response never receives the element.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-inspector src/EventListener/InjectInspectorListener.php

#![expect(
    clippy::disallowed_types,
    reason = "the URL generator is a service the listener shares (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_pcre::Pcre;
use php_value::html::htmlspecialchars;
use php_value::json::{EncodeFailure, JSON_THROW_ON_ERROR, encode};
use php_value::{PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::ResponseEvent;

use crate::error::Error;

/// `InjectInspectorListener::class`.
pub const CLASS: &str = "Symfony\\UX\\Inspector\\EventListener\\InjectInspectorListener";

/// `RouteNotFoundException::class`, which the listener catches.
pub const ROUTE_NOT_FOUND_EXCEPTION: &str =
    "Symfony\\Component\\Routing\\Exception\\RouteNotFoundException";

/// The route of the inspector script.
pub const SCRIPT_ROUTE: &str = "_ux_inspector_script";

/// The tag boundaries the injection looks for.
const TAG: &[u8] =
    br#"~<!--.*?(?:--!?>|$)|<(?:[!?]|(/?)([a-z][a-z0-9:-]*))(?:[^"'>]|"[^"]*"|'[^']*')*>~is"#;

/// The elements whose content is raw text: a tag inside is not one.
const RAW_TEXT: [&str; 9] = [
    "script", "style", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "noscript",
];

/// The `UrlGeneratorInterface::generate($name)` the listener calls.
pub trait UrlGeneratorInterface: fmt::Debug + Send + Sync {
    /// `generate($name)`.
    ///
    /// # Errors
    ///
    /// What the generator throws (`RouteNotFoundException` for an unknown
    /// route).
    fn generate(&self, name: &str) -> Result<String, Error>;
}

/// `final class InjectInspectorListener`.
#[derive(Debug)]
pub struct InjectInspectorListener {
    url_generator: Arc<dyn UrlGeneratorInterface>,
    enabled: bool,
    config: Value,
    exclude_paths: Vec<String>,
}

impl InjectInspectorListener {
    /// `new InjectInspectorListener($urlGenerator, $enabled, $config,
    /// $excludePaths)`.
    #[must_use]
    pub fn new(
        url_generator: Arc<dyn UrlGeneratorInterface>,
        enabled: bool,
        config: Value,
        exclude_paths: Vec<String>,
    ) -> Self {
        Self {
            url_generator,
            enabled,
            config,
            exclude_paths,
        }
    }

    /// `__invoke($event)`.
    ///
    /// # Errors
    ///
    /// What the URL generator throws (other than `RouteNotFoundException`),
    /// `json_encode()`'s `\JsonException`, and the response's errors.
    pub fn invoke(&self, event: &ResponseEvent) -> Result<(), Error> {
        if !self.enabled {
            return Ok(());
        }

        if !event.is_main_request() {
            return Ok(());
        }

        let request = event.get_request();
        let response = event.get_response();

        // Same guards as the web debug toolbar: an XHR, a redirection, a
        // non-HTML format or a download must never receive the element.
        let format = request.with_mut(|r| r.get_request_format(Some("html")))?;
        let disposition = response.with(|r| {
            r.headers()
                .get("Content-Disposition", Some(""))
                .unwrap_or_default()
        });
        if request.with(Request::is_xml_http_request)
            || response.with(Response::is_redirection)
            || format.as_ref().map(PhpString::as_bytes) != Some(b"html".as_slice())
            || php_trim(first_part(disposition.as_bytes())).eq_ignore_ascii_case(b"attachment")
        {
            return Ok(());
        }

        // Turbo Drive does not set X-Requested-With: the inspector is
        // already on the main page, so a frame response must be left alone.
        if request.with(|r| r.headers().has("Turbo-Frame")) {
            return Ok(());
        }

        // Skip excluded URL paths (e.g. profiler, debug toolbar)
        // Segment-aware: /_wdt matches /_wdt and /_wdt/xxx, not /_wdtfoo
        let path_info = request.with_mut(Request::get_path_info)?;
        let path_info = path_info.as_bytes();
        for prefix in &self.exclude_paths {
            let prefix = prefix.trim_end_matches('/').as_bytes();
            if path_info == prefix
                || (path_info.starts_with(prefix) && path_info.get(prefix.len()) == Some(&b'/'))
            {
                return Ok(());
            }
        }

        let content_type = response.with(|r| {
            r.headers()
                .get("Content-Type", Some(""))
                .unwrap_or_default()
        });
        let content_type = php_trim(first_part(content_type.as_bytes()));

        // Exact MIME check: prevents injection into Turbo Stream responses
        // (text/vnd.turbo-stream.html would match a naive str_contains check)
        if !content_type.eq_ignore_ascii_case(b"text/html") {
            return Ok(());
        }

        let Some(content) = response.with(|r| r.get_content().cloned()) else {
            return Ok(());
        };
        let content = content.as_bytes();

        let Some((head_pos, body_pos)) = find_injection_positions(content)? else {
            return Ok(());
        };

        let script_url = match self.url_generator.generate(SCRIPT_ROUTE) {
            Ok(url) => url,
            // The bundle is registered but "@UXInspectorBundle/config/routes.php"
            // was never imported. Stay out of the way instead of breaking the page.
            Err(e) if e.class == ROUTE_NOT_FOUND_EXCEPTION => return Ok(()),
            Err(e) => return Err(e),
        };

        let config_json = json_encode(&self.config)?;
        let config_attr = htmlspecialchars(config_json.as_bytes());

        let js_url = htmlspecialchars(script_url.as_bytes());
        let mut script = b"\n        <script type=\"module\" src=\"".to_vec();
        script.extend_from_slice(&js_url);
        script.extend_from_slice(b"\"></script>\n");

        let mut injection = b"\n<!-- UX Inspector -->\n<ux-inspector id=\"ux-inspector\" data-turbo-permanent data-config=\"".to_vec();
        injection.extend_from_slice(&config_attr);
        injection.extend_from_slice(b"\"></ux-inspector>\n");

        let mut new_content = Vec::with_capacity(content.len() + injection.len() + script.len());
        new_content.extend_from_slice(&content[..head_pos]);
        new_content.extend_from_slice(&script);
        new_content.extend_from_slice(&content[head_pos..body_pos]);
        new_content.extend_from_slice(&injection);
        new_content.extend_from_slice(&content[body_pos..]);

        response.with_mut(|r| -> Result<(), Error> {
            r.set_content(Some(PhpString::from(new_content)))?;
            r.headers_mut().remove("Content-Length");
            Ok(())
        })
    }
}

/// `json_encode($config, \JSON_THROW_ON_ERROR)`.
fn json_encode(config: &Value) -> Result<String, Error> {
    match encode(config, JSON_THROW_ON_ERROR, 512) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
        Err(EncodeFailure::Json { error, .. }) => {
            Err(Error::new("JsonException", error.to_string()))
        }
        Err(EncodeFailure::Thrown(thrown)) => Err(thrown.into()),
    }
}

/// `explode(';', $value)[0]`.
fn first_part(value: &[u8]) -> &[u8] {
    value.split(|&b| b == b';').next().unwrap_or(value)
}

/// `trim($value)`: PHP's default characters.
fn php_trim(value: &[u8]) -> &[u8] {
    let is_trimmed = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b);
    let start = value
        .iter()
        .position(|b| !is_trimmed(b))
        .unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|b| !is_trimmed(b))
        .map_or(start, |i| i + 1);
    &value[start..end]
}

/// A PCRE error as the exception `preg_match()` would leave behind.
fn pcre_error(message: impl fmt::Display) -> Error {
    Error::new("Error", message.to_string())
}

/// `findInjectionPositions($html)`: the offsets of the `</head>` and
/// `</body>` tags the script and the element go before, or `None`.
///
/// # Errors
///
/// A pattern the regex engine does not support.
pub fn find_injection_positions(html: &[u8]) -> Result<Option<(usize, usize)>, Error> {
    // Locate tag boundaries without rewriting the document or interpreting raw text as markup.
    let tag = Pcre::new(TAG).map_err(pcre_error)?;
    let mut head: Option<usize> = None;
    let mut body: Option<usize> = None;
    let mut offset = 0;
    let mut templates: i64 = 0;
    let mut in_body = false;
    while let Some(groups) = tag.captures_from(html, offset).map_err(pcre_error)? {
        let Some((start, end)) = groups.first().copied().flatten() else {
            break;
        };
        offset = end;
        let Some((name_start, name_end)) = groups.get(2).copied().flatten() else {
            continue;
        };
        let name = html[name_start..name_end].to_ascii_lowercase();
        let closing = groups
            .get(1)
            .copied()
            .flatten()
            .is_some_and(|(s, e)| &html[s..e] == b"/");
        if name == b"template" {
            templates = (templates + if closing { -1 } else { 1 }).max(0);
        }
        if closing {
            if templates == 0 && name == b"head" && !in_body {
                head = head.or(Some(start));
            } else if templates == 0 && name == b"body" && in_body {
                body = Some(start);
            }
        } else if templates == 0 && name == b"ux-inspector" {
            return Ok(None);
        } else if templates == 0 && name == b"body" {
            in_body = true;
        } else if name == b"plaintext" {
            break;
        } else if RAW_TEXT.iter().any(|raw| raw.as_bytes() == name.as_slice()) {
            let mut pattern = b"~</".to_vec();
            pattern.extend_from_slice(&name);
            pattern.extend_from_slice(b"(?=[\\s/>])~i");
            let end_tag = Pcre::new(&pattern).map_err(pcre_error)?;
            let Some(groups) = end_tag.captures_from(html, offset).map_err(pcre_error)? else {
                break;
            };
            let Some((end_start, _)) = groups.first().copied().flatten() else {
                break;
            };
            offset = end_start;
        }
    }

    Ok(body.map(|body| (head.unwrap_or(body), body)))
}
