//! Port of `UploadType`: a form field for temporary uploads.
//!
//! The view data is the JSON of the signed upload tokens. The other files of
//! this module have the submission (`submission`), the texts (`labels`) and
//! the help text (`help_text`).
//!
//! Upstream: symfony/ux-upload src/Form/UploadType.php

mod help_text;
mod labels;
mod submission;

use std::any::Any;
use std::fmt;
use std::result::Result as StdResult;
use std::sync::Arc;

use php_value::{Key, PhpArray, Thrown, Value, php_array};
use symfony_form::data_transformer_interface::DataTransformerInterface;
use symfony_form::exception::Error as FormError;
use symfony_form::extension::core::types::hidden_type;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_form::form_event::listener;
use symfony_form::form_events;
use symfony_form::form_interface::FormRef;
use symfony_form::form_type_interface::FormTypeInterface;
use symfony_form::form_view::FormViewRef;
use symfony_options_resolver::exception::{Class as OptionsErrorClass, Error as OptionsError};
use symfony_options_resolver::{AllowedValue, DefaultValue, OptionClosure, OptionsResolver};
use symfony_routing::url_generator::ReferenceType;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;
use symfony_translation_contracts::TranslatorInterface;

use self::labels::{Labels, STIMULUS_LABELS, VIEW_LABELS};
use self::submission::{SubmittedUploads, Transformer, drop_files_of_forged_request};
use crate::exception::{Error, Result};
use crate::php::nullable;
use crate::policy::UploadPolicySigner;
use crate::policy::upload_policy::matches_type;
use crate::security::{AnonymousUploads, UploadContext, UploadContextResolverInterface};
use crate::token::UploadTokenHandler;
use crate::uploader::Uploader;
use crate::uploader_interface::UploaderInterface;
use crate::uploader_locator::UploaderLocator;
use crate::url::UrlGenerator;
use crate::util::size_parser;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Upload\\Form\\UploadType";

/// The arguments of `new UploadType(…)`.
pub struct UploadTypeArguments {
    /// `$urlGenerator`.
    pub url_generator: Arc<dyn UrlGenerator>,
    /// `$tokenHandler`.
    pub token_handler: UploadTokenHandler,
    /// `$uploaders`.
    pub uploaders: Option<Arc<dyn UploaderLocator>>,
    /// `$translator`.
    pub translator: Option<Arc<dyn TranslatorInterface>>,
    /// `$csrfTokenManager`.
    pub csrf_token_manager: Option<Arc<dyn CsrfTokenManagerInterface>>,
    /// `$policySigner`.
    pub policy_signer: Option<UploadPolicySigner>,
    /// `$contextResolver`.
    pub context_resolver: Arc<dyn UploadContextResolverInterface>,
    /// `$allowAnonymous`.
    pub anonymous_uploads: AnonymousUploads,
}

/// `UploadType`.
#[derive(Clone)]
pub struct UploadType(Arc<Inner>);

struct Inner {
    services: UploadTypeArguments,
    submitted_uploads: SubmittedUploads,
}

