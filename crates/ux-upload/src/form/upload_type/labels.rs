//! The texts of the field: `UploadType::trans()` and its fallbacks.
//!
//! Upstream: none

use php_value::{PhpArray, PhpString, Value};
use symfony_translation_contracts::{TranslatorInterface, strtr};

use crate::exception::Result;

const DOMAIN: &str = "UXUploadBundle";

/// The values of the Stimulus controller, with the IDs of their texts.
pub(super) const STIMULUS_LABELS: [(&str, &str); 19] = [
    ("labelPending", "ux_upload.pending"),
    ("labelCancelled", "ux_upload.cancelled"),
    ("labelUploadFailed", "ux_upload.upload_failed"),
    ("labelMaxFiles", "ux_upload.max_files_reached"),
    ("labelFileTooLarge", "ux_upload.file_too_large"),
    ("labelFileTypeNotAllowed", "ux_upload.file_type_not_allowed"),
    ("labelSummaryAllComplete", "ux_upload.summary_all_complete"),
    ("labelSummaryUploading", "ux_upload.summary_uploading"),
    ("labelSummaryPartial", "ux_upload.summary_partial"),
    (
        "labelSummaryUploadingWithErrors",
        "ux_upload.summary_uploading_with_errors",
    ),
    ("labelSummaryDefault", "ux_upload.summary_default"),
    ("labelAnnounceStarted", "ux_upload.announce_started"),
    ("labelAnnounceComplete", "ux_upload.announce_complete"),
    ("labelAnnounceFailed", "ux_upload.announce_failed"),
    ("labelAnnounceCancelled", "ux_upload.announce_cancelled"),
    ("labelPaused", "ux_upload.paused"),
    ("labelAnnouncePaused", "ux_upload.announce_paused"),
    ("labelAnnounceResumed", "ux_upload.announce_resumed"),
    ("labelUploadInProgress", "ux_upload.upload_in_progress"),
];

/// The variables of the template, with the IDs of their texts.
pub(super) const VIEW_LABELS: [(&str, &str); 9] = [
    ("label_dropzone_aria", "ux_upload.dropzone_label"),
    ("label_pending", "ux_upload.pending"),
    ("label_pause", "ux_upload.pause"),
    ("label_resume", "ux_upload.resume"),
    ("label_cancel", "ux_upload.cancel"),
    ("label_remove", "ux_upload.remove"),
    ("label_retry", "ux_upload.retry"),
    ("label_upload", "ux_upload.upload"),
    ("label_drop_files", "ux_upload.drop_files"),
];

/// The texts, from the translator when there is one.
pub(super) struct Labels<'a>(pub(super) Option<&'a dyn TranslatorInterface>);

impl Labels<'_> {
    /// `trans($id, $parameters)`.
    pub(super) fn trans(&self, id: &str, parameters: &PhpArray) -> Result<Value> {
        Ok(Value::String(self.text(id, parameters)?))
    }

    pub(super) fn text(&self, id: &str, parameters: &PhpArray) -> Result<PhpString> {
        Ok(match self.0 {
            Some(translator) => {
                translator.trans(Some(id.as_bytes()), parameters, Some(DOMAIN), None)?
            }
            None => strtr(fallback(id).as_bytes(), parameters)?,
        })
    }
}

/// `TRANSLATION_FALLBACKS`.
fn fallback(id: &str) -> &str {
    match id {
        "ux_upload.drop_files" => "Drop files here or click to browse",
        "ux_upload.upload" => "Upload",
        "ux_upload.cancel" => "Cancel",
        "ux_upload.remove" => "Remove",
        "ux_upload.retry" => "Retry",
        "ux_upload.pending" => "Pending",
        "ux_upload.cancelled" => "Cancelled",
        "ux_upload.upload_failed" => "Upload failed",
        "ux_upload.max_files_reached" => "Maximum number of files reached",
        "ux_upload.file_too_large" => "File too large (max %max_size%)",
        "ux_upload.file_type_not_allowed" => "File type not allowed",
        "ux_upload.summary_all_complete" => "%count% files uploaded",
        "ux_upload.summary_uploading" => "Uploading... %completed% of %total% complete",
        "ux_upload.summary_partial" => "%completed% of %total% uploaded, %failed% failed",
        "ux_upload.summary_uploading_with_errors" => {
            "Uploading... %completed% of %total% complete, %failed% failed"
        }
        "ux_upload.summary_default" => "%completed% of %total% files uploaded",
        "ux_upload.dropzone_label" => "File upload area. Drop files or press to browse.",
        "ux_upload.announce_started" => "%filename%: upload started",
        "ux_upload.announce_complete" => "%filename%: upload complete",
        "ux_upload.announce_failed" => "%filename%: upload failed",
        "ux_upload.announce_cancelled" => "%filename%: upload cancelled",
        "ux_upload.pause" => "Pause",
        "ux_upload.resume" => "Resume",
        "ux_upload.paused" => "Paused",
        "ux_upload.announce_paused" => "%filename%: upload paused",
        "ux_upload.announce_resumed" => "%filename%: upload resumed",
        "ux_upload.upload_in_progress" => "Wait for the upload to finish",
        "ux_upload.help.max_size" => "Up to %size%",
        "ux_upload.help.max_files" => "Up to %count% files",
        _ => id,
    }
}
