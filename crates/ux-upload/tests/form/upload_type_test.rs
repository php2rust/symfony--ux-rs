//! Port of `UploadTypeTest`.
//!
//! Upstream: symfony/ux-upload tests/Form/UploadTypeTest.php

use std::collections::HashMap;
use std::fs;
use std::result::Result as StdResult;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::compare::loose_equals;
use php_value::object::StdClass;
use php_value::{PhpArray, PhpString, Thrown, Value, php_array};
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_form::exception::Error as FormError;
use symfony_form::extension::core::types::{collection_type, form_type, hidden_type};
use symfony_form::extension::csrf::csrf_extension::csrf_extension;
use symfony_form::extension::http_foundation::http_foundation_extension::http_foundation_extension;
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_factory::FormFactory;
use symfony_form::form_factory_interface::FormFactoryInterface as _;
use symfony_form::form_interface::FormRef;
use symfony_form::form_type_interface::FormTypeInterface as _;
use symfony_form::form_view::FormViewRef;
use symfony_form::forms::create_form_factory_builder;
use symfony_form::preloaded_extension::PreloadedExtension;
use symfony_http_foundation::uploaded_file::UploadedFile as HttpUploadedFile;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;
use symfony_security_csrf::values::token_manager_value;
use symfony_translation_contracts::TranslatorInterface;
use symfony_ux_upload::dependency_injection::service_objects::uploader_locator_of;
use symfony_ux_upload::form::upload_type::{self, UploadType, UploadTypeArguments};
use symfony_ux_upload::policy::UploadPolicySigner;
use symfony_ux_upload::security::{
    AnonymousUploadContextResolver, AnonymousUploads, UploadContext,
};
use symfony_ux_upload::storage::{InMemoryStorage, StorageInterface};
use symfony_ux_upload::test::UploadedFileFactory;
use symfony_ux_upload::token::UploadTokenHandler;
use symfony_ux_upload::upload::UploadedFile;
use symfony_ux_upload::uploader::{Uploader, UploaderOptions};
use symfony_ux_upload::uploader_interface::{UploaderConfig, UploaderInterface};
use symfony_ux_upload::uploader_locator::UploaderLocator;
use tempfile::TempDir;

use crate::helpers::{
    AnyName, PIXEL, StubCsrfTokenManager, StubUploadUrlGenerator, StubUploader, StubUrlGenerator,
    bytes, field, json, json_encode, locator, random_id, text, uri_signer,
};

const INVALID_OPTIONS: &str =
    "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException";
const UPLOAD_ASSEMBLED_EVENT: &str = "Symfony\\UX\\Upload\\Event\\UploadAssembledEvent";

const UPLOAD_ERR_OK: i64 = 0;
const UPLOAD_ERR_INI_SIZE: i64 = 1;

/// What `setUp()` makes, and the folder of the temporary files.
struct Fixture {
    storage: Arc<InMemoryStorage>,
    token_handler: UploadTokenHandler,
    directory: TempDir,
}

#[fixture]
fn fixture() -> Fixture {
    let storage = Arc::new(InMemoryStorage::new(None).unwrap());
    let shared: Arc<dyn StorageInterface> = Arc::<InMemoryStorage>::clone(&storage);
    let signer = uri_signer("secret");
    Fixture {
        storage,
        token_handler: UploadTokenHandler::new(signer, shared, None, None, None).unwrap(),
        directory: tempfile::tempdir().unwrap(),
    }
}