impl UploadType {
    /// `new UploadType(…)`.
    #[must_use]
    pub fn new(arguments: UploadTypeArguments) -> Self {
        Self(Arc::new(Inner {
            services: arguments,
            submitted_uploads: SubmittedUploads::default(),
        }))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one line for each variable of the template"
    )]
    fn try_build_view(&self, view: &FormViewRef, form: &FormRef, options: &PhpArray) -> Result<()> {
        let services = &self.0.services;
        let options = Options(options);
        let uploader_name = options.text("uploader");
        let uploader = self.0.get_uploader(&uploader_name)?;
        let config = uploader.as_ref().map(|uploader| uploader.get_config());
        let mut allowed_types = options.allowed_types();
        if let Some(config) = config {
            if allowed_types.is_empty() {
                allowed_types.clone_from(&config.allowed_types);
            }
            for allowed_type in &allowed_types {
                if !is_type_allowed(allowed_type.as_bytes(), &config.allowed_types) {
                    return Err(Error::thrown(
                        OptionsErrorClass::InvalidOptions.name(),
                        format!(
                            "The \"allowed_types\" option \"{allowed_type}\" is not allowed by the \"{uploader_name}\" uploader policy."
                        ),
                    ));
                }
            }
        }
        let max_size = options.max_size()?;
        let max_files = options.max_files();
        let policy_token = services
            .policy_signer
            .as_ref()
            .map(|signer| {
                signer.issue(
                    &uploader_name,
                    max_size,
                    &allowed_types,
                    max_files,
                    Some(&get_field_name(form)),
                )
            })
            .transpose()?;
        let url = |route: &str| {
            services
                .url_generator
                .generate(route, PhpArray::new(), ReferenceType::AbsolutePath)
        };
        let (direct_url, init_url, remove_url) = (
            url("ux_upload_direct")?,
            url("ux_upload_init")?,
            url("ux_upload_remove")?,
        );
        let compression =
            options.is_enabled("compression") && config.is_none_or(|config| config.compression);
        if !matches!(form.get_view_data().map_err(form_thrown)?, Value::String(_)) {
            // The files came without JavaScript. The page shows the stored
            // uploads and never the submitted objects.
            let data = form.get_data().map_err(form_thrown)?;
            let value = self.0.to_submitted_value(&data, options.is_multiple())?;
            view.set_var("value", value.map_or_else(|| Value::from(""), Value::from));
        }
        let labels = Labels(services.translator.as_deref());
        let types = Value::Array(PhpArray::list(
            allowed_types.iter().map(|name| Value::from(name.as_str())),
        ));
        let help_text = match options.get("help_text") {
            Value::Null => Value::from(help_text::generate(
                &labels,
                max_size,
                &allowed_types,
                max_files,
            )?),
            help_text => help_text,
        };
        for (name, value) in [
            ("max_size", Value::Int(max_size)),
            ("max_files", Value::Int(max_files)),
            ("allowed_types", types.clone()),
            ("compression", Value::Bool(compression)),
            ("multiple", options.get("multiple")),
            ("help_text", help_text),
            ("auto_upload", options.get("auto_upload")),
            ("show_preview", options.get("show_preview")),
            ("layout", options.get("layout")),
            ("uploader", Value::from(uploader_name.as_str())),
            ("upload_attr", options.get("widget_attr")),
        ] {
            view.set_var(name, value);
        }
        let csrf_token = services
            .csrf_token_manager
            .as_ref()
            .map(|manager| manager.get_token("ux_upload"))
            .transpose()?;
        let mut stimulus_values = php_array! {
            "directUrl" => direct_url,
            "chunkSize" => config.map_or(5 * 1024 * 1024, |config| config.chunk_size),
            "initUrl" => init_url,
            "removeUrl" => remove_url,
            "csrfToken" => csrf_token.map_or(Value::Null, |token| Value::from(token.get_value())),
            "maxSize" => max_size,
            "maxFiles" => max_files,
            "allowedTypes" => types,
            "compression" => compression,
            "multiple" => options.get("multiple"),
            "required" => options.is_enabled("required"),
            "autoUpload" => options.get("auto_upload"),
            "showPreview" => options.get("show_preview"),
            "uploader" => uploader_name.as_str(),
            "integrityAlgorithm" => config
                .map_or("sha256", |config| config.integrity_algorithm.as_str()),
            "policyToken" => nullable(policy_token.as_deref()),
        };
        for (name, id) in STIMULUS_LABELS {
            stimulus_values.insert(name, labels.trans(id, &PhpArray::new())?);
        }
        view.set_var("stimulus_values", Value::Array(stimulus_values));
        for (name, id) in VIEW_LABELS {
            view.set_var(name, labels.trans(id, &PhpArray::new())?);
        }
        Ok(())
    }

    fn configure(&self, resolver: &OptionsResolver) -> StdResult<(), OptionsError> {
        resolver.set_defaults([
            ("uploader", DefaultValue::from("default")),
            ("max_size", DefaultValue::from(Value::Null)),
            ("max_files", DefaultValue::from(Value::Null)),
            ("allowed_types", DefaultValue::from(PhpArray::new())),
            ("help_text", DefaultValue::from(Value::Null)),
            ("auto_upload", DefaultValue::from(true)),
            ("show_preview", DefaultValue::from(false)),
            ("layout", DefaultValue::from("compact")),
            ("compression", DefaultValue::from(false)),
            ("multiple", DefaultValue::from(false)),
            ("widget_attr", DefaultValue::from(PhpArray::new())),
            ("required", DefaultValue::from(true)),
            // The view data is the signed token, not the file, so the
            // `data_class` of `FileType` does not apply.
            ("data_class", DefaultValue::from(Value::Null)),
            ("error_bubbling", DefaultValue::from(false)),
            ("allow_file_upload", DefaultValue::from(true)),
            (
                "invalid_message",
                DefaultValue::from("The uploaded file reference is invalid or has expired."),
            ),
        ])?;
        let inner = Arc::clone(&self.0);
        resolver.set_normalizer(
            "max_size",
            OptionClosure::new(move |options, max_size| {
                inner
                    .normalize_max_size(&options.offset_get("uploader")?, max_size)
                    .map_err(|error| options_error(&error))
            }),
        )?;
        resolver.set_allowed_types("uploader", "string")?;
        resolver.set_allowed_types("max_size", ["string", "null"])?;
        resolver.set_allowed_types("max_files", ["int", "null"])?;
        resolver.set_allowed_types("allowed_types", "array")?;
        resolver.set_allowed_types("help_text", ["string", "null"])?;
        resolver.set_allowed_types("auto_upload", "bool")?;
        resolver.set_allowed_types("show_preview", "bool")?;
        resolver.set_allowed_types("layout", "string")?;
        resolver.set_allowed_values(
            "layout",
            ["compact", "dropzone"].map(|layout| AllowedValue::Value(Value::from(layout))),
        )?;
        resolver.set_allowed_types("compression", "bool")?;
        resolver.set_allowed_types("multiple", "bool")?;
        resolver.set_allowed_types("widget_attr", "array")?;
        resolver.set_allowed_values(
            "max_files",
            AllowedValue::closure(|max_files| {
                Ok(!matches!(max_files, Value::Int(max_files) if *max_files < 1))
            }),
        )?;
        // 0 is no limit: the default of a field for several files.
        resolver.set_normalizer(
            "max_files",
            OptionClosure::new(|options, max_files| {
                Ok(if !max_files.is_null() {
                    max_files
                } else if options.offset_get("multiple")?.is_truthy() {
                    Value::Int(0)
                } else {
                    Value::Int(1)
                })
            }),
        )?;
        Ok(())
    }
}

