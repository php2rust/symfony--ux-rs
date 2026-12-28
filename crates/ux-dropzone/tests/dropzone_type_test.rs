//! Port of tests/Form/DropzoneTypeTest.php, with what PHP renders for some
//! of its forms (`data/dropzone_form.json`, `scripts/record.sh
//! dropzone-form`).
//!
//! Upstream: symfony/ux-dropzone tests/Form/DropzoneTypeTest.php

#![expect(
    clippy::disallowed_types,
    reason = "constraints and translatables are shared (Arc), as PHP shares objects"
)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

use php_value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_deprecation_contracts::{Deprecation, with_handler};
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::exception::Error;
use symfony_form::extension::core::types::form_type;
use symfony_form::extension::http_foundation::http_foundation_extension::http_foundation_extension;
use symfony_form::extension::validator::validator_extension::validator_extension;
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_factory_interface::FormFactoryInterface as _;
use symfony_form::form_interface::FormRef;
use symfony_form::form_registry;
use symfony_form::form_type_interface::FormTypeRef;
use symfony_form::form_view::{FormViewRef, view_object};
use symfony_form::forms::{create_form_factory, create_form_factory_builder};
use symfony_framework_bundle::test::TestContainer;
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_translation_contracts::translatable_object::TranslatableObject;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_dropzone::form::dropzone_type::{self, DropzoneType};
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraints::count::{Count, CountOptions};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::validation::create_validator;
use symfony_validator::validator::ConstraintObject;

use crate::test_kernel::{Use, Which, kernel};

/// `FormFactoryInterface::class`.
const FORM_FACTORY_INTERFACE: &str = "Symfony\\Component\\Form\\FormFactoryInterface";

/// `Environment::class`.
const ENVIRONMENT: &str = "Twig\\Environment";

/// `InvalidOptionsException::class`.
const INVALID_OPTIONS: &str =
    "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException";

/// The deprecation of the placeholder in the `attr` option.
const ATTR_PLACEHOLDER_DEPRECATION: &str = "Since symfony/ux-dropzone 3.7: Passing the placeholder in the \"attr\" option of \"Symfony\\UX\\Dropzone\\Form\\DropzoneType\" is deprecated, use the \"placeholder\" option instead.";

/// `render($template, $name, $options, $context)`: boots a
/// `TwigAppKernel`, builds a form with the `name` field of type
/// `DropzoneType` and `options`, and renders `template` with its view.
fn try_render(
    template: &str,
    name: &str,
    options: PhpArray,
    mut context: PhpArray,
) -> Result<String, Error> {
    let kernel = kernel(Which::Twig, Use::Boot);
    kernel.boot().unwrap();
    let service_container = kernel
        .get_container()
        .unwrap()
        .get("test.service_container", InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    let container = TestContainer::from_value(&service_container).expect("test container");

    let factory = form_factory_of(
        &container
            .get(FORM_FACTORY_INTERFACE, InvalidBehavior::Exception)
            .unwrap()
            .unwrap_or_default(),
    )
    .expect("form factory");
    let builder = factory.create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
    builder.add(
        BuilderChild::Name(name.to_owned()),
        Some(dropzone_type::CLASS),
        options,
    )?;
    let form = builder.get_form()?;

    // $form->createView(): the PHP value holds the view weakly.
    let view = form.create_view(None)?;
    let twig = container
        .get(ENVIRONMENT, InvalidBehavior::Exception)
        .unwrap()
        .unwrap_or_default();
    context.insert("form", view_object(&view));
    let rendered = EnvironmentObject::of(&twig)
        .expect("twig")
        .render(template.as_bytes(), context)
        .unwrap();
    Ok(String::from_utf8_lossy(&rendered).into_owned())
}

fn render(template: &str, name: &str, options: PhpArray, context: PhpArray) -> String {
    try_render(template, name, options, context).unwrap()
}

/// `renderForm($options)`.
fn render_form(options: PhpArray) -> String {
    render("dropzone_form.html.twig", "photo", options, PhpArray::new())
}

/// `renderWidget($variables, $options)`.
fn render_widget(variables: PhpArray, options: PhpArray) -> String {
    render(
        "dropzone_widget.html.twig",
        "photo",
        options,
        php_array!["variables" => variables],
    )
}

/// `new DropzoneType()` of a form registry without the container.
fn register_dropzone_type() {
    form_registry::register_type(dropzone_type::CLASS, || -> FormTypeRef {
        Arc::new(DropzoneType)
    });
}

/// `Forms::createFormFactory()->create(DropzoneType::class, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    register_dropzone_type();
    create_form_factory().create(dropzone_type::CLASS, Value::Null, options)
}

