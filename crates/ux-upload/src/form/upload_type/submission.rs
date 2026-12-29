//! The submitted value of the field: `UploadType`'s model transformer and
//! what it calls.
//!
//! Upstream: none

use std::collections::HashSet;
use std::ptr;
use std::result::Result as StdResult;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use php_value::clock::time;
use php_value::json::encode;
use php_value::stream::{fclose, fread};
use php_value::{PhpArray, PhpString, Value, php_array};
use symfony_form::data_transformer_interface::DataTransformerInterface;
use symfony_form::exception::Error as FormError;
use symfony_form::form_event::FormEvent;
use symfony_form::form_interface::{FormInterface, FormRef};
use symfony_http_foundation::file_bag::uploaded_file;
use symfony_http_foundation::uploaded_file::UploadedFile as HttpUploadedFile;
use symfony_security_csrf::values::token_of;

use super::{Inner, Options, form_error, get_field_name, is_type_allowed};
use crate::exception::{Error, Result};
use crate::php::{fopen, get_text, hash_equals, json_decode};
use crate::policy::UploadPolicy;
use crate::security::AnonymousUploads;
use crate::upload::UploadedFile;
use crate::uploader_interface::{ChunkData, NewUpload, UploaderInterface};
use crate::util::size_parser;

const INVALID_PAYLOAD: &str = "The submitted upload payload is invalid.";
const NOT_UPLOADED: &str = "The file could not be uploaded.";

/// `$submittedUploads`: the uploads that each form has taken.
#[derive(Default)]
pub(super) struct SubmittedUploads(Mutex<Vec<ClaimedUploads>>);

/// A form, with the IDs of its uploads.
type ClaimedUploads = (Weak<dyn FormInterface>, HashSet<String>);

impl SubmittedUploads {
    /// Whether `upload_id` is new for the form `root`.
    #[expect(
        clippy::unwrap_used,
        reason = "a poisoned lock is a panic of another thread that goes on"
    )]
    fn claim(&self, root: &FormRef, upload_id: &str) -> bool {
        let mut forms = self.0.lock().unwrap();
        forms.retain(|(form, _)| form.strong_count() > 0);
        let known = forms
            .iter()
            .position(|(form, _)| ptr::addr_eq(form.as_ptr(), Arc::as_ptr(root)));
        let index = known.unwrap_or_else(|| {
            forms.push((Arc::downgrade(root), HashSet::new()));
            forms.len() - 1
        });
        forms[index].1.insert(upload_id.to_owned())
    }
}