/// `uploaders($config)`.
fn uploaders(
    max_size: i64,
    allowed_types: &[&str],
    integrity_algorithm: &str,
) -> Arc<dyn UploaderLocator> {
    let uploader = StubUploader::new(UploaderConfig {
        max_size,
        allowed_types: strings(allowed_types),
        chunk_size: 65536,
        integrity_algorithm: integrity_algorithm.to_owned(),
        compression: false,
    });
    Arc::new(AnyName(Arc::new(uploader)))
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// `$values` as a list of strings.
fn list(values: &[&str]) -> Value {
    PhpArray::list(values.iter().map(|value| Value::from(*value))).into()
}

fn policy_signer() -> UploadPolicySigner {
    UploadPolicySigner::new(uri_signer("secret"), UploadPolicySigner::DEFAULT_TTL)
}

fn field_context(field_name: Option<&str>) -> UploadContext {
    UploadContext::new(None, None, field_name)
}

impl Fixture {
    /// The arguments of `new UploadType($router, $this->tokenHandler)`.
    fn arguments(&self) -> UploadTypeArguments {
        UploadTypeArguments {
            url_generator: Arc::new(StubUrlGenerator(|_: &str, _: &PhpArray| {
                "/upload/init".to_owned()
            })),
            token_handler: self.token_handler.clone(),
            uploaders: None,
            translator: None,
            csrf_token_manager: None,
            policy_signer: None,
            context_resolver: Arc::new(AnonymousUploadContextResolver),
            anonymous_uploads: AnonymousUploads::Denied,
        }
    }

    /// `$this->formFactory`.
    fn factory(&self) -> Arc<FormFactory> {
        factory_of(self.arguments())
    }

    /// The factory with an uploader for each name.
    fn factory_with(&self, uploaders: Arc<dyn UploaderLocator>) -> Arc<FormFactory> {
        factory_of(UploadTypeArguments {
            uploaders: Some(uploaders),
            ..self.arguments()
        })
    }

    /// `$this->formFactory->create(UploadType::class, options: $options)`.
    fn create(&self, options: PhpArray) -> FormRef {
        create(&self.factory(), options)
    }

    /// The type of `nativeFormFactory()`, whose uploader sends its events to
    /// the dispatcher.
    fn native_type(
        &self,
        dispatcher: EventDispatcher,
        chunk_size: i64,
        anonymous_uploads: AnonymousUploads,
    ) -> UploadType {
        let options = UploaderOptions {
            chunk_size,
            ..UploaderOptions::default()
        };
        let storage: Arc<dyn StorageInterface> = Arc::<InMemoryStorage>::clone(&self.storage);
        let urls = Arc::new(StubUploadUrlGenerator(""));
        let uploader = Uploader::new(storage, urls, Arc::new(dispatcher), options).unwrap();
        UploadType::new(UploadTypeArguments {
            uploaders: Some(Arc::new(AnyName(Arc::new(uploader)))),
            anonymous_uploads,
            ..self.arguments()
        })
    }

    /// `nativeFormFactory($allowAnonymous)`: the small chunk size makes each
    /// submitted file span several chunks.
    fn native_factory(&self, anonymous_uploads: AnonymousUploads) -> Arc<FormFactory> {
        let type_ = self.native_type(EventDispatcher::new(), 4, anonymous_uploads);
        create_form_factory_builder()
            .add_extension(Arc::new(http_foundation_extension()))
            .add_extension(Arc::new(preloaded(type_)))
            .get_form_factory()
    }

    /// `nativeFile($content, $name, $mimeType, $error)`.
    fn native_file(&self, content: &[u8], name: &str, mime_type: &str, error: i64) -> Value {
        let path = self.directory.path().join(random_id());
        fs::write(&path, content).unwrap();
        let path = path.to_str().unwrap();
        let file = HttpUploadedFile::new(path, name, Some(mime_type.into()), Some(error), true);
        Value::new_object(file.unwrap())
    }

    /// `nativeFile($content, $name)`.
    fn text_file(&self, content: &str, name: &str) -> Value {
        self.native_file(content.as_bytes(), name, "text/plain", UPLOAD_ERR_OK)
    }

    /// `stage($uploader, $mimeType, $size, $fieldName)`.
    fn stage(
        &self,
        uploader: &str,
        mime_type: &str,
        size: i64,
        field_name: Option<&str>,
    ) -> UploadedFile {
        let factory = UploadedFileFactory {
            id: random_id() + &random_id(),
            uploader: uploader.to_owned(),
            original_name: "file.bin".to_owned(),
            mime_type: mime_type.to_owned(),
            size,
            field_name: field_name.map(ToOwned::to_owned),
            ..UploadedFileFactory::default()
        };
        let storage: Arc<dyn StorageInterface> = Arc::<InMemoryStorage>::clone(&self.storage);
        let content = UploadedFileFactory::DEFAULT_CONTENT;
        factory.create(Some(storage), content).unwrap()
    }

    /// `['token' => …]`, of which `payload($upload)` is the JSON form.
    fn entry(&self, upload: &UploadedFile) -> PhpArray {
        let context = field_context(upload.get_field_name());
        let token = self.token_handler.generate(upload, Some(&context));
        php_array! { "token" => token.unwrap() }
    }

    /// `payload($upload)`.
    fn payload(&self, upload: &UploadedFile) -> Value {
        json_encode(self.entry(upload)).into()
    }

    /// `$this->tokenHandler->resolve($token, …)`.
    fn resolve(&self, token: &Value, field_name: &str) -> Value {
        let context = field_context(Some(field_name));
        let token = text(Some(token));
        let upload = self
            .token_handler
            .resolve(Some(token.as_bytes()), Some(&context));
        upload.unwrap().expect("the token is valid").value()
    }
}

fn preloaded(type_: UploadType) -> PreloadedExtension {
    PreloadedExtension::new(vec![Arc::new(type_)], Vec::new(), None)
}

/// `factory(…)`.
fn factory_of(arguments: UploadTypeArguments) -> Arc<FormFactory> {
    create_form_factory_builder()
        .add_extension(Arc::new(preloaded(UploadType::new(arguments))))
        .get_form_factory()
}

/// `$factory->create(UploadType::class, options: $options)`.
fn create(factory: &FormFactory, options: PhpArray) -> FormRef {
    create_with(factory, Value::Null, options)
}

/// `$factory->create(UploadType::class, $data, $options)`.
fn create_with(factory: &FormFactory, data: Value, options: PhpArray) -> FormRef {
    factory.create(upload_type::CLASS, data, options).unwrap()
}

/// `$factory->createNamedBuilder($name)->add($child, $type, $options)
/// ->getForm()`.
fn create_parent(
    factory: &FormFactory,
    name: &str,
    child: &str,
    child_type: &str,
    options: PhpArray,
) -> FormRef {
    let builder = factory
        .create_named_builder(name, form_type::CLASS, Value::Null, PhpArray::new())
        .unwrap();
    builder
        .add(BuilderChild::from(child), Some(child_type), options)
        .unwrap();
    builder.get_form().unwrap()
}

fn submit(form: &FormRef, data: impl Into<Value>) {
    form.submit(data.into(), true).unwrap();
}

fn view_of(form: &FormRef) -> FormViewRef {
    form.create_view(None).unwrap()
}

/// `$view->children[$name]`.
fn child(view: &FormViewRef, name: &str) -> FormViewRef {
    view.offset_get(name).expect("the child view")
}

/// `$view->vars['stimulus_values'][$name]`.
fn stimulus(view: &FormViewRef, name: &str) -> Value {
    let Value::Array(values) = view.var("stimulus_values") else {
        panic!("no stimulus values");
    };
    field(&values, name)
}

fn view_text(view: &FormViewRef, name: &str) -> String {
    text(Some(&view.var(name)))
}

/// `json_decode($view->vars['value'], true)`.
fn view_payload(view: &FormViewRef) -> PhpArray {
    json(view_text(view, "value"))
}

/// `$signer->resolve($view->vars['stimulus_values']['policyToken'])`: the
/// field name and the maximum size.
fn resolve_policy(view: &FormViewRef) -> (Option<String>, i64) {
    let token = text(Some(&stimulus(view, "policyToken")));
    let policy = policy_signer().resolve(token.as_bytes()).unwrap();
    let policy = policy.expect("the policy is valid");
    (policy.field_name, policy.max_size)
}

/// `assertEquals($expected, $form->getData())`.
#[track_caller]
fn assert_data(expected: impl Into<Value>, form: &FormRef) {
    let data = form.get_data().unwrap();
    assert!(loose_equals(&expected.into(), &data), "{data:?}");
}

/// `expectException(InvalidOptionsException::class)`.
#[track_caller]
fn assert_invalid_options<T>(result: StdResult<T, FormError>) {
    let error = result.err().expect("an exception");
    assert_eq!(error.to_thrown().class, INVALID_OPTIONS);
}

fn client_names(form: &FormRef) -> Vec<String> {
    let Value::Array(uploads) = form.get_data().unwrap() else {
        panic!("the data is no array");
    };
    let name = |upload| {
        let upload = UploadedFile::of(upload).expect("an upload");
        upload.get_client_original_name().to_string_lossy().into()
    };
    uploads.iter().map(|(_, upload)| name(upload)).collect()
}

#[rstest]
#[case::created_by_another_uploader(
    "avatar", "image/png", 10, php_array! { "uploader" => "documents" }
)]
#[case::larger_than_the_field_limit(
    "default", "application/pdf", 2048, php_array! { "max_size" => "1K" }
)]
#[case::outside_the_field_mime_policy(
    "default", "text/plain", 10, php_array! { "allowed_types" => list(&["image/*"]) }
)]
fn testRejectsAnUploadOutsideTheFieldPolicy(
    fixture: Fixture,
    #[case] uploader: &str,
    #[case] mime_type: &str,
    #[case] size: i64,
    #[case] options: PhpArray,
) {
    let form = fixture.create(options);

    let upload = fixture.stage(uploader, mime_type, size, Some("ux_upload"));
    submit(&form, fixture.payload(&upload));

    assert!(!form.is_synchronized());
}

