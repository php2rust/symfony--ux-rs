//! Port of `ComponentWithUploadTraitTest`.
//!
//! Upstream: symfony/ux-upload tests/LiveComponent/ComponentWithUploadTraitTest.php

use std::sync::Arc;

use php_value::reflection::{ClassInfo, PropertyInfo, Visibility};
use rstest::{fixture, rstest};
use symfony_ux_live_component::attribute::LiveComponentClass;
use symfony_ux_live_component::attribute::live_prop::LiveProp;
use symfony_ux_upload::exception::{Error, Result};
use symfony_ux_upload::live_component::component_with_upload_trait::UploadComponentClass;
use symfony_ux_upload::live_component::{ComponentWithUploadTrait, UploadTarget};
use symfony_ux_upload::security::UploadContext;
use symfony_ux_upload::storage::{InMemoryStorage, StorageInterface};
use symfony_ux_upload::test::{TestUploadContextResolver, UploadedFileFactory};
use symfony_ux_upload::token::UploadTokenHandler;
use symfony_ux_upload::upload::UploadedFile;

use crate::helpers::uri_signer;

/// The anonymous component class: `#[UploadTarget] private $file`.
struct Component {
    class: Result<UploadComponentClass>,
    handler: UploadTokenHandler,
    file: Option<String>,
}

impl Component {
    /// `type_` is the type of `$file`, `is_live_prop` tells that it has
    /// `#[LiveProp]`, and `target` is its `#[UploadTarget]`.
    fn new(
        handler: UploadTokenHandler,
        type_: &str,
        is_live_prop: bool,
        target: Option<UploadTarget>,
    ) -> Self {
        let property = PropertyInfo::new("file")
            .typed(type_)
            .visibility(Visibility::Private);
        let mut class =
            LiveComponentClass::new(ClassInfo::new("App\\Component").property(property));
        if is_live_prop {
            class = class.live_prop("file", LiveProp::default());
        }
        let targets = target.into_iter().map(|target| ("file".to_owned(), target));
        Self {
            class: UploadComponentClass::new(&class, targets.collect()),
            handler,
            file: None,
        }
    }

    /// `#[LiveProp] #[UploadTarget($uploader, $field)] private ?string $file`.
    fn with_target(handler: UploadTokenHandler, uploader: &str, field: Option<&str>) -> Self {
        let target = UploadTarget::new(Some(uploader), field).unwrap();
        Self::new(handler, "?string", true, Some(target))
    }

    fn upload(&self) -> Option<UploadedFile> {
        self.get_upload("file").unwrap()
    }
}

impl ComponentWithUploadTrait for Component {
    fn upload_component_class(&self) -> Result<&UploadComponentClass> {
        self.class
            .as_ref()
            .map_err(|error| error.to_thrown().into())
    }

    fn upload_token_handler(&self) -> Result<&UploadTokenHandler> {
        Ok(&self.handler)
    }

    fn upload_token(&self, _property: &str) -> Option<String> {
        self.file.clone()
    }

    fn set_upload_token(&mut self, _property: &str, token: Option<String>) {
        self.file = token;
    }
}

#[fixture]
fn storage() -> Arc<InMemoryStorage> {
    Arc::new(InMemoryStorage::new(None).unwrap())
}

fn handler(storage: Arc<InMemoryStorage>, context: Option<UploadContext>) -> UploadTokenHandler {
    let storage: Arc<dyn StorageInterface> = storage;
    let resolver = context.map(|context| Arc::new(TestUploadContextResolver::new(context)) as _);
    UploadTokenHandler::new(uri_signer("secret"), storage, None, resolver, None).unwrap()
}

fn factory(uploader: &str, field_name: &str) -> UploadedFileFactory {
    UploadedFileFactory {
        uploader: uploader.to_owned(),
        field_name: Some(field_name.to_owned()),
        ..UploadedFileFactory::default()
    }
}

/// `$component->applyUpload('file', 'invalid')`.
fn apply_invalid(component: &mut Component) -> Error {
    component.apply_upload("file", "invalid").unwrap_err()
}