/// A file that `$file instanceof HttpUploadedFile` accepts.
enum SubmittedFile<'a> {
    /// An upload of this package, which extends the class.
    Upload(&'a UploadedFile),
    /// A file of the request.
    Http(&'a HttpUploadedFile),
}

impl<'a> SubmittedFile<'a> {
    fn of(value: &'a Value) -> Option<Self> {
        UploadedFile::of(value)
            .map(Self::Upload)
            .or_else(|| uploaded_file(value).map(Self::Http))
    }
}

/// The field and the root form of the last event.
struct Position {
    field_name: String,
    root: Option<Weak<dyn FormInterface>>,
}

/// The model transformer of a field.
pub(super) struct Transformer {
    inner: Arc<Inner>,
    options: PhpArray,
    position: Mutex<Position>,
}

impl Transformer {
    pub(super) const fn new(inner: Arc<Inner>, options: PhpArray, field_name: String) -> Self {
        Self {
            inner,
            options,
            position: Mutex::new(Position {
                field_name,
                root: None,
            }),
        }
    }

    #[expect(
        clippy::unwrap_used,
        reason = "a poisoned lock is a panic of another thread that goes on"
    )]
    fn position(&self) -> MutexGuard<'_, Position> {
        self.position.lock().unwrap()
    }

    pub(super) fn set_field_name(&self, form: &FormRef) {
        let field_name = get_field_name(form);
        self.position().field_name = field_name;
    }

    pub(super) fn set_root(&self, root: &FormRef) {
        self.position().root = Some(Arc::downgrade(root));
    }

    fn try_reverse_transform(&self, input: &Value) -> Result<Value> {
        let options = Options(&self.options);
        let field_name = self.position().field_name.clone();
        let files = match input {
            Value::Array(files) => Some(files.values().filter_map(SubmittedFile::of).collect()),
            _ => SubmittedFile::of(input).map(|file| vec![file]),
        };
        let uploads = if let Some(files) = files {
            self.inner
                .store_submitted_files(&files, options, &field_name)?
        } else if let Value::String(json) = input
            && input.is_truthy()
        {
            self.resolve_payload(json, options, &field_name)?
        } else {
            Vec::new()
        };
        let mut uploads = uploads.into_iter().map(UploadedFile::value);
        Ok(if options.is_multiple() {
            Value::Array(PhpArray::list(uploads))
        } else {
            uploads.next().unwrap_or(Value::Null)
        })
    }

    /// The uploads of the tokens in the JSON that the JavaScript controller
    /// writes.
    fn resolve_payload(
        &self,
        json: &PhpString,
        options: Options<'_>,
        field_name: &str,
    ) -> Result<Vec<UploadedFile>> {
        let Ok(Value::Array(decoded)) = json_decode(json.as_bytes()) else {
            return Err(refused(INVALID_PAYLOAD));
        };
        if !options.is_multiple() {
            return Ok(vec![self.resolve_entry(&decoded, options, field_name)?]);
        }
        if !decoded.is_list() {
            return Err(refused(INVALID_PAYLOAD));
        }
        check_count(decoded.len(), options.max_files())?;
        decoded
            .values()
            .map(|entry| match entry {
                Value::Array(entry) => self.resolve_entry(entry, options, field_name),
                _ => Err(refused(INVALID_PAYLOAD)),
            })
            .collect()
    }

    fn resolve_entry(
        &self,
        entry: &PhpArray,
        options: Options<'_>,
        field_name: &str,
    ) -> Result<UploadedFile> {
        let token = get_text(entry, "token").ok_or_else(|| refused(INVALID_PAYLOAD))?;
        let context = self.inner.get_upload_context(Some(field_name))?;
        let upload = self
            .inner
            .services
            .token_handler
            .resolve(Some(token.as_bytes()), Some(&context))?
            .ok_or_else(|| refused("The submitted upload token is invalid or expired."))?;
        let root = self.position().root.as_ref().and_then(Weak::upgrade);
        if let Some(root) = root
            && !self.inner.submitted_uploads.claim(&root, upload.get_id())
        {
            // Each token gives its own object with its own local copy.
            return Err(refused("The same upload cannot be submitted twice."));
        }
        self.inner.validate_submitted_upload(&upload, options)?;
        Ok(upload)
    }
}

impl DataTransformerInterface for Transformer {
    fn transform(&self, data: &Value) -> StdResult<Value, FormError> {
        self.inner
            .to_submitted_value(data, Options(&self.options).is_multiple())
            .map(|value| value.map_or(Value::Null, Value::from))
            .map_err(|error| form_error(&error))
    }

    fn reverse_transform(&self, data: &Value) -> StdResult<Value, FormError> {
        self.try_reverse_transform(data)
            .map_err(|error| form_error(&error))
    }
}

/// A `PRE_SUBMIT` listener: a request without a valid CSRF token stores no
/// file.
pub(super) fn drop_files_of_forged_request(event: &mut FormEvent) -> StdResult<(), FormError> {
    let data = event.get_data();
    if SubmittedFile::of(data).is_none() && !matches!(data, Value::Array(_)) {
        return Ok(());
    }
    let errors = event.get_form().get_root().get_errors(false, true)?;
    let is_forged = errors
        .iter()
        .filter_map(|item| item.error())
        .any(|error| token_of(error.get_cause()).is_some());
    if is_forged {
        event.set_data(Value::Null)?;
    }
    Ok(())
}