#[rstest]
fn testAcceptsUploadMatchingFieldMimeWildcard(fixture: Fixture) {
    let upload = fixture.stage("default", "image/png", 10, Some("ux_upload"));
    let form = fixture.create(php_array! { "allowed_types" => list(&["image/*"]) });

    submit(&form, fixture.payload(&upload));

    assert!(form.is_synchronized());
    assert_data(upload.value(), &form);
}

#[rstest]
fn testIsRequiredAndMappedByDefaultLikeFileType(fixture: Fixture) {
    let config = fixture.create(PhpArray::new()).get_config();

    assert!(config.get_required());
    assert!(config.get_mapped());
}

#[rstest]
fn testMapsTheUploadToTheUnderlyingData(fixture: Fixture) {
    let upload = fixture.stage("default", "text/plain", 10, Some("form.document"));
    let data = php_array! { "document" => Value::Null };
    let builder = fixture
        .factory()
        .create_builder(form_type::CLASS, data.into(), PhpArray::new())
        .unwrap();
    let document = BuilderChild::from("document");
    builder
        .add(document, Some(upload_type::CLASS), PhpArray::new())
        .unwrap();
    let form = builder.get_form().unwrap();

    submit(&form, php_array! { "document" => fixture.payload(&upload) });

    assert!(form.is_synchronized());
    assert_data(php_array! { "document" => upload.value() }, &form);
}

#[rstest]
fn testAnEmptySubmissionGivesTheEmptyDataOfFileType(fixture: Fixture) {
    let single = fixture.create(PhpArray::new());
    let multiple = fixture.create(php_array! { "multiple" => true });

    submit(&single, "");
    submit(&multiple, "");

    assert_eq!(single.get_data().unwrap(), Value::Null);
    assert_eq!(multiple.get_data().unwrap(), PhpArray::new().into());
}

#[rstest]
fn testAMultipleFieldHasNoFileLimitByDefault(fixture: Fixture) {
    let uploads = [(); 3].map(|()| fixture.stage("default", "text/plain", 10, Some("ux_upload")));
    let form = fixture.create(php_array! { "multiple" => true });

    let entries = uploads.iter().map(|upload| fixture.entry(upload).into());
    submit(&form, json_encode(PhpArray::list(entries)));

    assert!(form.is_synchronized());
    assert_data(PhpArray::list(uploads.map(UploadedFile::value)), &form);
    assert_eq!(view_of(&form).var("max_files"), Value::Int(0));
}