/// `create($options)->createView()`.
fn create_view(options: PhpArray) -> FormViewRef {
    create(options).unwrap().create_view(None).unwrap()
}

/// `createViewCollectingDeprecations($options, $views)`.
fn create_view_collecting_deprecations(
    options: PhpArray,
    views: usize,
) -> (Result<FormViewRef, Error>, Vec<String>) {
    let messages = Rc::new(RefCell::new(Vec::new()));
    let collected = Rc::clone(&messages);
    let view = with_handler(
        move |deprecation: &Deprecation| {
            collected
                .borrow_mut()
                .push(String::from_utf8_lossy(&deprecation.message).into_owned());
        },
        || {
            let form = create(options)?;
            for _ in 1..views {
                form.create_view(None)?;
            }
            form.create_view(None)
        },
    );
    let deprecations = messages
        .take()
        .into_iter()
        .filter(|message| message.starts_with("Since symfony/ux-dropzone "))
        .collect();
    (view, deprecations)
}

/// `createValidatedForm($options)`.
fn create_validated_form(options: PhpArray) -> FormRef {
    register_dropzone_type();
    let validator = validator_extension(create_validator(), None, None, None).unwrap();
    create_form_factory_builder()
        .add_extension(Arc::new(http_foundation_extension()))
        .add_extension(Arc::new(validator))
        .get_form_factory()
        .create(dropzone_type::CLASS, Value::Null, options)
        .unwrap()
}

/// `new class implements TranslatableInterface { ... }`, which gives a
/// text.
struct Translated(&'static str);

impl TranslatableInterface for Translated {
    fn trans(
        &self,
        _translator: &dyn TranslatorInterface,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        Ok(PhpString::from(self.0))
    }
}

fn translatable(text: &'static str) -> Value {
    TranslatableObject::new(
        "Symfony\\Contracts\\Translation\\TranslatableInterface@anonymous",
        Arc::new(Translated(text)),
    )
    .value()
}

/// `$view->vars[$name]`.
fn array_var(view: &FormViewRef, name: &str) -> PhpArray {
    match view.var(name) {
        Value::Array(array) => array,
        other => panic!("{name}: {other:?}"),
    }
}

#[track_caller]
fn assert_invalid_options<T>(result: Result<T, Error>) -> String {
    let Err(error) = result else {
        panic!("no exception");
    };
    let thrown = error.to_thrown();
    assert_eq!(thrown.class, INVALID_OPTIONS);
    thrown.message.to_string_lossy().into_owned()
}

#[track_caller]
fn assert_contains(needle: &str, haystack: &str) {
    assert!(haystack.contains(needle), "{needle}\nis not in\n{haystack}");
}

#[track_caller]
fn assert_not_contains(needle: &str, haystack: &str) {
    assert!(!haystack.contains(needle), "{needle}\nis in\n{haystack}");
}

/// What PHP renders.
static RECORDED: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/dropzone_form.json")).expect("data/dropzone_form.json")
});

const FORM: &str = "dropzone_form.html.twig";

#[rstest]
#[case::render_form("testRenderForm", FORM, "photo", php_array!["attr" => php_array!["data-controller" => "mydropzone"]])]
#[case::multiple("testRenderFormMultiple", FORM, "photos", php_array!["multiple" => true])]
#[case::max_files("testRenderFormMultipleWithMaxFiles", FORM, "photos", php_array!["multiple" => true, "max_files" => 5])]
#[case::preview_item("testRenderFormMultipleWithPreviewItemTemplate", "dropzone_form_preview_item_template.html.twig", "photos", php_array!["multiple" => true])]
#[case::container_attr("testRenderContainerAttr", "dropzone_container_attr.html.twig", "photo", php_array!["multiple" => true, "max_files" => 2])]
#[case::translated("testRenderTranslatedRemoveLabel", FORM, "photo", php_array!["translation_domain" => "dropzone_test"])]
#[case::no_messages("testRenderWithoutRejectMessages", FORM, "photo", php_array!["accept_message" => false, "max_files_message" => false])]
#[case::widget(
    "testRenderPlaceholderPassedToTheWidget",
    "dropzone_widget.html.twig",
    "photo",
    PhpArray::new()
)]
fn the_rendered_form_is_the_one_php_renders(
    #[case] test: &str,
    #[case] template: &str,
    #[case] name: &str,
    #[case] options: PhpArray,
) {
    let attr = php_array![
        "placeholder" => "Drop here",
        "data-controller" => "other",
        "class" => "custom",
    ];
    let context = php_array!["variables" => php_array!["attr" => attr]];
    assert_eq!(
        RECORDED[test].as_str().expect("recorded"),
        render(template, name, options, context)
    );
}

