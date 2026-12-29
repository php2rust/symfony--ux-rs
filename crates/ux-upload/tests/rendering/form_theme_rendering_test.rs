//! Port of `FormThemeRenderingTest`: the markup of the form theme of the
//! package, with the markup that PHP recorded for some fields.
//!
//! Upstream: symfony/ux-upload tests/Rendering/FormThemeRenderingTest.php

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_dom_crawler::Crawler;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::form_type;
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_view::view_object;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_upload::form::upload_type;

use crate::helpers::json;
use crate::test_kernel::{DATA, TestKernel, boot};

const INVALID_REFERENCE: &str = "The uploaded file reference is invalid or has expired.";

/// The arguments of `render()`.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's named arguments of render()"
)]
struct Render {
    row: bool,
    layout: Option<&'static str>,
    theme: Option<&'static str>,
    attributes: bool,
    invalid: bool,
    manual: bool,
    preview: bool,
}

/// `$value` when `$condition` is true, or an empty array.
fn when(condition: bool, value: PhpArray) -> PhpArray {
    if condition { value } else { PhpArray::new() }
}

fn when_text(condition: bool, value: &str) -> Value {
    if condition {
        Value::from(value)
    } else {
        Value::Null
    }
}

impl Render {
    fn options(&self) -> PhpArray {
        let input_attributes = php_array! {
            "class" => "document-file-input",
            "capture" => "environment",
            "data-input-label" => "native-file-input",
            "id" => "application-controlled-id",
            "name" => "application-controlled-name",
            "type" => "text",
            "value" => "application-controlled-value",
            "multiple" => true,
            "required" => true,
            "disabled" => true,
        };
        let widget_attributes = php_array! {
            "class" => "document-upload",
            "data-controller" => "test-widget",
            "data-label" => "\"><script data-test-injected-script>alert(1)</script>",
            "data-ready" => true,
            "data-omitted" => false,
        };
        php_array! {
            "attr" => when(self.attributes, input_attributes),
            "widget_attr" => when(self.attributes, widget_attributes),
            "required" => !self.attributes,
            "label" => when_text(self.row, "Attachments"),
            "label_attr" => when(self.row, php_array! { "data-test-label" => true }),
            "help" => when_text(self.row, "Upload one or more documents."),
            "help_attr" => when(self.row, php_array! { "data-test-help" => true }),
            "row_attr" => when(self.row, php_array! { "data-test-row" => true }),
            "auto_upload" => !self.manual,
            "layout" => self.layout.unwrap_or("compact"),
            "show_preview" => self.preview,
        }
    }

    /// Renders the field the way an application does, and returns its
    /// markup.
    fn render(&self) -> Crawler {
        let kernel = boot(TestKernel::Rendering).unwrap();
        let factory = form_factory_of(&kernel.get("test.form.factory")).unwrap();
        let options = self.options();
        // A view does not keep its parent alive.
        let root;
        let view = if self.row {
            let builder = factory
                .create_named_builder("document", form_type::CLASS, Value::Null, PhpArray::new())
                .unwrap();
            builder
                .add(
                    BuilderChild::from("attachments"),
                    Some(upload_type::CLASS),
                    options,
                )
                .unwrap();
            let form = builder.get_form().unwrap();
            if self.invalid {
                let data = php_array! { "attachments" => "{invalid" };
                form.submit(data.into(), true).unwrap();
            }
            root = form.create_view(None).unwrap();
            root.offset_get("attachments").unwrap()
        } else {
            let form = factory
                .create(upload_type::CLASS, Value::Null, options)
                .unwrap();
            if self.invalid {
                form.submit(Value::from("{invalid"), true).unwrap();
            }
            form.create_view(None).unwrap()
        };
        let twig = EnvironmentObject::of(&kernel.get("test.twig")).unwrap();
        let function = if self.row { "form_row" } else { "form_widget" };
        let html = twig
            .render(
                format!("render/{function}/{}", self.theme.unwrap_or("default")).as_bytes(),
                php_array! { "upload_field" => view_object(&view) },
            )
            .unwrap();
        crawler(&html)
    }
}

fn crawler(html: &[u8]) -> Crawler {
    let mut crawler = Crawler::new(None, None, None).unwrap();
    crawler.add_content(html, None).unwrap();
    crawler
}

fn filter(crawler: &Crawler, selector: &str) -> Crawler {
    crawler.filter(selector).unwrap()
}

fn count(crawler: &Crawler, selector: &str) -> usize {
    filter(crawler, selector).count()
}

fn attr(crawler: &Crawler, attribute: &str) -> Option<String> {
    crawler.attr(attribute, None).unwrap()
}

fn text(crawler: &Crawler) -> String {
    crawler.text(None, true).unwrap().trim().to_owned()
}