impl Inner {
    /// `toSubmittedValue($value, $multiple)`: the tokens of the uploads, as
    /// JSON.
    pub(super) fn to_submitted_value(
        &self,
        value: &Value,
        multiple: bool,
    ) -> Result<Option<PhpString>> {
        let entry = |file: &UploadedFile| {
            let context = self.get_upload_context(file.get_field_name())?;
            Ok::<_, Error>(Value::Array(php_array! {
                "token" => self.services.token_handler.generate(file, Some(&context))?,
                "meta" => php_array! {
                    "filename" => file.get_client_original_name().clone(),
                    "mimeType" => file.get_mime_type().clone(),
                    "size" => file.get_size(),
                },
            }))
        };
        let data = match value {
            Value::Array(files) if multiple && !files.is_empty() => {
                let entries = files.values().filter_map(UploadedFile::of).map(entry);
                Value::Array(PhpArray::list(entries.collect::<Result<Vec<_>>>()?))
            }
            _ => match UploadedFile::of(value) {
                Some(file) if !multiple => entry(file)?,
                _ => return Ok(None),
            },
        };
        Ok(encode(&data, 0, 512)
            .ok()
            .filter(|encoded| encoded.error.is_none())
            .and_then(|encoded| encoded.json)
            .map(PhpString::from))
    }

