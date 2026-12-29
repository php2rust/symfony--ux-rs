//! The help text below the field: `UploadType::generateHelpText()`.
//!
//! Upstream: none

use php_value::functions::round;
use php_value::{PhpArray, Value, php_array};

use super::labels::Labels;
use super::text;
use crate::exception::{Error, Result};
use crate::uploader::Uploader;

const KIB: i64 = 1024;
const MIB: i64 = 1024 * KIB;
const GIB: i64 = 1024 * MIB;

/// `generateHelpText($options)`: the limits of the field that are not the
/// defaults.
pub(super) fn generate(
    labels: &Labels<'_>,
    max_size: i64,
    allowed_types: &[String],
    max_files: i64,
) -> Result<String> {
    let label = |id: &str, parameters: PhpArray| {
        Ok::<_, Error>(labels.text(id, &parameters)?.to_string_lossy().into_owned())
    };
    let mut parts = Vec::new();
    if max_size != 0 && max_size != Uploader::DEFAULT_MAX_SIZE {
        parts.push(label(
            "ux_upload.help.max_size",
            php_array! { "%size%" => format_bytes(max_size)? },
        )?);
    }
    if !allowed_types.is_empty() {
        let mut names: Vec<String> = Vec::new();
        for name in allowed_types.iter().map(|name| format_mime_type(name)) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        parts.push(names.join(", "));
    }
    if max_files > 1 {
        parts.push(label(
            "ux_upload.help.max_files",
            php_array! { "%count%" => max_files },
        )?);
    }
    Ok(parts.join(" - "))
}

fn format_bytes(bytes: i64) -> Result<String> {
    let (unit, name) = match bytes {
        GIB.. => (GIB, "GiB"),
        MIB.. => (MIB, "MiB"),
        KIB.. => (KIB, "KiB"),
        _ => return Ok(format!("{bytes} B")),
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP divides the integers as floats too"
    )]
    let size = bytes as f64 / unit as f64;
    let size = Value::Float(round(&Value::Float(size), 1)?);
    Ok(format!("{} {name}", text(&size)))
}

fn format_mime_type(mime_type: &str) -> String {
    let name = match mime_type {
        "image/jpeg" => "JPEG",
        "image/png" => "PNG",
        "image/gif" => "GIF",
        "image/webp" => "WebP",
        "image/svg+xml" => "SVG",
        "application/pdf" => "PDF",
        "text/plain" => "TXT",
        "text/csv" => "CSV",
        "application/json" => "JSON",
        "application/zip" => "ZIP",
        "image/*" => "Images",
        "video/*" => "Videos",
        "audio/*" => "Audio",
        _ if mime_type.starts_with('.') => {
            return mime_type.trim_start_matches('.').to_ascii_uppercase();
        }
        _ => {
            return mime_type
                .split('/')
                .nth(1)
                .map_or_else(|| mime_type.to_owned(), str::to_ascii_uppercase);
        }
    };
    name.to_owned()
}
