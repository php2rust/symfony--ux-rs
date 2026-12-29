//! Port of `UploadContext`: the owner, the tenant and the field of an upload.
//!
//! Upstream: symfony/ux-upload src/Security/UploadContext.php

use php_value::PhpArray;

use crate::php::{get_text, hash_equals, sha256};

/// `UploadContext`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadContext {
    /// `$ownerId`.
    pub owner_id: Option<String>,
    /// `$tenantId`.
    pub tenant_id: Option<String>,
    /// `$fieldName`.
    pub field_name: Option<String>,
}

impl UploadContext {
    /// `new UploadContext($ownerId, $tenantId, $fieldName)`.
    #[must_use]
    pub fn new(owner_id: Option<&str>, tenant_id: Option<&str>, field_name: Option<&str>) -> Self {
        Self {
            owner_id: owner_id.map(ToOwned::to_owned),
            tenant_id: tenant_id.map(ToOwned::to_owned),
            field_name: field_name.map(ToOwned::to_owned),
        }
    }

    /// The context in the metadata of a session: its string values under
    /// `ownerId`, `tenantId` and `field`.
    pub(crate) fn from_metadata(metadata: &PhpArray) -> Self {
        Self {
            owner_id: get_text(metadata, "ownerId"),
            tenant_id: get_text(metadata, "tenantId"),
            field_name: get_text(metadata, "field"),
        }
    }

    /// `getOwnerId()`.
    #[must_use]
    pub fn get_owner_id(&self) -> Option<&str> {
        self.owner_id.as_deref()
    }

    /// `getTenantId()`.
    #[must_use]
    pub fn get_tenant_id(&self) -> Option<&str> {
        self.tenant_id.as_deref()
    }

    /// `getFieldName()`.
    #[must_use]
    pub fn get_field_name(&self) -> Option<&str> {
        self.field_name.as_deref()
    }

    /// `matches($ownerId, $tenantId, $fieldName)`.
    #[must_use]
    pub fn matches(
        &self,
        owner_id: Option<&str>,
        tenant_id: Option<&str>,
        field_name: Option<&str>,
    ) -> bool {
        equals(self.get_owner_id(), owner_id)
            && equals(self.get_tenant_id(), tenant_id)
            && equals(self.get_field_name(), field_name)
    }

    /// Whether the context has no owner and no tenant.
    pub(crate) const fn is_anonymous(&self) -> bool {
        self.owner_id.is_none() && self.tenant_id.is_none()
    }

    /// `fingerprint()`: identifies the owner and the tenant, whatever the
    /// field.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        sha256(
            format!(
                "{}\0{}",
                self.get_owner_id().unwrap_or_default(),
                self.get_tenant_id().unwrap_or_default()
            )
            .as_bytes(),
        )
    }
}

fn equals(expected: Option<&str>, actual: Option<&str>) -> bool {
    expected.map_or_else(
        || actual.is_none(),
        |expected| hash_equals(expected.as_bytes(), actual.unwrap_or_default().as_bytes()),
    )
}