    /// `storeSubmittedFiles($files, $options, $fieldName)`.
    fn store_submitted_files(
        &self,
        files: &[SubmittedFile<'_>],
        options: Options<'_>,
        field_name: &str,
    ) -> Result<Vec<UploadedFile>> {
        check_count(files.len(), options.max_files())?;
        files
            .iter()
            .map(|file| {
                let upload = match file {
                    SubmittedFile::Upload(upload) => (*upload).clone(),
                    SubmittedFile::Http(file) => {
                        self.store_submitted_file(file, options, field_name)?
                    }
                };
                self.validate_submitted_upload(&upload, options)?;
                Ok(upload)
            })
            .collect()
    }

    /// `storeSubmittedFile($file, $options, $fieldName)`: sends a file of
    /// the form through the uploader, as the JavaScript controller does
    /// before the submission.
    fn store_submitted_file(
        &self,
        file: &HttpUploadedFile,
        options: Options<'_>,
        field_name: &str,
    ) -> Result<UploadedFile> {
        if !file.is_valid() {
            return Err(refusal(
                &file.get_error_message().to_string_lossy(),
                NOT_UPLOADED,
                None,
            ));
        }
        let uploader_name = options.text("uploader");
        let uploader = self.get_uploader(&uploader_name)?.ok_or_else(|| {
            refused(&format!(
                "Uploader \"{uploader_name}\" is not available to store a file submitted with the form."
            ))
        })?;
        let context = self.get_upload_context(Some(field_name))?;
        if self.services.anonymous_uploads == AnonymousUploads::Denied && context.is_anonymous() {
            return Err(refused("Anonymous uploads are disabled."));
        }
        let mut allowed_types = options.allowed_types();
        if allowed_types.is_empty() {
            allowed_types.clone_from(&uploader.get_config().allowed_types);
        }
        let policy = UploadPolicy {
            uploader: uploader_name,
            max_size: options.max_size()?,
            allowed_types,
            max_files: options.max_files(),
            expires_at: time() + 60,
            field_name: Some(field_name.to_owned()),
        };
        let file_size = file.file().get_size()?.unwrap_or_default();
        // The type of the content, not the type that the client declares.
        let mime_type = file.file().get_mime_type()?.map_or_else(
            || file.get_client_mime_type().clone(),
            |mime_type| PhpString::from(mime_type.as_str()),
        );
        let upload = NewUpload {
            filename: file.get_client_original_name().as_bytes(),
            file_size,
            mime_type: mime_type.as_bytes(),
            context: Some(&context),
            policy: Some(&policy),
            ..NewUpload::default()
        };
        policy
            .check(file_size, &mime_type)
            .and_then(|()| send(&*uploader, upload, file))
            .map_err(|error| {
                let reason = error.message();
                match error {
                    Error::Validation { .. } => refusal(&reason, &reason, Some(&error)),
                    _ if error.is_package_exception() => {
                        refusal(&reason, NOT_UPLOADED, Some(&error))
                    }
                    _ => error,
                }
            })
    }

    /// `validateSubmittedUpload($upload, $options)`.
    fn validate_submitted_upload(&self, upload: &UploadedFile, options: Options<'_>) -> Result<()> {
        let uploader_name = options.text("uploader");
        if !hash_equals(
            uploader_name.as_bytes(),
            upload.get_uploader_name().as_bytes(),
        ) {
            return Err(refused(&format!(
                "The submitted upload was created by uploader \"{}\", but this field requires \"{uploader_name}\".",
                upload.get_uploader_name()
            )));
        }
        let max_size = size_parser::parse(&options.get("max_size"))?;
        let mut allowed_types = options.allowed_types();
        if allowed_types.is_empty()
            && let Some(uploader) = self.get_uploader(&uploader_name)?
        {
            allowed_types.clone_from(&uploader.get_config().allowed_types);
        }
        if max_size > 0 && upload.get_size() > max_size {
            return Err(refused(&format!(
                "The submitted upload exceeds the field limit of {max_size} bytes."
            )));
        }
        if !is_type_allowed(upload.get_mime_type().as_bytes(), &allowed_types) {
            return Err(refused(&format!(
                "The submitted upload MIME type \"{}\" is not allowed by this field.",
                upload.get_mime_type().to_string_lossy()
            )));
        }
        Ok(())
    }
}

fn check_count(count: usize, max_files: i64) -> Result<()> {
    if max_files <= 0 || i64::try_from(count).is_ok_and(|count| count <= max_files) {
        return Ok(());
    }
    Err(refused(&format!(
        "At most {max_files} files may be submitted."
    )))
}

/// Sends the file in chunks. The session goes after a failure.
fn send(
    uploader: &dyn UploaderInterface,
    upload: NewUpload<'_>,
    file: &HttpUploadedFile,
) -> Result<UploadedFile> {
    let pending = uploader.initialize_upload(upload)?;
    let upload_id = &pending.upload_id;
    let send_chunks = || {
        let path = file.file().get_pathname();
        let content = fopen(path, "rb").ok_or_else(|| {
            Error::thrown(
                "RuntimeException",
                format!(
                    "SplFileObject::__construct({}): Failed to open stream",
                    String::from_utf8_lossy(path)
                ),
            )
        })?;
        for index in 0..pending.total_chunks {
            let chunk = fread(&content, pending.chunk_size)?.unwrap_or_default();
            uploader.store_chunk(upload_id, index, ChunkData::new(chunk.as_bytes()))?;
        }
        fclose(&content)?;
        uploader.complete_upload(upload_id)
    };
    send_chunks().inspect_err(|_| {
        // The failure of the upload is the one to report.
        drop(uploader.cancel_upload(upload_id));
    })
}

/// `new TransformationFailedException($reason)`.
fn refused(reason: &str) -> Error {
    Error::Other(Arc::new(FormError::transformation_failed(reason)))
}

/// `refusal($reason, $message, $previous)`.
fn refusal(reason: &str, message: &str, previous: Option<&Error>) -> Error {
    let mut error = FormError::transformation_failed(reason);
    error.set_invalid_message(Some(message.to_owned()), PhpArray::new());
    if let Some(previous) = previous {
        error = error.with_previous(FormError::php(previous.to_thrown()));
    }
    Error::Other(Arc::new(error))
}
