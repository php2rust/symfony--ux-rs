//! Port of `FileTypeReplacementTest`: runs application code written for
//! `FileType` against `UploadType`, unchanged.
//!
//! Upstream: symfony/ux-upload tests/Form/FileTypeReplacementTest.php

use std::fs;
use std::sync::{Arc, LazyLock};

use php_value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php_value::{PhpArray, PhpObject, PhpString, Value, php_array};
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_form::extension::core::types::{file_type, form_type};
use symfony_form::extension::http_foundation::http_foundation_extension::http_foundation_extension;
use symfony_form::extension::validator::validator_extension::validator_extension;
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_error_iterator::ErrorItem;
use symfony_form::form_factory::FormFactory;
use symfony_form::form_factory_interface::FormFactoryInterface as _;
use symfony_form::form_interface::FormRef;
use symfony_form::forms::create_form_factory_builder;
use symfony_form::php::register_class;
use symfony_form::preloaded_extension::PreloadedExtension;
use symfony_http_foundation::uploaded_file::{self, UploadedFile as HttpUploadedFile};
use symfony_mime::mime_types::MimeTypes;
use symfony_type_info::class_table;
use symfony_ux_upload::event::UploadAssembledEvent;
use symfony_ux_upload::event_listener::FileValidationListener;
use symfony_ux_upload::event_listener::file_validation_listener::Constraints;
use symfony_ux_upload::form::upload_type::{self, UploadType, UploadTypeArguments};
use symfony_ux_upload::security::{
    AnonymousUploadContextResolver, AnonymousUploads, UploadContext,
};
use symfony_ux_upload::storage::{InMemoryStorage, StorageInterface};
use symfony_ux_upload::test::UploadedFileFactory;
use symfony_ux_upload::token::UploadTokenHandler;
use symfony_ux_upload::upload::UploadedFile;
use symfony_ux_upload::uploader::{Uploader, UploaderOptions};
use symfony_ux_upload::uploader_locator::UploaderLocator;
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraints::file::File;
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};
use symfony_validator::validation::create_validator_builder;
use tempfile::TempDir;

use crate::helpers::{
    AnyName, PIXEL, StubUploadUrlGenerator, StubUrlGenerator, json_encode, random_id, uri_signer,
};

const UPLOAD_ASSEMBLED_EVENT: &str = "Symfony\\UX\\Upload\\Event\\UploadAssembledEvent";

const DOCUMENT_DATA: &str = "Symfony\\UX\\Upload\\Tests\\Fixtures\\Form\\DocumentData";

/// `DocumentData`: application data written for `FileType`, which only knows
/// the class of `HttpFoundation`.
static DOCUMENT_DATA_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    let mut document = PropertyInfo::new("document").typed(&format!("?{}", uploaded_file::CLASS));
    DOCUMENT_DATA.clone_into(&mut document.class);
    ClassInfo::new(DOCUMENT_DATA).property(document)
});

/// An object of `DocumentData`.
#[derive(Debug)]
struct DocumentData(PropertyStore);

impl PhpObject for DocumentData {
    fn class(&self) -> &str {
        DOCUMENT_DATA
    }

    fn properties(&self) -> PhpArray {
        self.0.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&DOCUMENT_DATA_CLASS)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.0)
    }
}

/// `new DocumentData()`, whose property has the attribute
/// `#[Assert\File(maxSize: '1k', mimeTypes: ['text/plain'])]`.
fn document_data() -> Value {
    static DECLARED: LazyLock<()> = LazyLock::new(|| {
        class_table::declare_class(DOCUMENT_DATA_CLASS.clone());
        let mime_types = PhpArray::list(["text/plain".into()]);
        let file = Attribute::new("Symfony\\Component\\Validator\\Constraints\\File")
            .named("maxSize", Argument::Value("1k".into()))
            .named("mimeTypes", Argument::Value(mime_types.into()));
        let attributes = ClassAttributes {
            properties: vec![("document".to_owned(), vec![file])],
            ..ClassAttributes::default()
        };
        attribute::declare(DOCUMENT_DATA, attributes);
        register_class(DOCUMENT_DATA, new_document_data);
    });
    LazyLock::force(&DECLARED);
    new_document_data()
}

fn new_document_data() -> Value {
    let store = PropertyStore::new(&DOCUMENT_DATA_CLASS);
    store.set("document", Value::Null);
    Value::new_object(DocumentData(store))
}

