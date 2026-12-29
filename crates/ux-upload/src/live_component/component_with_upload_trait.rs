//! Port of `ComponentWithUploadTrait`: puts a completed upload in a prop of
//! a live component.
//!
//! The browser uploads the file and calls `applyUpload()` with the signed
//! token of the upload. The prop has the token, and `getUpload()` gives its
//! file. The attributes of the trait (`#[LiveAction]`, `#[LiveArg]` and
//! `#[Required]`) are class metadata: [`with_trait_attributes`] adds them to
//! the class of a component.
//!
//! Upstream: symfony/ux-upload src/LiveComponent/ComponentWithUploadTrait.php

use php_value::reflection::{MethodInfo, ParameterInfo};
use symfony_ux_live_component::attribute::live_arg::LiveArg;
use symfony_ux_live_component::attribute::{LiveComponentClass, MethodAttribute};

use super::UploadTarget;
use super::upload_target::CLASS as UPLOAD_TARGET;
use crate::exception::{Error, Result};
use crate::token::UploadTokenHandler;
use crate::upload::UploadedFile;

const LIVE_PROP: &str = "Symfony\\UX\\LiveComponent\\Attribute\\LiveProp";

const LIVE_ACTIONS: [(&str, &[&str]); 2] = [
    ("applyUpload", &["property", "token"]),
    ("clearUpload", &["property"]),
];

/// The class of a component, with its `#[UploadTarget]` attributes.
#[derive(Debug, Clone)]
pub struct UploadComponentClass {
    name: String,
    targets: Vec<(String, UploadTarget)>,
}

impl UploadComponentClass {
    /// `uploadTargets()`: checks the properties that have the attribute.
    ///
    /// # Errors
    ///
    /// `\LogicException` for a target that is not a `?string` with
    /// `#[LiveProp]`.
    pub fn new(
        class: &LiveComponentClass,
        attributes: Vec<(String, UploadTarget)>,
    ) -> Result<Self> {
        let name = &class.info.name;
        for (property, _) in &attributes {
            let error = |reason: String| {
                Err(Error::thrown(
                    "LogicException",
                    format!("Upload target property \"{name}::${property}\" must {reason}."),
                ))
            };
            let is_nullable_string = class
                .info
                .get_property(property)
                .and_then(|property| property.ty.as_ref())
                .is_some_and(|type_| type_.name() == Some("string") && type_.allows_null());
            if !is_nullable_string {
                return error("have the \"?string\" type".to_owned());
            }
            if !class.live_props.iter().any(|(name, _)| name == property) {
                return error(format!("also carry the #[{LIVE_PROP}] attribute"));
            }
        }
        Ok(Self {
            name: name.clone(),
            targets: attributes,
        })
    }

    /// `uploadTarget($property)`.
    fn upload_target(&self, property: &str) -> Result<&UploadTarget> {
        self.targets
            .iter()
            .find(|(name, _)| name == property)
            .map(|(_, target)| target)
            .ok_or_else(|| {
                Error::php_invalid_argument(&format!(
                    "Property \"{property}\" is not an upload target on \"{}\". Add the #[{UPLOAD_TARGET}] attribute to the #[LiveProp] that should receive uploads.",
                    self.name
                ))
            })
    }
}

/// `trait ComponentWithUploadTrait`.
pub trait ComponentWithUploadTrait {
    /// `static::class`, with its upload targets.
    ///
    /// # Errors
    ///
    /// What [`UploadComponentClass::new()`] gives.
    fn upload_component_class(&self) -> Result<&UploadComponentClass>;

    /// The handler that the container gave to `setUploadTokenHandler()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for a property that is not initialized.
    fn upload_token_handler(&self) -> Result<&UploadTokenHandler>;

    /// `$this->$property`: the token of the upload target `property`.
    fn upload_token(&self, property: &str) -> Option<String>;

    /// `$this->$property = $token`.
    fn set_upload_token(&mut self, property: &str, token: Option<String>);

    /// `applyUpload($property, $token)`: puts the token of a completed
    /// upload in the prop. A token that is not valid for it is ignored.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` for a property that is not a target, and
    /// what the token handler throws.
    fn apply_upload(&mut self, property: &str, token: &str) -> Result<()> {
        if self.resolve_upload(property, Some(token))?.is_some() {
            self.set_upload_token(property, Some(token.to_owned()));
        }
        Ok(())
    }

    /// `clearUpload($property)`: empties the prop and deletes its upload.
    ///
    /// # Errors
    ///
    /// As [`Self::apply_upload()`].
    fn clear_upload(&mut self, property: &str) -> Result<()> {
        if let Some(upload) = self.get_upload(property)? {
            upload.delete()?;
        }
        self.set_upload_token(property, None);
        Ok(())
    }

    /// `getUpload($property)`: the upload of the prop; `None` when the prop
    /// is empty or its token is not valid now.
    ///
    /// # Errors
    ///
    /// As [`Self::apply_upload()`].
    fn get_upload(&self, property: &str) -> Result<Option<UploadedFile>> {
        self.resolve_upload(property, self.upload_token(property).as_deref())
    }

    /// The upload of `token`, when the target `property` accepts it.
    ///
    /// # Errors
    ///
    /// As [`Self::apply_upload()`].
    fn resolve_upload(&self, property: &str, token: Option<&str>) -> Result<Option<UploadedFile>> {
        let target = self.upload_component_class()?.upload_target(property)?;
        let Some(token) = token else {
            return Ok(None);
        };
        self.upload_token_handler()?.resolve_for_live_target(
            Some(token.as_bytes()),
            target.uploader(),
            target.field(),
        )
    }
}

/// The class of a component with the methods of the trait and their
/// attributes.
#[must_use]
pub fn with_trait_attributes(mut class: LiveComponentClass) -> LiveComponentClass {
    class.info = class.info.method(
        MethodInfo::new("setUploadTokenHandler")
            .parameter(
                ParameterInfo::new("uploadTokenHandler")
                    .typed("Symfony\\UX\\Upload\\Token\\UploadTokenHandler"),
            )
            .returns("void"),
    );
    for (name, parameters) in LIVE_ACTIONS {
        let mut method = MethodInfo::new(name).returns("void");
        for parameter in parameters {
            method = method.parameter(ParameterInfo::new(parameter).typed("string"));
        }
        class.info = class.info.method(method);
        class = class.with(name, MethodAttribute::LiveAction);
        for parameter in parameters {
            class = class.live_arg(name, parameter, LiveArg::new(None));
        }
    }
    class
}
