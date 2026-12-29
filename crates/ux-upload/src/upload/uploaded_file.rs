//! Port of `UploadedFile`: a completed upload that is still in UX Upload's
//! temporary storage.
//!
//! The metadata never needs a read of the stored object. The bytes go to a
//! local file at the first request for its path; `openStream()` reads them
//! without that copy. In PHP the class extends `HttpFoundation`'s
//! `UploadedFile`. Here it holds one, and as a PHP object it answers the
//! same `instanceof` checks and method calls.
//!
//! Upstream: symfony/ux-upload src/Upload/UploadedFile.php

use std::cmp::Ordering;
use std::fmt;
use std::path::MAIN_SEPARATOR_STR;
use std::result::Result as StdResult;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use php_value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php_value::reflection::ClassInfo;
use php_value::stream::{Resource, fclose, stream_copy_to_stream};
use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_filesystem::php as fs;
use symfony_finder::fs::{is_dir, is_file};
use symfony_http_foundation::exception::{Class, Error as HttpError};
use symfony_http_foundation::file::{self, File, get_name};
use symfony_http_foundation::uploaded_file::{self, UploadedFile as HttpUploadedFile};
use symfony_type_info::class_table;

use super::UploadedFileAccess;
use crate::exception::{Error, Result};
use crate::php::{fopen, nullable};

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\Upload\\UploadedFile";

/// The arguments of `new UploadedFile(…)`.
#[derive(Debug, Clone)]
pub struct UploadedFileArguments {
    /// `$id`.
    pub id: String,
    /// `$uploader`: the name of the uploader.
    pub uploader: String,
    /// `$path`, inside the storage.
    pub path: String,
    /// `$originalName`.
    pub original_name: PhpString,
    /// `$mimeType`.
    pub mime_type: PhpString,
    /// `$size`, in bytes.
    pub size: i64,
    /// `$createdAt`.
    pub created_at: DateTimeImmutable,
    /// `$expiresAt`.
    pub expires_at: DateTimeImmutable,
    /// `$checksum`.
    pub checksum: Option<String>,
    /// `$checksumAlgorithm`.
    pub checksum_algorithm: Option<String>,
    /// `$ownerId`.
    pub owner_id: Option<String>,
    /// `$tenantId`.
    pub tenant_id: Option<String>,
    /// `$fieldName`.
    pub field_name: Option<String>,
    /// `$access`.
    pub access: Option<UploadedFileAccess>,
}

/// `UploadedFile`. A clone is the same PHP object; [`Self::duplicate()`] is
/// PHP's `clone`.
#[derive(Clone)]
pub struct UploadedFile(Arc<Inner>);

struct Inner {
    arguments: UploadedFileArguments,
    local: LocalFile,
}

/// The local copy of the bytes, empty until something needs it. The file is
/// removed with the object.
struct LocalFile {
    file: HttpUploadedFile,
    is_loaded: Mutex<bool>,
}

impl Drop for LocalFile {
    fn drop(&mut self) {
        let path = self.file.get_pathname();
        if is_file(path) {
            fs::unlink(path);
        }
    }
}

impl LocalFile {
    fn new(original_name: &PhpString, mime_type: &PhpString) -> Result<Self> {
        let Some(path) = fs::tempnam(&fs::sys_get_temp_dir(), b"ux_upload_").value else {
            return Err(Error::Upload(
                "Unable to create a local file for the upload.".to_owned(),
            ));
        };
        // HttpFoundation only trusts PHP's own upload directory unless the
        // "test" flag is set.
        let file = HttpUploadedFile::new(
            path,
            original_name.clone(),
            Some(mime_type.clone()),
            None,
            true,
        )?;
        Ok(Self {
            file,
            is_loaded: Mutex::new(false),
        })
    }

    #[expect(
        clippy::unwrap_used,
        reason = "a poisoned lock is a panic of another thread that goes on"
    )]
    fn is_loaded(&self) -> MutexGuard<'_, bool> {
        self.is_loaded.lock().unwrap()
    }
}