/// What `setUp()` makes.
struct Fixture {
    storage: Arc<InMemoryStorage>,
    token_handler: UploadTokenHandler,
    form_factory: Arc<FormFactory>,
    directory: TempDir,
}

#[fixture]
fn fixture() -> Fixture {
    let storage = Arc::new(InMemoryStorage::new(None).unwrap());
    let shared = || -> Arc<dyn StorageInterface> { Arc::<InMemoryStorage>::clone(&storage) };
    let signer = uri_signer("secret");
    let token_handler = UploadTokenHandler::new(signer, shared(), None, None, None).unwrap();

    let dispatcher = Arc::new(EventDispatcher::new());
    // A small chunk size makes a file submitted without JavaScript span
    // several chunks
    let options = UploaderOptions {
        chunk_size: 4,
        ..UploaderOptions::default()
    };
    let urls = Arc::new(StubUploadUrlGenerator(""));
    let events = Arc::<EventDispatcher>::clone(&dispatcher);
    let uploader = Uploader::new(shared(), urls, events, options).unwrap();
    let uploaders: Arc<dyn UploaderLocator> = Arc::new(AnyName(Arc::new(uploader)));
    let validation = FileValidationListener::new(
        MimeTypes::get_default(),
        Some(Arc::clone(&uploaders)),
        Constraints::default(),
        None,
    );
    let listener = Listener::closure(move |event, _, _| {
        let event = event.downcast_mut::<UploadAssembledEvent>().unwrap();
        validation.invoke(event).map_err(Into::into)
    });
    dispatcher
        .add_listener(UPLOAD_ASSEMBLED_EVENT, listener, 0)
        .unwrap();

    let validator = create_validator_builder()
        .enable_attribute_mapping()
        .unwrap()
        .get_validator();
    let upload_type = UploadType::new(UploadTypeArguments {
        url_generator: Arc::new(StubUrlGenerator(|_: &str, _: &PhpArray| {
            "/upload/init".to_owned()
        })),
        token_handler: token_handler.clone(),
        uploaders: Some(uploaders),
        translator: None,
        csrf_token_manager: None,
        policy_signer: None,
        context_resolver: Arc::new(AnonymousUploadContextResolver),
        anonymous_uploads: AnonymousUploads::Allowed,
    });
    let types = PreloadedExtension::new(vec![Arc::new(upload_type)], Vec::new(), None);
    let form_factory = create_form_factory_builder()
        .add_extension(Arc::new(http_foundation_extension()))
        .add_extension(Arc::new(
            validator_extension(validator, None, None, None).unwrap(),
        ))
        .add_extension(Arc::new(types))
        .get_form_factory();

    Fixture {
        storage,
        token_handler,
        form_factory,
        directory: tempfile::tempdir().unwrap(),
    }
}

/// `$submitsFile`: what the browser sends for one selected file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Submission {
    /// The file itself.
    File,
    /// The signed token of the upload that the controller of `UploadType`
    /// completed.
    Token,
}

/// A file that the user selected.
#[derive(Clone, Copy)]
struct Selected<'a> {
    name: &'a str,
    content: &'a [u8],
    mime_type: &'a str,
}

impl<'a> Selected<'a> {
    const fn text(name: &'a str, content: &'a [u8]) -> Self {
        Self {
            name,
            content,
            mime_type: "text/plain",
        }
    }
}

impl Fixture {
    /// `$this->formFactory->createBuilder(…)->add(…)->getForm()`.
    fn form(&self, data: Value, options: PhpArray, fields: &[(&str, &str, PhpArray)]) -> FormRef {
        let builder = self
            .form_factory
            .create_builder(form_type::CLASS, data, options);
        let builder = builder.unwrap();
        for (name, type_, options) in fields {
            let child = BuilderChild::from(*name);
            builder.add(child, Some(type_), options.clone()).unwrap();
        }
        builder.get_form().unwrap()
    }

    /// The form of a `DocumentData`.
    fn document_form(&self, data: Value, type_: &str) -> FormRef {
        let options = php_array! { "data_class" => DOCUMENT_DATA };
        self.form(data, options, &[("document", type_, PhpArray::new())])
    }