#[rstest]
fn testASingleFieldIsLimitedToOneFile(fixture: Fixture) {
    let view = view_of(&fixture.create(PhpArray::new()));
    assert_eq!(view.var("max_files"), Value::Int(1));
}

#[rstest]
fn testAFileSubmittedWithoutJavaScriptIsStoredThroughTheUploader(fixture: Fixture) {
    let factory = fixture.native_factory(AnonymousUploads::Allowed);
    let form = create(&factory, PhpArray::new());

    submit(&form, fixture.text_file("hello world", "notes.txt"));

    assert!(form.is_synchronized());
    let data = form.get_data().unwrap();
    let upload = UploadedFile::of(&data).expect("an upload");
    assert_eq!(upload.get_client_original_name(), "notes.txt");
    assert_eq!(upload.get_size(), 11);
    assert_eq!(upload.get_field_name(), Some("ux_upload"));
    let content = fixture.storage.read(upload.get_storage_path()).unwrap();
    assert_eq!(bytes(content), b"hello world");
}

#[rstest]
fn testAFileSubmittedWithoutJavaScriptIsNotStoredWhenTheCsrfTokenIsRefused(fixture: Fixture) {
    let assembled = Arc::new(AtomicUsize::new(0));
    let dispatcher = EventDispatcher::new();
    let count = Arc::clone(&assembled);
    let listener = Listener::closure(move |_, _, _| {
        count.fetch_add(1, Ordering::Relaxed);
        Ok(())
    });
    dispatcher
        .add_listener(UPLOAD_ASSEMBLED_EVENT, listener, 0)
        .unwrap();
    let chunk_size = UploaderOptions::default().chunk_size;
    let type_ = fixture.native_type(dispatcher, chunk_size, AnonymousUploads::Allowed);
    let csrf: Arc<dyn CsrfTokenManagerInterface> =
        Arc::new(StubCsrfTokenManager::new("profile", "valid"));
    let csrf = csrf_extension(token_manager_value(csrf), None, None);
    let factory = create_form_factory_builder()
        .add_extension(Arc::new(http_foundation_extension()))
        .add_extension(Arc::new(csrf))
        .add_extension(Arc::new(preloaded(type_)))
        .get_form_factory();
    let submit_with = |content, token| {
        let options = PhpArray::new();
        let form = create_parent(&factory, "profile", "document", upload_type::CLASS, options);
        let document = fixture.text_file(content, "notes.txt");
        submit(
            &form,
            php_array! { "document" => document, "_token" => token },
        );
        form
    };
    let document = |form: &FormRef| form.get("document").unwrap().get_data().unwrap();

    let form = submit_with("planted", "invalid");
    assert!(!form.is_valid().unwrap());
    assert_eq!(document(&form), Value::Null);
    assert_eq!(assembled.load(Ordering::Relaxed), 0);

    let form = submit_with("hello", "valid");
    assert!(form.is_valid().unwrap());
    assert!(UploadedFile::of(&document(&form)).is_some());
    assert_eq!(assembled.load(Ordering::Relaxed), 1);
}

#[rstest]
fn testTheViewRendersTheStoredUploadNeverTheSubmittedFile(fixture: Fixture) {
    let factory = fixture.native_factory(AnonymousUploads::Allowed);
    let form = create(&factory, PhpArray::new());
    let file = fixture.text_file("hello world", "notes.txt");

    submit(&form, file);

    let view = view_of(&form);
    assert_eq!(view.var("multipart"), Value::Bool(true));
    let value = view_text(&view, "value");
    let directory = fixture.directory.path().file_name().unwrap();
    assert!(!value.contains(directory.to_str().unwrap()), "{value}");
    let token = field(&view_payload(&view), "token");
    assert_data(fixture.resolve(&token, "ux_upload"), &form);
}

#[rstest]
fn testAnAnonymousVisitorCannotSubmitAFileUnlessTheApplicationAllowsIt(fixture: Fixture) {
    let factory = fixture.native_factory(AnonymousUploads::Denied);
    let form = create(&factory, PhpArray::new());

    submit(&form, fixture.text_file("hello world", "notes.txt"));

    assert!(!form.is_synchronized());
    assert_eq!(form.get_data().unwrap(), Value::Null);
    let failure = form.get_transformation_failure().expect("a failure");
    let message = "Anonymous uploads are disabled.";
    assert!(failure.message.contains(message), "{}", failure.message);
    assert_eq!(view_text(&view_of(&form), "value"), "");
}

fn invalid_message(form: &FormRef) -> Option<String> {
    let failure = form.get_transformation_failure().expect("a failure");
    failure.invalid_message()?.message.clone()
}