impl UploadedFile {
    /// `new UploadedFile(…)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty text, a negative size, an
    /// expiry that is not after the creation, and a checksum without its
    /// algorithm; `UploadException` when no local file can be made.
    pub fn new(arguments: UploadedFileArguments) -> Result<Self> {
        let invalid = |message: &str| Err(Error::InvalidArgument(message.to_owned()));
        if arguments.id.is_empty()
            || arguments.uploader.is_empty()
            || arguments.path.is_empty()
            || arguments.original_name.is_empty()
            || arguments.mime_type.is_empty()
        {
            return invalid(
                "A completed upload requires non-empty id, uploader, path, original name and MIME type values.",
            );
        }
        if arguments.size < 0 {
            return invalid("A completed upload size cannot be negative.");
        }
        if instant(&arguments.expires_at) <= instant(&arguments.created_at) {
            return invalid("A completed upload must expire after it was created.");
        }
        if arguments.checksum.is_some() != arguments.checksum_algorithm.is_some() {
            return invalid("A completed upload checksum and algorithm must be provided together.");
        }
        let local = LocalFile::new(&arguments.original_name, &arguments.mime_type)?;
        Ok(Self(Arc::new(Inner { arguments, local })))
    }

    /// `clone $upload`: another object, with a local file of its own.
    ///
    /// # Errors
    ///
    /// `UploadException` when no local file can be made.
    pub fn duplicate(&self) -> Result<Self> {
        Self::new(self.0.arguments.clone())
    }

    /// `withMimeType($mimeType)`.
    ///
    /// # Errors
    ///
    /// As [`Self::new()`].
    pub fn with_mime_type(&self, mime_type: impl Into<PhpString>) -> Result<Self> {
        Self::new(UploadedFileArguments {
            original_name: self.get_client_original_name().clone(),
            mime_type: mime_type.into(),
            ..self.0.arguments.clone()
        })
    }

    /// The upload as a PHP value.
    #[must_use]
    pub fn value(self) -> Value {
        static DECLARED: LazyLock<()> = LazyLock::new(declare_class);
        LazyLock::force(&DECLARED);
        Value::new_object(self)
    }