#[test]
fn testRenderForm() {
    let rendered = render_form(php_array!["attr" => php_array!["data-controller" => "mydropzone"]]);

    assert_eq!(
        include_str!("data/render_form.html"),
        rendered.replace(" >", ">")
    );
}

#[test]
fn testContainerAttr() {
    let view = create_view(php_array!["attr" => php_array!["data-controller" => "mydropzone"]]);

    assert_eq!(
        php_array![
            "class" => "dropzone-container",
            "data-controller" => "mydropzone symfony--ux-dropzone--dropzone",
            "data-symfony--ux-dropzone--dropzone-remove-label-value" => "Remove",
        ],
        array_var(&view, "container_attr")
    );
}

#[test]
fn testContainerAttrMultiple() {
    let view = create_view(php_array!["multiple" => true, "max_files" => 3]);

    assert_eq!(
        php_array![
            "class" => "dropzone-container dropzone-container-multiple",
            "data-controller" => "symfony--ux-dropzone--dropzone",
            "data-symfony--ux-dropzone--dropzone-remove-label-value" => "Remove",
            "data-symfony--ux-dropzone--dropzone-multiple-value" => "true",
            "data-symfony--ux-dropzone--dropzone-max-files-value" => "3",
        ],
        array_var(&view, "container_attr")
    );
}

#[test]
fn testRenderRemoveLabelPassedToTheWidget() {
    let rendered = render_widget(
        php_array!["remove_label" => "Remove", "translation_domain" => "dropzone_test"],
        PhpArray::new(),
    );

    assert_contains(
        "data-symfony--ux-dropzone--dropzone-remove-label-value=\"Delete this file\"",
        &rendered,
    );
}

#[test]
fn testRenderContainerAttr() {
    let rendered = render(
        "dropzone_container_attr.html.twig",
        "photo",
        php_array!["multiple" => true, "max_files" => 2],
        PhpArray::new(),
    );

    assert_eq!(
        "<div class=\"dropzone-container dropzone-container-multiple\" data-controller=\"symfony--ux-dropzone--dropzone\" data-symfony--ux-dropzone--dropzone-remove-label-value=\"Remove\" data-symfony--ux-dropzone--dropzone-multiple-value=\"true\" data-symfony--ux-dropzone--dropzone-max-files-value=\"2\"></div>",
        rendered.trim()
    );
}

#[test]
fn testRenderTranslatedRemoveLabel() {
    let rendered = render_form(php_array!["translation_domain" => "dropzone_test"]);

    assert_contains(
        "data-symfony--ux-dropzone--dropzone-remove-label-value=\"Delete this file\"",
        &rendered,
    );
}

#[test]
fn testRenderDataControllerPassedToTheWidget() {
    let rendered = render_widget(
        php_array!["attr" => php_array!["data-controller" => "other"]],
        PhpArray::new(),
    );

    assert_contains(
        "<div class=\"dropzone-container\" data-controller=\"other symfony--ux-dropzone--dropzone\"",
        &rendered,
    );
    assert_not_contains("data-controller=\"\"", &rendered);
}

#[test]
fn testRenderRejectMessages() {
    let rendered = render_form(php_array!["multiple" => true, "max_files" => 2]);

    assert_contains(
        "data-symfony--ux-dropzone--dropzone-accept-message-value=\"File type not accepted: %files%\"",
        &rendered,
    );
    assert_contains(
        "data-symfony--ux-dropzone--dropzone-max-files-message-value=\"Too many files, not added: %files%\"",
        &rendered,
    );
    assert_contains(
        "<div class=\"dropzone-feedback\" role=\"status\" data-symfony--ux-dropzone--dropzone-target=\"feedback\"></div>",
        &rendered,
    );
}