#[rstest]
#[case::refused_by_php(
    PhpArray::new(),
    "hello world",
    UPLOAD_ERR_INI_SIZE,
    "The file could not be uploaded."
)]
#[case::above_the_field_limit(
    php_array! { "max_size" => "4" },
    "hello world",
    UPLOAD_ERR_OK,
    "File size exceeds form policy limit of 4 bytes."
)]
#[case::outside_the_field_types(
    php_array! { "allowed_types" => list(&["image/png"]) },
    "hello world",
    UPLOAD_ERR_OK,
    "MIME type \"text/plain\" is not allowed by the form policy."
)]
#[case::empty(PhpArray::new(), "", UPLOAD_ERR_OK, "The file could not be uploaded.")]
fn testARefusedFileSubmittedWithoutJavaScriptCarriesItsReason(
    fixture: Fixture,
    #[case] options: PhpArray,
    #[case] content: &str,
    #[case] error: i64,
    #[case] message: &str,
) {
    let factory = fixture.native_factory(AnonymousUploads::Allowed);
    let form = create(&factory, options);

    let file = fixture.native_file(content.as_bytes(), "notes.txt", "text/plain", error);
    submit(&form, file);

    assert!(!form.is_synchronized());
    assert_eq!(invalid_message(&form).as_deref(), Some(message));
}

#[rstest]
fn testAFileSubmittedWithoutJavaScriptIsJudgedOnItsContent(fixture: Fixture) {
    let factory = fixture.native_factory(AnonymousUploads::Allowed);
    let options = php_array! { "allowed_types" => list(&["image/png"]) };
    let accepted = create(&factory, options.clone());
    let refused = create(&factory, options);

    // A client may announce any type: only the bytes count
    let octet_stream = "application/octet-stream";
    let image = fixture.native_file(PIXEL, "pixel.png", octet_stream, UPLOAD_ERR_OK);
    submit(&accepted, image);
    let content = b"plain text";
    let file = fixture.native_file(content, "pixel.png", "image/png", UPLOAD_ERR_OK);
    submit(&refused, file);

    assert!(accepted.is_synchronized());
    let data = accepted.get_data().unwrap();
    assert_eq!(
        UploadedFile::of(&data).unwrap().get_mime_type(),
        "image/png"
    );
    assert!(!refused.is_synchronized());
    let message = "MIME type \"text/plain\" is not allowed by the form policy.";
    assert_eq!(invalid_message(&refused).as_deref(), Some(message));
}

#[rstest]
fn testSeveralFilesSubmittedWithoutJavaScriptFollowTheFileLimit(fixture: Fixture) {
    let factory = fixture.native_factory(AnonymousUploads::Allowed);
    let accepted = create(&factory, php_array! { "multiple" => true });
    let refused = create(
        &factory,
        php_array! { "multiple" => true, "max_files" => 1 },
    );
    let first = || fixture.text_file("one", "first.txt");
    let second = || fixture.text_file("two", "second.txt");

    // An empty file input is submitted as null
    submit(&accepted, PhpArray::list([first(), Value::Null, second()]));
    submit(&refused, PhpArray::list([first(), second()]));

    assert!(accepted.is_synchronized());
    assert_eq!(client_names(&accepted), ["first.txt", "second.txt"]);
    assert!(!refused.is_synchronized());
}

#[rstest]
fn testRejectsMoreFilesThanFieldLimit(fixture: Fixture) {
    let uploads = [(); 2].map(|()| fixture.stage("default", "text/plain", 10, None));
    let form = fixture.create(php_array! { "multiple" => true, "max_files" => 1 });

    let entries = uploads.iter().map(|upload| fixture.entry(upload).into());
    submit(&form, json_encode(PhpArray::list(entries)));

    assert!(!form.is_synchronized());
}

#[rstest]
fn testSignedPolicyUsesTheCompleteFormPathForSameNamedLeafFields(fixture: Fixture) {
    let factory = factory_of(UploadTypeArguments {
        policy_signer: Some(policy_signer()),
        ..fixture.arguments()
    });
    let form = |name| {
        let options = PhpArray::new();
        create_parent(&factory, name, "attachment", upload_type::CLASS, options)
    };
    let post = form("post");
    let profile = form("profile");
    let attachment_of = |form: &FormRef| child(&view_of(form), "attachment");
    let post_view = attachment_of(&post);
    let profile_view = attachment_of(&profile);

    assert_eq!(
        resolve_policy(&post_view).0.as_deref(),
        Some("post.attachment")
    );
    let field_name = resolve_policy(&profile_view).0;
    assert_eq!(field_name.as_deref(), Some("profile.attachment"));
    assert_ne!(
        stimulus(&post_view, "policyToken"),
        stimulus(&profile_view, "policyToken")
    );

    let upload = fixture.stage("default", "text/plain", 10, Some("post.attachment"));
    submit(
        &post,
        php_array! { "attachment" => fixture.payload(&upload) },
    );
    let attachment = post.get("attachment").unwrap();
    assert!(attachment.is_synchronized());
    assert_data(upload.clone().value(), &attachment);

    let attachment = profile.get("attachment").unwrap();
    submit(&attachment, fixture.payload(&upload));
    assert!(!attachment.is_synchronized());
}