    /// The upload that a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref()
    }

    /// `HttpFoundation`'s `UploadedFile` of the local copy, with the bytes in
    /// it: PHP's parent class. The file is removed with this upload.
    ///
    /// # Errors
    ///
    /// As [`Self::open_stream()`], and `UploadException` when the copy
    /// fails.
    pub fn as_http_file(&self) -> Result<&HttpUploadedFile> {
        self.load()?;
        Ok(&self.0.local.file)
    }

    /// `getPathname()`: the path of the local copy.
    ///
    /// # Errors
    ///
    /// As [`Self::as_http_file()`].
    pub fn get_pathname(&self) -> Result<&[u8]> {
        Ok(self.as_http_file()?.get_pathname())
    }

    /// `getRealPath()`; `None` is PHP's `false`.
    ///
    /// # Errors
    ///
    /// As [`Self::as_http_file()`].
    pub fn get_real_path(&self) -> Result<Option<Vec<u8>>> {
        Ok(self.as_http_file()?.get_real_path())
    }

    /// `getContent()`.
    ///
    /// # Errors
    ///
    /// As [`Self::as_http_file()`], and `HttpFoundation`'s `FileException`.
    pub fn get_content(&self) -> Result<Vec<u8>> {
        Ok(self.as_http_file()?.get_content()?)
    }

    /// `move($directory, $name)`.
    ///
    /// # Errors
    ///
    /// `HttpFoundation`'s `FileException` when the target cannot be written,
    /// and the errors of [`Self::open_stream()`].
    pub fn move_to(&self, directory: &[u8], name: Option<&[u8]>) -> Result<File> {
        if *self.0.local.is_loaded() {
            return Ok(self.0.local.file.move_to(directory, name)?);
        }
        let target = self.target_path(directory, name)?;
        let source = self.open_stream()?;
        let destination = fopen(&target, "w");
        let is_copied = copy_and_close(&source, destination.as_ref())?;
        if !is_copied {
            return Err(HttpError::new(
                Class::File,
                format!(
                    "Could not move the upload \"{}\" to \"{}\".",
                    self.get_id(),
                    String::from_utf8_lossy(&target)
                ),
            )
            .into());
        }
        fs::chmod(&target, 0o666 & !fs::umask());
        Ok(File::new(target, false)?)
    }

    /// `getTargetFile($directory, $name)` of `HttpFoundation`'s `File`.
    fn target_path(&self, directory: &[u8], name: Option<&[u8]>) -> Result<Vec<u8>> {
        let failed = |problem: &str, reason: &str| {
            HttpError::new(
                Class::File,
                format!(
                    "Unable to {problem} the \"{}\" directory{reason}.",
                    String::from_utf8_lossy(directory)
                ),
            )
        };
        if !is_dir(directory) && !fs::mkdir_recursive(directory, 0o777).value && !is_dir(directory)
        {
            let reason = if is_file(directory) {
                ": a similarly-named file exists"
            } else {
                ""
            };
            return Err(failed("create", reason).into());
        }
        if !fs::is_writable(directory) {
            return Err(failed("write in", "").into());
        }
        let separators: &[u8] = b"/\\";
        let end = directory
            .iter()
            .rposition(|byte| !separators.contains(byte))
            .map_or(0, |at| at + 1);
        let mut target = directory[..end].to_vec();
        target.extend(MAIN_SEPARATOR_STR.as_bytes());
        target.extend(name.map_or_else(|| self.0.local.file.get_basename().to_vec(), get_name));
        Ok(target)
    }

    /// `getClientOriginalName()`.
    #[must_use]
    pub fn get_client_original_name(&self) -> &PhpString {
        self.0.local.file.get_client_original_name()
    }

    /// `getClientOriginalExtension()`.
    #[must_use]
    pub fn get_client_original_extension(&self) -> PhpString {
        self.0.local.file.get_client_original_extension()
    }

    /// `getClientMimeType()`.
    #[must_use]
    pub fn get_client_mime_type(&self) -> &PhpString {
        self.0.local.file.get_client_mime_type()
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.0.arguments.id
    }

    /// `getUploaderName()`.
    #[must_use]
    pub fn get_uploader_name(&self) -> &str {
        &self.0.arguments.uploader
    }

    /// `getStoragePath()`: the path inside UX Upload's temporary storage.
    /// It is no permanent reference to the file.
    #[must_use]
    pub fn get_storage_path(&self) -> &str {
        &self.0.arguments.path
    }

    /// `getMimeType()`: the type found when the upload was completed,
    /// without a read of the file.
    #[must_use]
    pub fn get_mime_type(&self) -> &PhpString {
        self.get_client_mime_type()
    }

    /// `getSize()`.
    #[must_use]
    pub fn get_size(&self) -> i64 {
        self.0.arguments.size
    }

    /// `getCreatedAt()`.
    #[must_use]
    pub fn get_created_at(&self) -> &DateTimeImmutable {
        &self.0.arguments.created_at
    }

    /// `getExpiresAt()`.
    #[must_use]
    pub fn get_expires_at(&self) -> &DateTimeImmutable {
        &self.0.arguments.expires_at
    }

    /// `getChecksum()`.
    #[must_use]
    pub fn get_checksum(&self) -> Option<&str> {
        self.0.arguments.checksum.as_deref()
    }

    /// `getChecksumAlgorithm()`.
    #[must_use]
    pub fn get_checksum_algorithm(&self) -> Option<&str> {
        self.0.arguments.checksum_algorithm.as_deref()
    }

    /// `getOwnerId()`.
    #[must_use]
    pub fn get_owner_id(&self) -> Option<&str> {
        self.0.arguments.owner_id.as_deref()
    }

    /// `getTenantId()`.
    #[must_use]
    pub fn get_tenant_id(&self) -> Option<&str> {
        self.0.arguments.tenant_id.as_deref()
    }

    /// `getFieldName()`.
    #[must_use]
    pub fn get_field_name(&self) -> Option<&str> {
        self.0.arguments.field_name.as_deref()
    }

    /// `isExpired($now)`; `None` is the current time.
    #[must_use]
    pub fn is_expired(&self, now: Option<&DateTimeImmutable>) -> bool {
        let now = now.map_or_else(
            || instant(&DateTimeImmutable::now(date_default_timezone_get())),
            instant,
        );
        instant(self.get_expires_at()) <= now
    }

    /// `openStream()`: the temporary bytes as a stream. Only this method
    /// reads the storage.
    ///
    /// # Errors
    ///
    /// `UploadException` for an expired upload and for one without its
    /// storage, and what the storage throws.
    pub fn open_stream(&self) -> Result<Resource> {
        if self.is_expired(None) {
            return Err(Error::Upload(format!(
                "Completed upload \"{}\" has expired.",
                self.get_id()
            )));
        }
        self.access()?.open_stream(self.get_storage_path())
    }

    /// `delete()`: removes this temporary upload now. Without it, the
    /// cleanup removes the upload after its expiry.
    ///
    /// # Errors
    ///
    /// `UploadException` for an upload without its storage, and what the
    /// storage throws.
    pub fn delete(&self) -> Result<()> {
        self.access()?
            .delete(self.get_id(), self.get_storage_path())
    }

    fn access(&self) -> Result<&UploadedFileAccess> {
        self.0.arguments.access.as_ref().ok_or_else(|| {
            Error::Upload(format!(
                "Completed upload \"{}\" is detached from its temporary storage.",
                self.get_id()
            ))
        })
    }

    fn load(&self) -> Result<()> {
        let local = &self.0.local;
        let mut is_loaded = local.is_loaded();
        if *is_loaded {
            return Ok(());
        }
        let source = self.open_stream()?;
        let target = fopen(local.file.get_pathname(), "w");
        if !copy_and_close(&source, target.as_ref())? {
            return Err(Error::Upload(format!(
                "Unable to copy completed upload \"{}\" to a local file.",
                self.get_id()
            )));
        }
        *is_loaded = true;
        drop(is_loaded);
        Ok(())
    }

    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value>> {
        let text = |text: Option<&str>| Ok(nullable(text));
        Some(match name {
            "getid" => text(Some(self.get_id())),
            "getuploadername" => text(Some(self.get_uploader_name())),
            "getstoragepath" => text(Some(self.get_storage_path())),
            "getmimetype" => Ok(Value::String(self.get_mime_type().clone())),
            "getsize" => Ok(Value::Int(self.get_size())),
            "getcreatedat" => Ok(self.get_created_at().clone().object()),
            "getexpiresat" => Ok(self.get_expires_at().clone().object()),
            "getchecksum" => text(self.get_checksum()),
            "getchecksumalgorithm" => text(self.get_checksum_algorithm()),
            "getownerid" => text(self.get_owner_id()),
            "gettenantid" => text(self.get_tenant_id()),
            "getfieldname" => text(self.get_field_name()),
            "isexpired" => Ok(Value::Bool(
                self.is_expired(
                    arguments
                        .first()
                        .and_then(Value::as_object)
                        .and_then(|now| now.downcast_ref()),
                ),
            )),
            "openstream" => self.open_stream().map(Value::Resource),
            "delete" => self.delete().map(|()| Value::Null),
            "withmimetype" => self
                .with_mime_type(
                    arguments
                        .first()
                        .and_then(Value::to_php_string)
                        .unwrap_or_default(),
                )
                .map(Self::value),
            "getrealpath" => self
                .get_real_path()
                .map(|path| path.map_or(Value::Bool(false), Value::string)),
            "move" => {
                let text = |at: usize| arguments.get(at).and_then(Value::to_php_string);
                self.move_to(
                    text(0).unwrap_or_default().as_bytes(),
                    text(1)
                        .filter(|name| !name.is_empty())
                        .as_ref()
                        .map(PhpString::as_bytes),
                )
                .map(Value::new_object)
            }
            // These need the bytes; the parent's other methods do not.
            "getpathname" | "__tostring" | "getcontent" | "openfile" => match self.as_http_file() {
                Ok(file) => return Some(file.call_method(name, arguments)?.map_err(Error::from)),
                Err(error) => Err(error),
            },
            _ => return None,
        })
    }
}