#[test]
fn testRenderTranslatedRejectMessages() {
    let rendered = render_form(php_array![
        "translation_domain" => "dropzone_test",
        "accept_message" => "Not accepted",
        "max_files_message" => translatable("Translated max files message"),
    ]);

    assert_contains(
        "data-symfony--ux-dropzone--dropzone-accept-message-value=\"Translated accept message\"",
        &rendered,
    );
    assert_contains(
        "data-symfony--ux-dropzone--dropzone-max-files-message-value=\"Translated max files message\"",
        &rendered,
    );
}

#[test]
fn testRenderWithoutRejectMessages() {
    let rendered = render_form(php_array!["accept_message" => false, "max_files_message" => false]);

    assert_not_contains("-message-value", &rendered);
    assert_not_contains("dropzone-feedback", &rendered);
}

#[test]
fn testRenderWithoutOneRejectMessage() {
    let rendered = render_form(php_array!["accept_message" => false]);

    assert_not_contains("accept-message-value", &rendered);
    assert_contains("max-files-message-value", &rendered);
    assert_contains("dropzone-feedback", &rendered);
}

#[rstest]
#[case("accept_message")]
#[case("max_files_message")]
fn testRejectMessagesCannotBeTrue(#[case] option: &str) {
    assert_invalid_options(create(php_array![option => true]));
}

#[test]
fn testRenderRejectMessagesWithoutTranslationDomain() {
    let rendered =
        render_form(php_array!["translation_domain" => false, "accept_message" => "Not accepted"]);

    assert_contains(
        "data-symfony--ux-dropzone--dropzone-accept-message-value=\"Not accepted\"",
        &rendered,
    );
}

#[test]
fn testRenderFormMultiple() {
    let rendered = render(
        FORM,
        "photos",
        php_array!["multiple" => true],
        PhpArray::new(),
    );

    assert_contains("dropzone-container dropzone-container-multiple", &rendered);
    assert_contains(
        "data-symfony--ux-dropzone--dropzone-multiple-value=\"true\"",
        &rendered,
    );
    assert_contains("name=\"form[photos][]\"", &rendered);
    assert_contains("multiple=\"multiple\"", &rendered);
    assert_contains(
        "class=\"dropzone-preview-list\" data-symfony--ux-dropzone--dropzone-target=\"previewList\"",
        &rendered,
    );
    assert_contains(
        "data-symfony--ux-dropzone--dropzone-remove-label-value=\"Remove\"",
        &rendered,
    );
    assert_not_contains("<template", &rendered);
    assert_not_contains("max-files-value", &rendered);
}

#[test]
fn testRenderFormMultipleWithPreviewItemTemplate() {
    let rendered = render(
        "dropzone_form_preview_item_template.html.twig",
        "photos",
        php_array!["multiple" => true],
        PhpArray::new(),
    );

    assert_contains(
        r#"<ul class="dropzone-preview-list" data-symfony--ux-dropzone--dropzone-target="previewList"></ul>
<template data-symfony--ux-dropzone--dropzone-target="previewItemTemplate"><li data-dropzone-slot="filename"></li></template>
        <div class="dropzone-feedback" role="status" data-symfony--ux-dropzone--dropzone-target="feedback"></div>
    </div>"#,
        &rendered,
    );
}

#[test]
fn testRenderFormSingleWithPreviewItemTemplate() {
    let rendered = render(
        "dropzone_form_preview_item_template.html.twig",
        "photo",
        PhpArray::new(),
        PhpArray::new(),
    );

    assert_contains(
        "<template data-symfony--ux-dropzone--dropzone-target=\"previewItemTemplate\"><li data-dropzone-slot=\"filename\"></li></template>",
        &rendered,
    );
}

/// The placeholder `div` with `text`.
fn placeholder(text: &str) -> String {
    format!("data-symfony--ux-dropzone--dropzone-target=\"placeholder\">{text}</div>")
}

#[test]
fn testRenderDefaultPlaceholder() {
    let rendered = render_form(PhpArray::new());

    assert_contains(&placeholder("Drag and drop or browse"), &rendered);
    assert_not_contains("placeholder=\"", &rendered);
}

#[test]
fn testRenderPlaceholder() {
    let rendered = render_form(php_array!["placeholder" => "Choose a photo"]);

    assert_contains(&placeholder("Choose a photo"), &rendered);
    assert_not_contains("placeholder=\"", &rendered);
}

#[test]
fn testRenderPlaceholderWithAttr() {
    let rendered = render_form(php_array![
        "placeholder" => "Choose a photo",
        "attr" => php_array!["data-controller" => "mydropzone"],
    ]);

    assert_contains(&placeholder("Choose a photo"), &rendered);
}