impl Inner {
    /// The normalizer of `max_size`: the field cannot take more than the
    /// uploader.
    fn normalize_max_size(&self, uploader: &Value, max_size: Value) -> Result<Value> {
        let name = text(uploader);
        let uploader = self.get_uploader(&name)?;
        let limit = uploader
            .as_ref()
            .map_or(Uploader::DEFAULT_MAX_SIZE, |uploader| {
                uploader.get_config().max_size
            });
        if max_size.is_null() {
            return Ok(Value::from(limit.to_string()));
        }
        let parsed = size_parser::parse(&max_size)?;
        if uploader.is_some() && limit > 0 && (parsed == 0 || parsed > limit) {
            return Err(Error::thrown(
                OptionsErrorClass::InvalidOptions.name(),
                format!(
                    "The \"max_size\" option cannot exceed the \"{name}\" uploader limit of {limit} bytes."
                ),
            ));
        }
        Ok(max_size)
    }

    fn get_upload_context(&self, field_name: Option<&str>) -> Result<UploadContext> {
        Ok(UploadContext {
            field_name: field_name.map(ToOwned::to_owned),
            ..self.services.context_resolver.resolve()?
        })
    }

    fn get_uploader(&self, name: &str) -> Result<Option<Arc<dyn UploaderInterface>>> {
        self.services
            .uploaders
            .as_ref()
            .map_or(Ok(None), |uploaders| uploaders.find(name))
    }
}

/// The options of a field, after their normalization.
#[derive(Clone, Copy)]
struct Options<'a>(&'a PhpArray);