/// The seconds and the microseconds of a date, which order it.
const fn instant(date: &DateTimeImmutable) -> (i64, u32) {
    (date.timestamp(), date.microsecond())
}

/// Copies `source` to `target` and closes both; `false` when there is no
/// target or the copy fails.
fn copy_and_close(source: &Resource, target: Option<&Resource>) -> Result<bool> {
    let copied = target.map_or(Ok(None), |target| {
        stream_copy_to_stream(source, target, None, 0)
    });
    fclose(source)?;
    if let Some(target) = target {
        fclose(target)?;
    }
    Ok(copied?.is_some())
}

const METHODS: &[&str] = &[
    "getId",
    "getUploaderName",
    "getStoragePath",
    "getCreatedAt",
    "getExpiresAt",
    "getChecksum",
    "getChecksumAlgorithm",
    "getOwnerId",
    "getTenantId",
    "getFieldName",
    "isExpired",
    "openStream",
    "delete",
    "withMimeType",
    "getRealPath",
    "move",
];

impl UploadedFile {
    /// `$this == $other`: the values of all properties. Two storages are
    /// equal when they are one object.
    fn has_equal_properties(&self, other: &Self) -> bool {
        let (a, b) = (&self.0.arguments, &other.0.arguments);
        a.id == b.id
            && a.uploader == b.uploader
            && a.path == b.path
            && a.original_name == b.original_name
            && a.mime_type == b.mime_type
            && a.size == b.size
            && a.created_at.compare_to(&b.created_at) == Some(Ordering::Equal)
            && a.expires_at.compare_to(&b.expires_at) == Some(Ordering::Equal)
            && a.checksum == b.checksum
            && a.checksum_algorithm == b.checksum_algorithm
            && a.owner_id == b.owner_id
            && a.tenant_id == b.tenant_id
            && a.field_name == b.field_name
            && match (&a.access, &b.access) {
                (Some(a), Some(b)) => a.has_same_storage(b),
                (None, None) => true,
                _ => false,
            }
            && *self.0.local.is_loaded() == *other.0.local.is_loaded()
    }
}

