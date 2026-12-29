//! Port of `FileValidationListener`: checks the size and the MIME type of a
//! completed upload before other listeners see it.
//!
//! The limits come from the policy of the form, else from the uploader, else
//! from the global configuration.
//!
//! Upstream: symfony/ux-upload src/EventListener/FileValidationListener.php

use std::fmt;
use std::sync::Arc;

use php_value::path::pathinfo_extension;
use php_value::stream::{fclose, fread};
use php_value::{PhpArray, PhpString, Value};
use psr_log::{ContextValue, LoggerInterface};
use symfony_mime::mime_types::MimeTypes;

use crate::event::UploadAssembledEvent;
use crate::exception::{Error, Result, Throwable};
use crate::php::{detect_mime_type, get, get_int, get_text};
use crate::policy::upload_policy::matches_type;
use crate::upload::UploadedFile;
use crate::uploader_locator::UploaderLocator;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\EventListener\\FileValidationListener";

/// How many bytes the detection of the MIME type sees.
const SAMPLE_LENGTH: i64 = 2048;

/// The limits for the size and the type of a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Constraints {
    /// `$allowedTypes`, such as `image/jpeg` and `image/*`; an empty list
    /// allows all types.
    pub allowed_types: Vec<String>,
    /// `$maxSize`, in bytes; 0 is no limit.
    pub max_size: i64,
}

/// `FileValidationListener`.
pub struct FileValidationListener {
    mime_types: Arc<MimeTypes>,
    uploaders: Option<Arc<dyn UploaderLocator>>,
    defaults: Constraints,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl FileValidationListener {
    /// `PRIORITY`.
    pub const PRIORITY: i64 = 255;

    /// `new FileValidationListener($mimeTypes, $uploaders, $allowedTypes,
    /// $maxSize, $logger)`.
    #[must_use]
    pub fn new(
        mime_types: Arc<MimeTypes>,
        uploaders: Option<Arc<dyn UploaderLocator>>,
        defaults: Constraints,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            mime_types,
            uploaders,
            defaults,
            logger,
        }
    }

    /// `__invoke($event)`.
    ///
    /// # Errors
    ///
    /// `ValidationException` for a file that is too large, of a type that is
    /// not allowed, or not readable; the error of the uploader container.
    pub fn invoke(&self, event: &mut UploadAssembledEvent) -> Result<()> {
        let constraints = self.resolve_constraints(event.get_metadata())?;
        let upload = event.get_upload();
        if constraints.max_size > 0 && upload.get_size() > constraints.max_size {
            return Err(Error::validation(format!(
                "File size {} bytes exceeds maximum allowed size of {} bytes.",
                upload.get_size(),
                constraints.max_size
            )));
        }
        let detected = self.detect(upload)?;
        let declared = upload.get_mime_type();
        if declared.as_bytes() != detected.as_bytes() {
            self.log_mismatch(upload, &detected);
        }
        let candidates = self.candidates(upload, detected);
        let mime_type = if constraints.allowed_types.is_empty() {
            candidates
                .iter()
                .find(|&candidate| declared.as_bytes() == candidate.as_bytes())
        } else {
            let allowed = candidates
                .iter()
                .find(|candidate| matches_type(&constraints.allowed_types, candidate.as_bytes()));
            if allowed.is_none() {
                return Err(Error::validation(format!(
                    "MIME type \"{}\" is not allowed. Allowed types: \"{}\".",
                    candidates[0],
                    constraints.allowed_types.join(", ")
                )));
            }
            allowed
        };
        let upload = upload.with_mime_type(mime_type.unwrap_or(&candidates[0]).as_str())?;
        event.set_upload(upload);
        Ok(())
    }

    /// The type of the content, not the type that the client declares.
    fn detect(&self, upload: &UploadedFile) -> Result<String> {
        let detected = sample(upload).and_then(|sample| {
            if sample.is_empty() {
                Ok(None)
            } else {
                detect_mime_type(sample.as_bytes())
            }
        });
        match detected {
            Ok(Some(mime_type)) => Ok(mime_type),
            Ok(None) => Err(Error::validation(
                "Unable to determine the assembled file MIME type.".to_owned(),
            )),
            Err(error) => {
                let error: Throwable = Arc::new(error);
                if let Some(logger) = &self.logger {
                    logger.error(
                        "Unable to inspect the assembled upload MIME type.",
                        vec![
                            (
                                "exception".to_owned(),
                                ContextValue::Exception(Arc::clone(&error)),
                            ),
                            ("uploadId".to_owned(), upload.get_id().into()),
                        ],
                    );
                }
                Err(Error::Validation {
                    message: "Unable to inspect the assembled file content.".to_owned(),
                    previous: Some(error),
                })
            }
        }
    }

    #[expect(
        clippy::literal_string_with_formatting_args,
        reason = "the placeholders of a PSR-3 message"
    )]
    fn log_mismatch(&self, upload: &UploadedFile, detected: &str) {
        let Some(logger) = &self.logger else {
            return;
        };
        let text = |string: &PhpString| ContextValue::Value(Value::String(string.clone()));
        logger.warning(
            "Upload MIME type mismatch: client declared \"{declared}\", server detected \"{detected}\" for file \"{filename}\".",
            vec![
                ("declared".to_owned(), text(upload.get_mime_type())),
                ("detected".to_owned(), detected.into()),
                (
                    "filename".to_owned(),
                    text(upload.get_client_original_name()),
                ),
            ],
        );
    }

    /// The types that the file can have: the detected one first. The content
    /// of a text does not tell more than `text/plain`, so its extension
    /// gives other text types.
    fn candidates(&self, upload: &UploadedFile, detected: String) -> Vec<String> {
        let is_text = detected == "text/plain";
        let mut candidates = vec![detected];
        if is_text {
            let name = upload.get_client_original_name();
            let extension = pathinfo_extension(name.as_bytes()).to_ascii_lowercase();
            let extension = String::from_utf8_lossy(&extension);
            if !extension.is_empty() {
                for mime_type in self.mime_types.get_mime_types(&extension) {
                    if mime_type.starts_with("text/") && !candidates.contains(&mime_type) {
                        candidates.push(mime_type);
                    }
                }
            }
        }
        candidates
    }

    fn resolve_constraints(&self, metadata: &PhpArray) -> Result<Constraints> {
        if let Some(max_size) = get_int(metadata, "policyMaxSize")
            && let Some(Value::Array(types)) = get(metadata, "policyAllowedTypes")
            && types.is_list()
        {
            return Ok(Constraints {
                allowed_types: types
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|name| name.to_string_lossy().into_owned())
                    .collect(),
                max_size,
            });
        }
        let name = get_text(metadata, "uploader").unwrap_or_else(|| "default".to_owned());
        if let Some(uploaders) = &self.uploaders
            && let Some(uploader) = uploaders.find(&name)?
        {
            let config = uploader.get_config();
            return Ok(Constraints {
                allowed_types: config.allowed_types.clone(),
                max_size: config.max_size,
            });
        }
        Ok(self.defaults.clone())
    }
}

/// The first bytes of the file.
fn sample(upload: &UploadedFile) -> Result<PhpString> {
    let content = upload.open_stream()?;
    let sample = fread(&content, SAMPLE_LENGTH);
    fclose(&content)?;
    Ok(sample?.unwrap_or_default())
}

impl fmt::Debug for FileValidationListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileValidationListener")
            .field("defaults", &self.defaults)
            .finish_non_exhaustive()
    }
}