impl Options<'_> {
    fn get(self, name: &str) -> Value {
        self.0.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
    }

    fn text(self, name: &str) -> String {
        text(&self.get(name))
    }

    fn is_enabled(self, name: &str) -> bool {
        self.get(name).is_truthy()
    }

    fn is_multiple(self) -> bool {
        self.is_enabled("multiple")
    }

    fn max_files(self) -> i64 {
        match self.get("max_files") {
            Value::Int(max_files) => max_files,
            _ => 0,
        }
    }

    fn max_size(self) -> Result<i64> {
        size_parser::parse(&self.get("max_size"))
    }

    fn allowed_types(self) -> Vec<String> {
        match self.get("allowed_types") {
            Value::Array(types) => types.values().map(text).collect(),
            _ => Vec::new(),
        }
    }
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// `isTypeRestrictionAllowed($formType, $uploaderTypes)`.
fn is_type_allowed(mime_type: &[u8], allowed: &[String]) -> bool {
    allowed.is_empty() || matches_type(allowed, mime_type)
}

/// `getFieldName($form)`: the path of the field, with a `*` for each index
/// of a collection. The row that JavaScript makes from the prototype has
/// then the same name as the row that is submitted.
fn get_field_name(form: &FormRef) -> String {
    let mut names = Vec::new();
    let mut current = Some(Arc::clone(form));
    while let Some(form) = current {
        let name = form.get_name();
        if is_index(&name) {
            names.push("*".to_owned());
        } else if !name.is_empty() {
            names.push(name);
        }
        current = form.get_parent();
    }
    names.reverse();
    names.join(".")
}

/// `/^(?:\d+|__\w+__)$/`: a number or a prototype name.
fn is_index(name: &str) -> bool {
    let is_word = |name: &str| {
        name.bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    };
    let is_number = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit());
    is_number || (name.len() > 4 && name.starts_with("__") && name.ends_with("__") && is_word(name))
}

fn form_thrown(error: FormError) -> Error {
    Error::Other(Arc::new(error))
}

/// An error out of the form type.
fn form_error(error: &Error) -> FormError {
    if let Error::Other(other) = error
        && let Some(error) = other.downcast_ref::<FormError>()
    {
        return error.clone();
    }
    FormError::php(error.to_thrown())
}

fn options_error(error: &Error) -> OptionsError {
    let thrown = error.to_thrown();
    if thrown.class == OptionsErrorClass::InvalidOptions.name() {
        OptionsError::new(OptionsErrorClass::InvalidOptions, thrown.message)
    } else {
        OptionsError::other(thrown.class, thrown.message)
    }
}

impl FormTypeInterface for UploadType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn get_parent(&self) -> Option<String> {
        Some(hidden_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "ux_upload".to_owned()
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> StdResult<(), FormError> {
        self.configure(resolver).map_err(|error| {
            FormError::php(Thrown::new(
                error.class().name(),
                error.message().clone(),
                0,
            ))
        })
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> StdResult<(), FormError> {
        let transformer = Arc::new(Transformer::new(
            Arc::clone(&self.0),
            options.clone(),
            builder.get_name(),
        ));
        let shared = Arc::clone(&transformer);
        builder.add_event_listener(
            form_events::PRE_SET_DATA,
            listener(move |event| {
                shared.set_field_name(event.get_form());
                Ok(())
            }),
            0,
        )?;
        let shared = Arc::clone(&transformer);
        builder.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(move |event| {
                shared.set_field_name(event.get_form());
                shared.set_root(&event.get_form().get_root());
                Ok(())
            }),
            0,
        )?;
        builder.add_model_transformer(transformer as Arc<dyn DataTransformerInterface>, false)?;
        // The CSRF listener of the root form runs before its fields are
        // submitted.
        builder.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(drop_files_of_forged_request),
            0,
        )
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> StdResult<(), FormError> {
        self.try_build_view(view, form, options)
            .map_err(|error| form_error(&error))
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        _form: &FormRef,
        _options: &PhpArray,
    ) -> StdResult<(), FormError> {
        view.set_var("multipart", Value::Bool(true));
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl fmt::Debug for UploadType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadType").finish_non_exhaustive()
    }
}