/// Declares the class and its parents, as PHP's autoloader does: the
/// validator reads their metadata when a form holds an upload.
fn declare_class() {
    let classes = [CLASS, uploaded_file::CLASS, file::CLASS, "SplFileInfo"];
    for (position, name) in classes.iter().enumerate() {
        if !class_table::class_exists(name) {
            let mut class = ClassInfo::new(name);
            let parents = &classes[position + 1..];
            class.parents = parents.iter().map(|&name| name.to_owned()).collect();
            class.interfaces = vec!["Stringable".to_owned()];
            class_table::declare_class(class);
        }
    }
}

impl PhpObject for UploadedFile {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
            || self.0.local.file.instance_of(class)
    }

    /// `__toString()`; `None` when the bytes cannot be read.
    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.get_pathname().ok()?.to_vec()))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = self.0.local.file.methods();
        methods.extend(METHODS.iter().map(|&method| method.to_owned()));
        methods
    }

    /// `==`: PHP compares the properties, the private ones too.
    fn compare_to(&self, other: &dyn PhpObject) -> Option<Ordering> {
        let other = other.downcast_ref::<Self>()?;
        Some(if self.has_equal_properties(other) {
            Ordering::Equal
        } else {
            Ordering::Greater
        })
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<StdResult<Value, Thrown>> {
        self.call(&name.to_ascii_lowercase(), arguments)
            .map_or_else(
                || self.0.local.file.call_method(name, arguments),
                |result| Some(result.map_err(|error| error.to_thrown())),
            )
    }
}

impl fmt::Debug for UploadedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("UploadedFile")
            .field(&self.0.arguments)
            .finish()
    }
}

/// `HttpFoundation`'s class, which this one extends in PHP.
pub const PARENT_CLASS: &str = uploaded_file::CLASS;