    /// `submitted($submitsFile, $fieldName, $name, $content, $mimeType)`.
    fn submitted(&self, submission: Submission, field_name: &str, file: Selected<'_>) -> Value {
        if submission == Submission::File {
            let name = format!("{}-{}", random_id(), file.name);
            let path = self.directory.path().join(name);
            fs::write(&path, file.content).unwrap();
            let path = path.to_str().unwrap();
            let mime_type = Some(PhpString::from(file.mime_type));
            let upload = HttpUploadedFile::new(path, file.name, mime_type, None, true);
            return Value::new_object(upload.unwrap());
        }
        let factory = UploadedFileFactory {
            id: random_id() + &random_id(),
            original_name: file.name.to_owned(),
            mime_type: file.mime_type.to_owned(),
            size: i64::try_from(file.content.len()).unwrap(),
            field_name: Some(field_name.to_owned()),
            ..UploadedFileFactory::default()
        };
        let storage: Arc<dyn StorageInterface> = Arc::<InMemoryStorage>::clone(&self.storage);
        let upload = factory.create(Some(storage), file.content).unwrap();
        let context = UploadContext::new(None, None, Some(field_name));
        let token = self.token_handler.generate(&upload, Some(&context));
        json_encode(php_array! { "token" => token.unwrap() }).into()
    }
}

/// `['mapped' => false]`.
fn unmapped() -> PhpArray {
    php_array! { "mapped" => false }
}

fn submit(form: &FormRef, data: PhpArray) {
    form.submit(data.into(), true).unwrap();
}

/// `$form->get($name)->getData()`.
fn data_of(form: &FormRef, name: &str) -> Value {
    form.get(name).unwrap().get_data().unwrap()
}

/// `assertInstanceOf(HttpUploadedFile::class, $file)`: the file, or the
/// parent object of an upload.
#[track_caller]
fn http_file(value: &Value) -> &HttpUploadedFile {
    let object = value.as_object().expect("an object");
    assert!(object.instance_of(uploaded_file::CLASS));
    let parent = UploadedFile::of(value).map(|upload| upload.as_http_file().unwrap());
    parent.unwrap_or_else(|| object.downcast_ref().expect("a file"))
}

/// `violationCodes($form->get('document')->getErrors())`.
fn violation_codes(form: &FormRef) -> Vec<Option<String>> {
    let errors = form.get("document").unwrap().get_errors(false, true);
    let code = |error: &ErrorItem| {
        let error = error.error();
        let cause = error.expect("an error").get_cause().clone();
        Some(ViolationObject::of(&cause)?.get_code()?.to_owned())
    };
    errors.unwrap().iter().map(code).collect()
}

#[rstest]
#[case::file_type(file_type::CLASS, Submission::File)]
#[case::upload_type(upload_type::CLASS, Submission::Token)]
#[case::upload_type_without_java_script(upload_type::CLASS, Submission::File)]
fn testAnUnmappedFieldGivesAFileTheControllerCanMove(
    fixture: Fixture,
    #[case] type_: &str,
    #[case] submission: Submission,
) {
    let form = fixture.form(
        Value::Null,
        PhpArray::new(),
        &[("attachment", type_, unmapped())],
    );
    let selected = Selected::text("report.txt", b"hello");
    let attachment = fixture.submitted(submission, "form.attachment", selected);
    submit(&form, php_array! { "attachment" => attachment });

    assert!(form.is_synchronized());
    let data = data_of(&form, "attachment");
    let file = http_file(&data);
    assert!(file.is_valid());
    assert_eq!(file.get_client_original_name(), "report.txt");
    assert_eq!(file.get_client_original_extension(), "txt");
    assert_eq!(file.get_mime_type().unwrap().as_deref(), Some("text/plain"));
    assert_eq!(file.get_size().unwrap(), Some(5));

    let directory = fixture.directory.path();
    let target = directory.to_str().unwrap().as_bytes();
    match UploadedFile::of(&data) {
        Some(upload) => drop(upload.move_to(target, Some(b"stored.txt")).unwrap()),
        None => drop(file.move_to(target, Some(b"stored.txt")).unwrap()),
    }
    assert_eq!(fs::read(directory.join("stored.txt")).unwrap(), b"hello");
}

#[rstest]
#[case::file_type(file_type::CLASS, Submission::File)]
#[case::upload_type(upload_type::CLASS, Submission::Token)]
#[case::upload_type_without_java_script(upload_type::CLASS, Submission::File)]
fn testAMappedFieldFillsAPropertyTypedAsUploadedFile(
    fixture: Fixture,
    #[case] type_: &str,
    #[case] submission: Submission,
) {
    let data = document_data();
    let form = fixture.document_form(data.clone(), type_);
    let selected = Selected::text("notes.txt", b"hello");
    let document = fixture.submitted(submission, "form.document", selected);
    submit(&form, php_array! { "document" => document });

    let errors = form.get_errors(true, true).unwrap();
    assert!(form.is_valid().unwrap(), "{errors:?}");
    let store = data.as_object().unwrap().property_store().unwrap();
    let document = store.get("document").expect("the property");
    assert_eq!(http_file(&document).get_content().unwrap(), b"hello");
}

