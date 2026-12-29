//! Port of `UploadTokenHandler`: signs the metadata of a completed upload
//! without a read of the stored bytes.
//!
//! Upstream: symfony/ux-upload src/Token/UploadTokenHandler.php

use std::fmt;
use std::sync::Arc;

use php_value::clock::time;
use php_value::datetime::{DateTimeImmutable, date_default_timezone_get};
use php_value::{PhpArray, Value, php_array};
use symfony_http_foundation::uri_signer::UriSigner;

use super::{Kind, check, is_string_map, nullable_string, sign};
use crate::exception::{Error, Result};
use crate::php::{get_string, hash_equals, intval};
use crate::security::{
    AnonymousUploadContextResolver, UploadContext, UploadContextResolverInterface,
};
use crate::storage::CompletedPrefix;
use crate::upload::{UploadedFile, UploadedFileAccess, UploadedFileArguments};

const MAX_TOKEN_LENGTH: usize = 8192;

/// `UploadTokenHandler`.
#[derive(Clone)]
pub struct UploadTokenHandler {
    signer: Arc<UriSigner>,
    access: UploadedFileAccess,
    ttl: i64,
    context_resolver: Arc<dyn UploadContextResolverInterface>,
    completed_prefix: CompletedPrefix,
}

impl UploadTokenHandler {
    /// The default `$ttl`, in seconds.
    pub const DEFAULT_TTL: i64 = 86_400;

    /// `new UploadTokenHandler($signer, $access, $ttl, $contextResolver,
    /// $completedPrefix)`; `None` is the default of a parameter.
    ///
    /// # Errors
    ///
    /// PHP's `\InvalidArgumentException` for a prefix that is not a
    /// relative path inside the storage, and for a TTL below 1.
    pub fn new(
        signer: Arc<UriSigner>,
        access: impl Into<UploadedFileAccess>,
        ttl: Option<i64>,
        context_resolver: Option<Arc<dyn UploadContextResolverInterface>>,
        completed_prefix: Option<&str>,
    ) -> Result<Self> {
        let completed_prefix = CompletedPrefix::new(completed_prefix)?;
        let ttl = ttl.unwrap_or(Self::DEFAULT_TTL);
        if ttl < 1 {
            return Err(Error::php_invalid_argument(
                "The upload token TTL must be greater than zero.",
            ));
        }
        Ok(Self {
            signer,
            access: access.into(),
            ttl,
            context_resolver: context_resolver
                .unwrap_or_else(|| Arc::new(AnonymousUploadContextResolver)),
            completed_prefix,
        })
    }

    /// `generate($upload, $context)`.
    ///
    /// # Errors
    ///
    /// `UploadException` for an upload of another context, or for a path
    /// outside the temporary storage.
    pub fn generate(
        &self,
        upload: &UploadedFile,
        context: Option<&UploadContext>,
    ) -> Result<String> {
        let resolved;
        let context = if let Some(context) = context {
            context
        } else {
            resolved = self.context_resolver.resolve()?;
            &resolved
        };
        if !context.matches(
            upload.get_owner_id(),
            upload.get_tenant_id(),
            upload.get_field_name(),
        ) {
            return Err(Error::Upload(
                "Cannot issue a token for a completed upload owned by another upload context."
                    .to_owned(),
            ));
        }
        let path = upload.get_storage_path();
        if !self.is_temporary_path(path) {
            return Err(Error::Upload(format!(
                "Completed upload path \"{path}\" is outside UX Upload temporary storage."
            )));
        }
        let expires_at = upload.get_expires_at().timestamp();
        let token_expires_at = expires_at.min(time() + self.ttl);
        let mut payload = php_array! {
            "k" => Kind::Upload.as_str(),
            "i" => upload.get_id(),
            "u" => upload.get_uploader_name(),
            "p" => path,
            "f" => upload.get_client_original_name().clone(),
            "m" => upload.get_mime_type().clone(),
            "s" => upload.get_size(),
            "c" => upload.get_created_at().timestamp(),
            "e" => expires_at,
            "x" => token_expires_at,
        };
        for (key, value) in [
            ("h", upload.get_checksum()),
            ("a", upload.get_checksum_algorithm()),
            ("o", upload.get_owner_id()),
            ("t", upload.get_tenant_id()),
            ("d", upload.get_field_name()),
        ] {
            if let Some(value) = value {
                payload.insert(key, Value::from(value));
            }
        }
        sign(&self.signer, &payload, token_expires_at)
    }

    /// `resolve($token, $context)`: the upload of a token that is valid in
    /// the context, or `None`.
    ///
    /// # Errors
    ///
    /// What the signer and the context resolver throw.
    pub fn resolve(
        &self,
        token: Option<&[u8]>,
        context: Option<&UploadContext>,
    ) -> Result<Option<UploadedFile>> {
        self.resolve_token(token, context, Field::OfContext)
    }