#[test]
fn testRenderTranslatablePlaceholder() {
    let rendered = render_form(php_array!["placeholder" => translatable("Translated placeholder")]);

    assert_contains(&placeholder("Translated placeholder"), &rendered);
}

#[test]
fn testRenderTranslatablePlaceholderWithoutTranslationDomain() {
    let rendered = render_form(php_array![
        "translation_domain" => false,
        "placeholder" => translatable("Translated placeholder"),
    ]);

    assert_contains(&placeholder("Translated placeholder"), &rendered);
}

#[test]
fn testRenderPlaceholderPassedToTheWidget() {
    let rendered = render_widget(
        php_array!["attr" => php_array!["placeholder" => "Drop here"]],
        PhpArray::new(),
    );

    assert_contains(&placeholder("Drop here"), &rendered);
    assert_not_contains("placeholder=\"", &rendered);
}

#[test]
fn testRenderAttrPassedToTheWidgetKeepsThePlaceholder() {
    let rendered = render_widget(
        php_array!["attr" => php_array!["class" => "custom"]],
        PhpArray::new(),
    );

    assert_contains(&placeholder("Drag and drop or browse"), &rendered);
}

#[test]
fn testKeepPlaceholderInViewAttr() {
    let key = Key::from("placeholder");
    assert_eq!(
        Some(&Value::from("Drag and drop or browse")),
        array_var(&create_view(PhpArray::new()), "attr").get(&key)
    );
    assert_eq!(
        None,
        array_var(&create_view(php_array!["placeholder" => false]), "attr").get(&key)
    );
}

#[test]
fn testPlaceholderViewVariable() {
    let translatable = translatable("Translated placeholder");
    let var = |options: PhpArray| create_view(options).var("placeholder");

    assert_eq!(Value::from("Drag and drop or browse"), var(PhpArray::new()));
    assert_eq!(
        Value::from("Choose a photo"),
        var(php_array!["placeholder" => "Choose a photo"])
    );
    assert_eq!(Value::Bool(false), var(php_array!["placeholder" => false]));
    assert!(translatable.identical(&var(php_array!["placeholder" => translatable.clone()])));
}

#[test]
fn testPlaceholderViewVariableFromAttr() {
    let (view, _) = create_view_collecting_deprecations(
        php_array!["attr" => php_array!["placeholder" => "Choose a photo"]],
        1,
    );

    assert_eq!(
        Value::from("Choose a photo"),
        view.unwrap().var("placeholder")
    );
}

#[test]
fn testRenderPlaceholderVariablePassedToTheWidget() {
    let rendered = render_widget(php_array!["placeholder" => "Drop here"], PhpArray::new());

    assert_contains(&placeholder("Drop here"), &rendered);
    assert_not_contains("placeholder=\"", &rendered);
}

#[test]
fn testRenderPlaceholderVariablePassedToTheWidgetWithoutPlaceholderOption() {
    let rendered = render_widget(
        php_array!["placeholder" => "Drop here"],
        php_array!["placeholder" => false],
    );

    assert_contains(&placeholder("Drop here"), &rendered);
}

#[test]
fn testRenderPlaceholderPassedToTheWidgetWithoutPlaceholderOption() {
    let rendered = render_widget(
        php_array!["attr" => php_array!["placeholder" => "Drop here"]],
        php_array!["placeholder" => false],
    );

    assert_contains(&placeholder("Drop here"), &rendered);
    assert_not_contains("placeholder=\"", &rendered);
}

#[test]
fn testRenderWithoutPlaceholder() {
    let rendered = render_form(php_array!["placeholder" => false]);

    assert_contains(&placeholder(""), &rendered);
}

#[test]
fn testPlaceholderCannotBeTrue() {
    assert_invalid_options(try_render(
        FORM,
        "photo",
        php_array!["placeholder" => true],
        PhpArray::new(),
    ));
}

#[test]
fn testAttrPlaceholderMustBeAString() {
    let (view, _) = create_view_collecting_deprecations(
        php_array!["attr" => php_array!["placeholder" => php_array!["Choose a photo"]]],
        1,
    );

    assert_invalid_options(view);
}