#[rstest]
#[case::file_type(file_type::CLASS, Submission::File)]
#[case::upload_type(upload_type::CLASS, Submission::Token)]
#[case::upload_type_without_java_script(upload_type::CLASS, Submission::File)]
fn testTheFileConstraintRefusesAnotherType(
    fixture: Fixture,
    #[case] type_: &str,
    #[case] submission: Submission,
) {
    let form = fixture.document_form(document_data(), type_);
    let selected = Selected {
        name: "pixel.png",
        content: PIXEL,
        mime_type: "image/png",
    };
    let document = fixture.submitted(submission, "form.document", selected);
    submit(&form, php_array! { "document" => document });

    assert!(!form.is_valid().unwrap());
    let code = File::INVALID_MIME_TYPE_ERROR.to_owned();
    assert_eq!(violation_codes(&form), [Some(code)]);
}

#[rstest]
#[case::file_type(file_type::CLASS, Submission::File)]
#[case::upload_type(upload_type::CLASS, Submission::Token)]
#[case::upload_type_without_java_script(upload_type::CLASS, Submission::File)]
fn testTheFileConstraintRefusesAFileAboveItsMaximumSize(
    fixture: Fixture,
    #[case] type_: &str,
    #[case] submission: Submission,
) {
    let form = fixture.document_form(document_data(), type_);
    let content = vec![b'a'; 2048];
    let selected = Selected::text("long.txt", &content);
    let document = fixture.submitted(submission, "form.document", selected);
    submit(&form, php_array! { "document" => document });

    assert!(!form.is_valid().unwrap());
    let code = File::TOO_LARGE_ERROR.to_owned();
    assert_eq!(violation_codes(&form), [Some(code)]);
}

#[rstest]
#[case::file_type(file_type::CLASS, Submission::File)]
#[case::upload_type(upload_type::CLASS, Submission::Token)]
#[case::upload_type_without_java_script(upload_type::CLASS, Submission::File)]
fn testAMultipleFieldGivesTheFilesInOrder(
    fixture: Fixture,
    #[case] type_: &str,
    #[case] submission: Submission,
) {
    let options = php_array! { "mapped" => false, "multiple" => true };
    let form = fixture.form(
        Value::Null,
        PhpArray::new(),
        &[("attachments", type_, options)],
    );
    let [first, second] = [("first.txt", &b"one"[..]), ("second.txt", b"two")]
        .map(|(name, content)| Selected::text(name, content))
        .map(|file| fixture.submitted(submission, "form.attachments", file));
    let attachments = match (&first, &second) {
        (Value::String(first), Value::String(second)) => {
            let [first, second] = [first, second].map(|payload| payload.to_string_lossy());
            Value::from(format!("[{first},{second}]"))
        }
        _ => PhpArray::list([first, second]).into(),
    };
    submit(&form, php_array! { "attachments" => attachments });

    assert!(form.is_synchronized());
    let Value::Array(files) = data_of(&form, "attachments") else {
        panic!("the data is no array");
    };
    assert!(files.is_list());
    let names = files.iter().map(|(_, file)| {
        let name = http_file(file).get_client_original_name();
        name.to_string_lossy().into_owned()
    });
    assert_eq!(names.collect::<Vec<_>>(), ["first.txt", "second.txt"]);
    let contents = files
        .iter()
        .map(|(_, file)| http_file(file).get_content().unwrap());
    assert_eq!(contents.collect::<Vec<_>>(), [b"one", b"two"]);
}

#[rstest]
#[case::file_type(file_type::CLASS)]
#[case::upload_type(upload_type::CLASS)]
#[case::upload_type_without_java_script(upload_type::CLASS)]
fn testAnEmptySubmissionGivesNoFile(fixture: Fixture, #[case] type_: &str) {
    let multiple = php_array! { "mapped" => false, "multiple" => true };
    let fields = [
        ("attachment", type_, unmapped()),
        ("attachments", type_, multiple),
    ];
    let form = fixture.form(Value::Null, PhpArray::new(), &fields);
    submit(&form, PhpArray::new());

    assert!(form.is_synchronized());
    assert_eq!(data_of(&form, "attachment"), Value::Null);
    assert_eq!(data_of(&form, "attachments"), PhpArray::new().into());
}