#[track_caller]
fn assert_attr_contains(expected: &str, crawler: &Crawler, attribute: &str) {
    let actual = attr(crawler, attribute).unwrap_or_default();
    assert!(
        actual.contains(expected),
        "{expected:?} is not in {actual:?}"
    );
}

#[rstest]
fn testDropzoneAndFileInputRender() {
    let html = Render {
        layout: Some("dropzone"),
        preview: true,
        ..Render::default()
    }
    .render();

    let upload = filter(&html, ".ux-upload");
    assert_eq!(upload.count(), 1);
    assert_eq!(count(&html, ".ux-upload__dropzone"), 1);
    assert_eq!(count(&html, ".ux-upload__input"), 1);
    assert_eq!(count(&html, ".ux-upload__list > .ux-upload__dropzone"), 1);
    assert_eq!(
        attr(&upload, "data-ux-upload-layout").as_deref(),
        Some("dropzone")
    );
    assert_attr_contains("ux-upload--previews", &upload, "class");
    assert_eq!(count(&html, "[data-test-upload-global-theme]"), 1);
}

#[rstest]
fn testDropzoneRendersASeparatePickerInstruction() {
    let html = Render {
        layout: Some("dropzone"),
        ..Render::default()
    }
    .render();

    let instruction = filter(&html, ".ux-upload__instruction");
    assert_eq!(text(&instruction), "Drop files here or click to browse");
    assert_eq!(instruction.node_name().unwrap(), "span");
    assert_eq!(attr(&filter(&html, ".ux-upload__dropzone"), "role"), None);
    assert_eq!(
        attr(&filter(&html, ".ux-upload__input"), "aria-label").as_deref(),
        Some("File upload area. Drop files or press to browse.")
    );
}