#[track_caller]
fn assert_logic_exception(error: &Error, message: &str) {
    assert_eq!(error.class(), Some("LogicException"));
    assert!(error.message().contains(message), "{error}");
}

#[rstest]
fn testResolveAndClearDeletesCompletedTemporaryUpload(storage: Arc<InMemoryStorage>) {
    let factory = UploadedFileFactory {
        owner_id: Some("user-1".to_owned()),
        tenant_id: Some("tenant-1".to_owned()),
        ..factory("avatar", "profile.photo")
    };
    let upload = factory.create(Some(storage.clone()), b"data").unwrap();
    let resolved = UploadContext::new(Some("user-1"), Some("tenant-1"), None);
    let handler = handler(storage.clone(), Some(resolved));
    let mut component = Component::with_target(handler, "avatar", None);

    let context = UploadContext::new(Some("user-1"), Some("tenant-1"), Some("profile.photo"));
    let token = component.handler.generate(&upload, Some(&context)).unwrap();
    component.apply_upload("file", &token).unwrap();
    assert_eq!(component.upload().unwrap().get_id(), upload.get_id());

    component.clear_upload("file").unwrap();
    assert!(component.upload().is_none());
    assert!(!storage.exists(upload.get_storage_path()).unwrap());
}

#[rstest]
fn testUploaderRestrictionRejectsAValidTokenFromAnotherUploader(storage: Arc<InMemoryStorage>) {
    let factory = factory("documents", "profile.photo");
    let upload = factory.create(Some(storage.clone()), b"data").unwrap();
    let mut component = Component::with_target(handler(storage, None), "avatar", None);

    let context = UploadContext::new(None, None, Some("profile.photo"));
    let token = component.handler.generate(&upload, Some(&context)).unwrap();
    component.apply_upload("file", &token).unwrap();

    assert!(component.upload().is_none());
}

#[rstest]
fn testFieldRestrictionRejectsAValidTokenFromAnotherField(storage: Arc<InMemoryStorage>) {
    let handler = handler(storage.clone(), None);
    let mut component = Component::with_target(handler, "avatar", Some("profile.photo"));
    let mut apply = |factory: UploadedFileFactory| {
        let upload = factory.create(Some(storage.clone()), b"data").unwrap();
        let context = UploadContext::new(None, None, factory.field_name.as_deref());
        let token = component.handler.generate(&upload, Some(&context)).unwrap();
        component.apply_upload("file", &token).unwrap();
        component.upload()
    };

    assert!(apply(factory("avatar", "profile.banner")).is_none());

    let photo = UploadedFileFactory {
        id: "b".repeat(32),
        ..factory("avatar", "profile.photo")
    };
    assert_eq!(apply(photo).unwrap().get_id(), "b".repeat(32));
}

#[rstest]
fn testTargetMustAlsoBeANullableStringLiveProp(storage: Arc<InMemoryStorage>) {
    let target = UploadTarget::new(None, None).unwrap();
    let handler = handler(storage, None);
    let mut component = Component::new(handler, "string", false, Some(target));

    let error = apply_invalid(&mut component);
    assert_logic_exception(&error, "must have the \"?string\" type");
}

#[rstest]
fn testTargetMustAlsoBeALiveProp(storage: Arc<InMemoryStorage>) {
    let target = UploadTarget::new(None, None).unwrap();
    let handler = handler(storage, None);
    let mut component = Component::new(handler, "?string", false, Some(target));

    let error = apply_invalid(&mut component);
    assert_logic_exception(&error, "must also carry");
}

#[rstest]
fn testNonTargetPropertyCannotBeWritten(storage: Arc<InMemoryStorage>) {
    let mut component = Component::new(handler(storage, None), "?string", true, None);

    let error = apply_invalid(&mut component);
    assert_eq!(error.class(), Some("InvalidArgumentException"));
    assert!(error.message().contains("is not an upload target"));
}