    /// `resolveForLiveTarget($token, $uploader, $fieldName)`: the upload of
    /// a token for a target outside a form. The allow-list of a Live
    /// Component's `#[UploadTarget]` replaces the field of the form; the
    /// owner and the tenant must still be the same. An upload without a
    /// field gives `None`, because no field applied its limits to it.
    ///
    /// # Errors
    ///
    /// What the signer and the context resolver throw.
    pub fn resolve_for_live_target(
        &self,
        token: Option<&[u8]>,
        uploader: Option<&str>,
        field_name: Option<&str>,
    ) -> Result<Option<UploadedFile>> {
        let same = |expected: Option<&str>, actual: &str| {
            expected.is_none_or(|expected| hash_equals(expected.as_bytes(), actual.as_bytes()))
        };
        Ok(self
            .resolve_token(token, None, Field::Any)?
            .filter(|upload| {
                upload.get_field_name().is_some_and(|field| {
                    same(uploader, upload.get_uploader_name()) && same(field_name, field)
                })
            }))
    }

    fn resolve_token(
        &self,
        token: Option<&[u8]>,
        context: Option<&UploadContext>,
        field: Field,
    ) -> Result<Option<UploadedFile>> {
        let Some(payload) = check(&self.signer, token.unwrap_or_default(), MAX_TOKEN_LENGTH)?
        else {
            return Ok(None);
        };
        if !is_string_map(&payload) || !has_required_payload(&payload) {
            return Ok(None);
        }
        let number =
            |key: &str| get_string(&payload, key).map_or(0, |value| intval(value.as_bytes()));
        let expires_at = number("e");
        if expires_at < time() || number("x") < time() {
            return Ok(None);
        }
        let text = |key: &str| nullable_string(&payload, key);
        let (Some(path), Some(id), Some(uploader)) = (text("p"), text("i"), text("u")) else {
            return Ok(None);
        };
        if !self.is_temporary_path(&path) {
            return Ok(None);
        }
        let (owner_id, tenant_id, field_name) = (text("o"), text("t"), text("d"));
        let mut context = match context {
            Some(context) => context.clone(),
            None => self.context_resolver.resolve()?,
        };
        if field == Field::Any {
            context.field_name.clone_from(&field_name);
        }
        if !context.matches(
            owner_id.as_deref(),
            tenant_id.as_deref(),
            field_name.as_deref(),
        ) {
            return Ok(None);
        }
        let (checksum, checksum_algorithm) = (text("h"), text("a"));
        if checksum.is_some() != checksum_algorithm.is_some() {
            return Ok(None);
        }
        let bytes = |key: &str| get_string(&payload, key).cloned().unwrap_or_default();
        Ok(UploadedFile::new(UploadedFileArguments {
            id,
            uploader,
            path,
            original_name: bytes("f"),
            mime_type: bytes("m"),
            size: number("s"),
            created_at: at(number("c")),
            expires_at: at(expires_at),
            checksum,
            checksum_algorithm,
            owner_id,
            tenant_id,
            field_name,
            access: Some(self.access.clone()),
        })
        .ok())
    }

    fn is_temporary_path(&self, path: &str) -> bool {
        let Some(rest) = path
            .strip_prefix(self.completed_prefix.trimmed())
            .and_then(|rest| rest.strip_prefix('/'))
        else {
            return false;
        };
        // Flysystem reads "\" as a separator too.
        !path.contains('\0')
            && rest
                .split(['/', '\\'])
                .all(|segment| !matches!(segment, "" | "." | ".."))
    }
}

/// Which field an upload may be of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    /// The field of the context.
    OfContext,
    /// Any field.
    Any,
}

/// `new \DateTimeImmutable()->setTimestamp($timestamp)`.
pub(crate) fn at(timestamp: i64) -> DateTimeImmutable {
    DateTimeImmutable::from_timestamp(timestamp, 0, date_default_timezone_get())
}

fn has_required_payload(payload: &PhpArray) -> bool {
    let is_set = |key: &&str| get_string(payload, key).is_some_and(|value| !value.is_empty());
    let is_number = |key: &&str| {
        get_string(payload, key)
            .is_some_and(|value| value.as_bytes().iter().all(u8::is_ascii_digit))
    };
    Kind::Upload.is_kind_of(payload)
        && ["i", "u", "p", "f", "m", "s", "c", "e", "x"]
            .iter()
            .all(is_set)
        && ["s", "c", "e", "x"].iter().all(is_number)
}

impl fmt::Debug for UploadTokenHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadTokenHandler")
            .field("ttl", &self.ttl)
            .field("completed_prefix", &self.completed_prefix)
            .finish_non_exhaustive()
    }
}