#[rstest]
fn testApplicationFormThemeCanOverrideOneBlockAndRenderItsParent() {
    let html = Render {
        layout: Some("dropzone"),
        theme: Some("upload_application_theme.html.twig"),
        ..Render::default()
    }
    .render();

    let r#override = filter(&html, "[data-test-upload-dropzone-block-override]");
    assert_eq!(r#override.count(), 1);
    assert_eq!(count(&r#override, ".ux-upload__dropzone"), 1);
    assert_eq!(count(&r#override, ".ux-upload__input"), 1);
}

#[rstest]
fn testRootAttributesUseSymfonyFormEscapingAndBooleanSemantics() {
    let html = Render {
        attributes: true,
        ..Render::default()
    }
    .render();

    let upload = filter(&html, ".ux-upload");
    assert_attr_contains("document-upload", &upload, "class");
    assert_attr_contains("symfony--ux-upload--upload", &upload, "data-controller");
    assert_attr_contains("test-widget", &upload, "data-controller");
    assert_eq!(
        attr(&upload, "data-label").as_deref(),
        Some("\"><script data-test-injected-script>alert(1)</script>")
    );
    assert_eq!(attr(&upload, "data-ready").as_deref(), Some("data-ready"));
    assert_eq!(attr(&upload, "data-omitted"), None);

    let input = filter(&html, ".ux-upload__input");
    assert_attr_contains("document-file-input", &input, "class");
    assert_eq!(attr(&input, "capture").as_deref(), Some("environment"));
    assert_eq!(
        attr(&input, "data-input-label").as_deref(),
        Some("native-file-input")
    );
    assert_ne!(
        attr(&input, "id").as_deref(),
        Some("application-controlled-id")
    );
    assert_eq!(attr(&input, "type").as_deref(), Some("file"));
    // The widget owns these: an application attribute must not take them over.
    assert_ne!(
        attr(&input, "name").as_deref(),
        Some("application-controlled-name")
    );
    for attribute in ["value", "multiple", "required", "disabled"] {
        assert_eq!(attr(&input, attribute), None, "{attribute}");
    }
    // The injected markup must survive as text, never as an element.
    assert_eq!(count(&html, "script[data-test-injected-script]"), 0);
}

#[rstest]
fn testFormRowRendersLabelHelpAndTransformationErrorsOnTheNativeInput() {
    let html = Render {
        layout: Some("dropzone"),
        row: true,
        invalid: true,
        attributes: true,
        ..Render::default()
    }
    .render();

    let row = filter(&html, "[data-test-row]");
    let input = filter(&row, ".ux-upload__input");
    let input_id = attr(&input, "id").unwrap();
    let label = filter(&row, "label[data-test-label]");
    assert_eq!(text(&label), "Attachments");
    assert_eq!(attr(&label, "for").as_ref(), Some(&input_id));
    assert_eq!(
        text(&filter(&row, "[data-test-help]")),
        "Upload one or more documents."
    );
    assert_eq!(text(&filter(&row, "ul li")), INVALID_REFERENCE);
    assert_eq!(attr(&input, "aria-invalid").as_deref(), Some("true"));
    for id in [format!("{input_id}_help"), format!("{input_id}_error1")] {
        assert_attr_contains(&id, &input, "aria-describedby");
        assert_eq!(count(&row, &format!("#{id}")), 1);
    }
    // Without JavaScript the browser submits the file input: the token field
    // stays disabled until the Stimulus controller takes the submission over.
    let hidden = filter(&row, "input[type=\"hidden\"]");
    assert_eq!(
        attr(&hidden, "name").as_deref(),
        Some("document[attachments]")
    );
    assert!(attr(&hidden, "disabled").is_some());
    assert_eq!(
        attr(&input, "name").as_deref(),
        Some("document[attachments]")
    );
}

#[rstest]
#[case::bootstrap(
    "bootstrap_5_layout.html.twig",
    ".mb-3 > label.form-label",
    ".mb-3 .invalid-feedback"
)]
#[case::tailwind(
    "tailwind_2_layout.html.twig",
    ".mb-6 > label.block",
    ".mb-6 .text-red-700"
)]
fn testFormRowDelegatesToTheActiveApplicationFormTheme(
    #[case] theme: &'static str,
    #[case] label: &str,
    #[case] error: &str,
) {
    let html = Render {
        row: true,
        invalid: true,
        theme: Some(theme),
        ..Render::default()
    }
    .render();
    assert_eq!(text(&filter(&html, label)), "Attachments");
    assert_eq!(text(&filter(&html, error)), INVALID_REFERENCE);
}

#[rstest]
fn testOptionalPresentationBlocksCanBeEmptied() {
    let html = Render {
        theme: Some("upload_minimal_theme.html.twig"),
        ..Render::default()
    }
    .render();
    assert_eq!(count(&html, ".ux-upload"), 1);
    for block in ["visual", "progress", "actions", "summary", "errors"] {
        assert_eq!(count(&html, &format!(".ux-upload__{block}")), 0, "{block}");
    }
}

#[rstest]
fn testPickerMergesAllDropzoneActions() {
    let html = Render::default().render();
    let dropzone = filter(
        &html,
        "[data-symfony--ux-upload--upload-target=\"dropzone\"]",
    );
    let actions = attr(&dropzone, "data-action").unwrap();
    for action in ["dragover", "dragleave", "drop", "paste"] {
        let expected = format!("{action}->symfony--ux-upload--upload#{action}");
        assert!(
            actions.contains(&expected),
            "{expected} is not in {actions}"
        );
    }
    assert_eq!(actions.matches("->").count(), 4);
}

#[rstest]
fn testManualUploadButtonIsRenderedInsideControllerScope() {
    let html = Render {
        manual: true,
        ..Render::default()
    }
    .render();
    let button = filter(&html, ".ux-upload > .ux-upload__start");
    assert_eq!(button.count(), 1);
    assert_eq!(
        attr(&button, "data-action").as_deref(),
        Some("symfony--ux-upload--upload#startAll")
    );
}

/// The recorded markup has `CSRF` and `POLICY` for the tokens.
fn without_tokens(html: &str) -> String {
    ["csrf-token-value=\"", "policy-token-value=\""]
        .into_iter()
        .zip(["CSRF", "POLICY"])
        .fold(html.to_owned(), |html, (attribute, name)| {
            let Some(start) = html.find(attribute).map(|at| at + attribute.len()) else {
                return html;
            };
            let length = html[start..].find('"').expect("the end of the attribute");
            format!("{}{name}{}", &html[..start], &html[start + length..])
        })
}

/// The whole markup is that of PHP.
#[rstest]
#[case::default("default")]
#[case::dropzone("dropzone")]
#[case::manual("manual")]
#[case::constraints("constraints")]
#[case::invalid("invalid")]
#[case::disabled("disabled")]
fn the_markup_is_that_of_php(#[case] name: &str) {
    let recorded = &DATA["renderings"][name];
    let kernel = boot(TestKernel::Rendering).unwrap();
    let factory = form_factory_of(&kernel.get("test.form.factory")).unwrap();
    let options = json(recorded["options"].to_string());
    let form = factory
        .create(upload_type::CLASS, Value::Null, options)
        .unwrap();
    if recorded["invalid"] == true {
        form.submit(Value::from("{invalid"), true).unwrap();
    }
    let view = form.create_view(None).unwrap();
    let twig = EnvironmentObject::of(&kernel.get("test.twig")).unwrap();
    let template = format!("render/{}/default", recorded["function"].as_str().unwrap());
    let html = twig
        .render(
            template.as_bytes(),
            php_array! { "upload_field" => view_object(&view) },
        )
        .unwrap();
    let html = String::from_utf8(html).unwrap();
    assert_eq!(without_tokens(&html), recorded["html"].as_str().unwrap());
}