#[rstest]
fn testCollectionEntriesShareANormalizedFormPath(fixture: Fixture) {
    let upload = fixture.stage("default", "text/plain", 10, Some("post.attachments.*"));
    let factory = factory_of(UploadTypeArguments {
        policy_signer: Some(policy_signer()),
        ..fixture.arguments()
    });
    let options = php_array! {
        "entry_type" => upload_type::CLASS,
        "data" => PhpArray::list([Value::Null]),
    };
    let post = create_parent(
        &factory,
        "post",
        "attachments",
        collection_type::CLASS,
        options,
    );
    let row = post.get("attachments").unwrap().get("0").unwrap();
    row.set_data(upload.clone().value()).unwrap();
    let view = child(&child(&view_of(&post), "attachments"), "0");
    let field_name = resolve_policy(&view).0;
    assert_eq!(field_name.as_deref(), Some("post.attachments.*"));

    let token = field(&view_payload(&view), "token");
    let resolved = fixture.resolve(&token, "post.attachments.*");
    assert!(loose_equals(&upload.clone().value(), &resolved));
    let payload = json_encode(php_array! { "token" => token });
    submit(
        &post,
        php_array! { "attachments" => PhpArray::list([payload.into()]) },
    );

    let row = post.get("attachments").unwrap().get("0").unwrap();
    assert!(row.is_synchronized());
    assert_data(upload.value(), &row);
}

/// `$factory->createNamedBuilder('post')->add('attachments',
/// CollectionType::class, …)->getForm()`, to which a request can add rows.
fn growing_collection(fixture: &Fixture) -> FormRef {
    let options = php_array! { "entry_type" => upload_type::CLASS, "allow_add" => true };
    let type_ = collection_type::CLASS;
    create_parent(&fixture.factory(), "post", "attachments", type_, options)
}

#[rstest]
fn testPrototypeUploadedTokenResolvesInDynamicallyAddedRows(fixture: Fixture) {
    let upload = fixture.stage("default", "text/plain", 10, Some("post.attachments.*"));
    let post = growing_collection(&fixture);

    let rows = php_array! { "3" => fixture.payload(&upload) };
    submit(&post, php_array! { "attachments" => rows });

    let row = post.get("attachments").unwrap().get("3").unwrap();
    assert!(row.is_synchronized());
    assert_data(upload.value(), &row);
}

#[rstest]
#[case::larger_maximum_size(php_array! { "uploader" => "documents", "max_size" => "2K" })]
#[case::wider_mime_policy(
    php_array! { "uploader" => "images", "allowed_types" => list(&["application/pdf"]) }
)]
fn testFieldCannotWidenTheUploaderPolicy(fixture: Fixture, #[case] options: PhpArray) {
    let factory = fixture.factory_with(uploaders(1024, &["image/*"], "sha256"));
    let view = factory
        .create(upload_type::CLASS, Value::Null, options)
        .and_then(|form| form.create_view(None));
    assert_invalid_options(view);
}

#[rstest]
fn testSingleAndMultipleInitialDataRoundTripThroughSignedTokens(fixture: Fixture) {
    let first = fixture.stage("default", "text/plain", 10, Some("ux_upload"));
    let second = fixture.stage("default", "text/plain", 20, Some("ux_upload"));
    let factory = fixture.factory();

    let single = create_with(&factory, first.clone().value(), PhpArray::new());
    let payload = view_payload(&view_of(&single));
    let meta = php_array! {
        "filename" => "file.bin",
        "mimeType" => "text/plain",
        "size" => 10,
    };
    assert!(loose_equals(&field(&payload, "meta"), &meta.into()));
    let token = field(&payload, "token");
    submit(&single, json_encode(php_array! { "token" => token }));
    assert_data(first.clone().value(), &single);

    let data = [
        first.clone().value(),
        "ignored".into(),
        second.clone().value(),
    ];
    let options = php_array! { "multiple" => true, "max_files" => 3 };
    let multiple = create_with(&factory, PhpArray::list(data).into(), options);
    let payload = view_payload(&view_of(&multiple));
    assert_eq!(payload.len(), 2);
    submit(&multiple, json_encode(payload));
    assert_data(PhpArray::list([first.value(), second.value()]), &multiple);
}

#[rstest]
fn testAMultipleFieldRefusesTheSameUploadTwice(fixture: Fixture) {
    let upload = fixture.stage("default", "text/plain", 10, Some("ux_upload"));
    let entry = Value::from(fixture.entry(&upload));
    let form = create_with(&fixture.factory(), upload.value(), PhpArray::new());
    let other_token = field(&view_payload(&view_of(&form)), "token");
    let other = php_array! { "token" => other_token };

    for entries in [[entry.clone(), entry.clone()], [entry, other.into()]] {
        let form = fixture.create(php_array! { "multiple" => true });
        submit(&form, json_encode(PhpArray::list(entries)));

        assert!(!form.is_synchronized());
    }
}

#[rstest]
fn testRowsOfACollectionRefuseTheSameUploadTwice(fixture: Fixture) {
    let upload = fixture.stage("default", "text/plain", 10, Some("post.attachments.*"));
    let payload = fixture.payload(&upload);
    let post = growing_collection(&fixture);

    let rows = PhpArray::list([payload.clone(), payload]);
    submit(&post, php_array! { "attachments" => rows });

    let attachments = post.get("attachments").unwrap();
    assert!(attachments.get("0").unwrap().is_synchronized());
    assert!(!attachments.get("1").unwrap().is_synchronized());
}