#[test]
fn testAttrPlaceholderIsDeprecated() {
    let (view, deprecations) = create_view_collecting_deprecations(
        php_array!["attr" => php_array!["placeholder" => "Choose a photo"]],
        1,
    );

    assert_eq!(vec![ATTR_PLACEHOLDER_DEPRECATION], deprecations);
    assert_eq!(
        Some(&Value::from("Choose a photo")),
        array_var(&view.unwrap(), "attr").get(&Key::from("placeholder"))
    );
}

#[test]
fn testAttrPlaceholderIsDeprecatedOncePerField() {
    let (_, deprecations) = create_view_collecting_deprecations(
        php_array!["attr" => php_array!["placeholder" => "Choose a photo"]],
        2,
    );

    assert_eq!(1, deprecations.len());
}

#[test]
fn testPlaceholderWinsOverAttrPlaceholder() {
    let (view, deprecations) = create_view_collecting_deprecations(
        php_array![
            "placeholder" => "Choose a photo",
            "attr" => php_array!["placeholder" => "Drop it"],
        ],
        1,
    );

    assert_eq!(vec![ATTR_PLACEHOLDER_DEPRECATION], deprecations);
    assert_eq!(
        Some(&Value::from("Choose a photo")),
        array_var(&view.unwrap(), "attr").get(&Key::from("placeholder"))
    );
}

#[test]
fn testRenderFormMultipleWithMaxFiles() {
    let rendered = render(
        FORM,
        "photos",
        php_array!["multiple" => true, "max_files" => 5],
        PhpArray::new(),
    );

    assert_contains(
        "data-symfony--ux-dropzone--dropzone-max-files-value=\"5\"",
        &rendered,
    );
}

#[test]
fn testMaxFilesRequiresMultiple() {
    assert_contains(
        "The \"max_files\" option requires the \"multiple\" option.",
        &assert_invalid_options(create(php_array!["max_files" => 5])),
    );
}

/// The `constraints` option of `form`.
fn constraints(form: &FormRef) -> PhpArray {
    match form.get_config().get_option("constraints", Value::Null) {
        Value::Array(constraints) => constraints,
        other => panic!("constraints: {other:?}"),
    }
}

/// `new Count(max: $max)`.
fn count(max: i64) -> Count {
    Count::new(CountOptions {
        max: Some(max),
        ..CountOptions::default()
    })
    .unwrap()
}

#[test]
fn testMaxFilesAddsCountConstraint() {
    let not_blank: ConstraintRef = Arc::new(NotBlank::new(NotBlankOptions::default()));
    let form = create_validated_form(php_array![
        "multiple" => true,
        "max_files" => 2,
        "constraints" => ConstraintObject::list(&[Arc::clone(&not_blank)]),
    ]);

    let constraints = constraints(&form);
    let constraints: Vec<&ConstraintObject> = constraints
        .values()
        .filter_map(|constraint| constraint.as_object()?.downcast_ref())
        .collect();
    assert_eq!(2, constraints.len());
    assert!(constraints[0].0.downcast_ref::<NotBlank>().is_some());
    assert_eq!(Some(&count(2)), constraints[1].0.downcast_ref::<Count>());
}

#[test]
fn testMaxFilesRejectsTooManyFiles() {
    let form = create_validated_form(php_array!["multiple" => true, "max_files" => 2]);

    let files = ["a.php", "b.php", "c.php"].map(|name| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/dropzone_type_test.rs");
        Value::new_object(UploadedFile::new(path, name, None, None, true).unwrap())
    });
    form.submit(Value::Array(PhpArray::list(files)), true)
        .unwrap();

    assert!(!form.is_valid().unwrap());
    let errors = form.get_errors(false, true).unwrap();
    let error = errors
        .offset_get(0)
        .unwrap()
        .error()
        .expect("an error")
        .clone();
    let cause = ViolationObject::of(error.get_cause()).expect("a violation");
    let constraint = cause.get_constraint().expect("a constraint");
    assert!(constraint.downcast_ref::<Count>().is_some());
}

#[test]
fn testNoCountConstraintWithoutMaxFiles() {
    let form = create_validated_form(php_array!["multiple" => true]);

    assert_eq!(PhpArray::new(), constraints(&form));
}

#[test]
fn testMaxFilesWithoutValidator() {
    let form = create(php_array!["multiple" => true, "max_files" => 2]).unwrap();

    assert!(!form.get_config().has_option("constraints"));
}

#[test]
fn testMaxFilesMustBePositive() {
    assert_invalid_options(create(php_array!["multiple" => true, "max_files" => 0]));
}