#[rstest]
fn testEmptyAndUnsupportedModelValuesNormalizePredictably(fixture: Fixture) {
    let single = fixture.create(PhpArray::new());
    submit(&single, "");
    assert_eq!(single.get_data().unwrap(), Value::Null);

    let multiple = fixture.create(php_array! { "multiple" => true });
    submit(&multiple, "");
    assert_eq!(multiple.get_data().unwrap(), PhpArray::new().into());

    for options in [PhpArray::new(), php_array! { "multiple" => true }] {
        let object = Value::new_object(StdClass::default());
        let form = create_with(&fixture.factory(), object, options);
        assert_eq!(view_text(&view_of(&form), "value"), "");
    }
}

#[rstest]
#[case(false, "not-json")]
#[case(false, "{}")]
#[case(false, r#"{"token":"invalid"}"#)]
#[case(true, r#"{"token":"invalid"}"#)]
#[case(true, "[null]")]
#[case(true, r#"[{"token":"invalid"}]"#)]
fn testMalformedSingleAndMultiplePayloadsAreRejected(
    fixture: Fixture,
    #[case] multiple: bool,
    #[case] payload: &str,
) {
    let form = fixture.create(php_array! { "multiple" => multiple });
    submit(&form, payload);

    assert!(!form.is_synchronized());
}

/// `createStub(TranslatorInterface::class)`: it marks the messages, and
/// keeps each message with its domain.
#[derive(Default)]
struct StubTranslator(Mutex<Vec<(String, Option<String>)>>);

impl TranslatorInterface for StubTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        _locale: Option<&str>,
    ) -> StdResult<PhpString, Thrown> {
        let id = String::from_utf8_lossy(id.unwrap_or_default()).into_owned();
        // strtr() with these parameters: no name is part of another one.
        let message = parameters
            .iter()
            .fold(id.clone(), |message, (name, value)| {
                message.replace(&text(Some(&name.clone().into())), &text(Some(value)))
            });
        let domain = domain.map(ToOwned::to_owned);
        self.0.lock().unwrap().push((id, domain));
        Ok(format!("[translated] {message}").into())
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

#[rstest]
fn testNamedUploaderConfigDrivesViewPolicyTranslationAndCsrf(fixture: Fixture) {
    let uploader: Arc<dyn UploaderInterface> = Arc::new(StubUploader::new(UploaderConfig {
        max_size: 2048,
        allowed_types: strings(&["image/*"]),
        chunk_size: 65536,
        integrity_algorithm: "sha512".to_owned(),
        compression: true,
    }));
    let uploaders = HashMap::from([("images".to_owned(), uploader)]);
    let translator = Arc::new(StubTranslator::default());
    let factory = factory_of(UploadTypeArguments {
        url_generator: Arc::new(StubUrlGenerator(|route: &str, _: &PhpArray| {
            format!("/{route}")
        })),
        uploaders: Some(Arc::new(uploaders)),
        translator: Some(Arc::<StubTranslator>::clone(&translator)),
        csrf_token_manager: Some(Arc::new(StubCsrfTokenManager::new(
            "ux_upload",
            "csrf-value",
        ))),
        policy_signer: Some(policy_signer()),
        ..fixture.arguments()
    });
    let options = php_array! {
        "uploader" => "images",
        "max_files" => 2,
        "multiple" => true,
        "compression" => true,
    };
    let form = factory.create_named("avatar", upload_type::CLASS, Value::Null, options);
    let view = view_of(&form.unwrap());

    assert_eq!(view.var("max_size"), Value::Int(2048));
    assert_eq!(view.var("allowed_types"), list(&["image/*"]));
    for (name, value) in [
        ("csrfToken", Value::from("csrf-value")),
        ("integrityAlgorithm", Value::from("sha512")),
        ("directUrl", Value::from("/ux_upload_direct")),
        ("chunkSize", Value::from(65536)),
        ("compression", Value::from(true)),
        ("showPreview", Value::from(false)),
        ("initUrl", Value::from("/ux_upload_init")),
        ("removeUrl", Value::from("/ux_upload_remove")),
    ] {
        assert_eq!(stimulus(&view, name), value, "{name}");
    }
    let label = view_text(&view, "label_upload");
    assert!(label.starts_with("[translated]"), "{label}");
    let translations = translator.0.lock().unwrap().clone();
    for id in ["ux_upload.upload", "ux_upload.help.max_files"] {
        let translation = (id.to_owned(), Some("UXUploadBundle".to_owned()));
        assert!(translations.contains(&translation), "{translations:?}");
    }
    assert_eq!(resolve_policy(&view).1, 2048);
}

#[rstest]
fn testDefaultUploaderConfigNarrowsSubmittedValues(fixture: Fixture) {
    let factory = fixture.factory_with(uploaders(100, &["image/*"], "sha384"));
    let view = view_of(&create(&factory, PhpArray::new()));

    assert_eq!(view.var("max_size"), Value::Int(100));
    assert_eq!(view.var("allowed_types"), list(&["image/*"]));
    assert_eq!(stimulus(&view, "integrityAlgorithm"), "sha384".into());

    for (mime_type, size) in [("image/png", 101), ("text/plain", 10)] {
        let form = create(&factory, PhpArray::new());
        let upload = fixture.stage("default", mime_type, size, Some("ux_upload"));
        submit(&form, fixture.payload(&upload));
        assert!(!form.is_synchronized(), "{mime_type}");
    }
}

#[rstest]
fn testUnlimitedUploaderIsInheritedByTheField(fixture: Fixture) {
    let factory = factory_of(UploadTypeArguments {
        uploaders: Some(uploaders(0, &[], "sha256")),
        policy_signer: Some(policy_signer()),
        ..fixture.arguments()
    });
    let form = create(&factory, php_array! { "uploader" => "unlimited" });
    let view = view_of(&form);

    assert_eq!(view.var("max_size"), Value::Int(0));
    let help_text = view_text(&view, "help_text");
    assert!(!help_text.contains("0 B"), "{help_text}");
    assert_eq!(resolve_policy(&view).1, 0);

    let size = 10 * 1024 * 1024 * 1024;
    let mime_type = "application/octet-stream";
    let upload = fixture.stage("unlimited", mime_type, size, Some("ux_upload"));
    submit(&form, fixture.payload(&upload));

    assert!(form.is_synchronized());
    assert_data(upload.value(), &form);
}

#[rstest]
fn testExplicitFieldLimitEqualToTheGlobalDefaultIsNotReplaced(fixture: Fixture) {
    let factory = fixture.factory_with(uploaders(200 * 1024 * 1024, &[], "sha256"));
    let options = php_array! { "uploader" => "large", "max_size" => "100M" };
    let view = view_of(&create(&factory, options));

    assert_eq!(view.var("max_size"), Value::Int(100 * 1024 * 1024));
}

#[rstest]
fn testRejectsInvalidUploaderService(fixture: Fixture) {
    let service = Value::new_object(StdClass::default());
    let uploaders = uploader_locator_of(&locator([("documents", service)]));
    let factory = fixture.factory_with(uploaders);

    let options = php_array! { "uploader" => "documents" };
    let error = factory
        .create(upload_type::CLASS, Value::Null, options)
        .and_then(|form| form.create_view(None))
        .map(drop)
        .unwrap_err();
    assert_eq!(error.class_name(), "LogicException");
    assert!(
        error.message.contains("must implement"),
        "{}",
        error.message
    );
}

#[rstest]
fn testHelpTextFormatsSizesCountsAndMimeLabels(fixture: Fixture) {
    let mime_types = [
        ".docx",
        "image/jpeg",
        "image/png",
        "image/gif",
        "image/webp",
        "image/svg+xml",
        "application/pdf",
        "text/plain",
        "text/csv",
        "application/json",
        "application/zip",
        "image/*",
        "video/*",
        "audio/*",
        "application/vnd.custom",
        "README",
    ];
    let help_text = |options| view_text(&view_of(&fixture.create(options)), "help_text");

    let help = help_text(php_array! {
        "max_size" => "2G",
        "max_files" => 3,
        "allowed_types" => list(&mime_types),
        "multiple" => true,
    });
    assert!(!help.contains("--"), "{help}");
    for label in [
        "2 GiB",
        "Up to 3 files",
        "DOCX",
        "JPEG",
        "PNG",
        "GIF",
        "WebP",
        "SVG",
        "PDF",
        "TXT",
        "CSV",
        "JSON",
        "ZIP",
        "Images",
        "Videos",
        "Audio",
        "VND.CUSTOM",
        "README",
    ] {
        assert!(help.contains(label), "{label} is not in {help}");
    }

    for (max_size, label) in [("2M", "2 MiB"), ("2K", "2 KiB"), ("2", "2 B")] {
        let help = help_text(php_array! { "max_size" => max_size });
        assert!(help.contains(label), "{label} is not in {help}");
    }
}

#[rstest]
fn testTypeMetadataAndOptionValidation(fixture: Fixture) {
    let type_ = UploadType::new(fixture.arguments());
    assert_eq!(type_.get_parent().as_deref(), Some(hidden_type::CLASS));
    assert_eq!(type_.get_block_prefix(), "ux_upload");

    let options = php_array! { "max_files" => 0 };
    let factory = fixture.factory();
    assert_invalid_options(factory.create(upload_type::CLASS, Value::Null, options));
}

#[rstest]
fn testLayoutAndPreviewAreIndependentViewOptions(fixture: Fixture) {
    let attributes = || php_array! { "class" => "upload-shell" };
    let compact_form = fixture.create(php_array! { "widget_attr" => attributes() });
    let compact = view_of(&compact_form);
    assert_eq!(compact.var("layout"), "compact".into());
    assert_eq!(compact.var("show_preview"), Value::Bool(false));
    assert_eq!(compact.var("upload_attr"), attributes().into());
    let error_bubbling = compact_form
        .get_config()
        .get_option("error_bubbling", Value::Null);
    assert_eq!(error_bubbling, Value::Bool(false));

    let dropzone = view_of(&fixture.create(php_array! {
        "layout" => "dropzone",
        "show_preview" => true,
        "multiple" => true,
    }));
    assert_eq!(dropzone.var("layout"), "dropzone".into());
    assert_eq!(dropzone.var("show_preview"), Value::Bool(true));
    assert_eq!(dropzone.var("multiple"), Value::Bool(true));
}

#[rstest]
fn testRejectsUnknownLayout(fixture: Fixture) {
    let options = php_array! { "layout" => "gallery" };
    let factory = fixture.factory();
    assert_invalid_options(factory.create(upload_type::CLASS, Value::Null, options));
}
