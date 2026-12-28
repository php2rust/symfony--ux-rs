//! tests/Unit/Twig/UXIconRuntimeTest.php. The mocks are a renderer that
//! records its calls and a logger that records its warnings.
//!
//! Upstream: symfony/ux-icons tests/Unit/Twig/UXIconRuntimeTest.php

use std::sync::Mutex;

use php_value::object::StringableObject;
use php_value::{PhpArray, Value};
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::rstest;
use symfony_ux_icons::exception::{Error, IconNotFoundException};
use symfony_ux_icons::icon_renderer_interface::IconRendererInterface;
use symfony_ux_icons::twig::ux_icon_runtime::{NotFound, UXIconRuntime};
use twig_html_extra::runtime::{html_attr_type, html_attr_value};

use crate::{array, strings};

/// The calls of `renderIcon()`, shared with the test.
type Calls = &'static Mutex<Vec<(String, PhpArray)>>;

/// A mock `IconRendererInterface`: records each call, then returns its
/// result.
struct Renderer {
    calls: Calls,
    result: Result<String, Error>,
}

impl IconRendererInterface for Renderer {
    fn render_icon(&self, name: &str, attributes: &PhpArray) -> Result<String, Error> {
        self.calls
            .lock()
            .unwrap()
            .push((name.to_owned(), attributes.clone()));
        self.result.clone()
    }
}

/// A mock `LoggerInterface`: records each message and level.
struct Logger(&'static Mutex<Vec<(LogLevel, String)>>);

impl LoggerInterface for Logger {
    fn log(&self, level: LogLevel, message: &str, _context: Context) {
        self.0.lock().unwrap().push((level, message.to_owned()));
    }
}

fn calls() -> Calls {
    Box::leak(Box::new(Mutex::new(Vec::new())))
}

#[rstest]
fn testRenderIconIgnoreNotFound() {
    let not_found = || -> Result<String, Error> {
        Err(IconNotFoundException::new("Icon \"foo\" not found.").into())
    };
    let warnings: &'static Mutex<Vec<(LogLevel, String)>> =
        Box::leak(Box::new(Mutex::new(Vec::new())));

    let runtime = UXIconRuntime::new(
        Box::new(Renderer {
            calls: calls(),
            result: not_found(),
        }),
        NotFound::Ignore,
        Some(Box::new(Logger(warnings))),
    );
    assert_eq!(
        "",
        runtime.render_icon("not_found", &PhpArray::new()).unwrap()
    );
    // $logger->expects($this->once())->method('warning')->with('Icon "foo" not found.')
    assert_eq!(
        vec![(LogLevel::Warning, "Icon \"foo\" not found.".to_owned())],
        *warnings.lock().unwrap()
    );

    let runtime = UXIconRuntime::new(
        Box::new(Renderer {
            calls: calls(),
            result: not_found(),
        }),
        NotFound::Throw,
        None,
    );
    let error = runtime
        .render_icon("not_found", &PhpArray::new())
        .unwrap_err();
    assert_eq!(
        "Symfony\\UX\\Icons\\Exception\\IconNotFoundException",
        error.class()
    );
}

#[rstest]
fn testRenderIconResolvesAttributeValues() {
    let calls = calls();
    let runtime = UXIconRuntime::new(
        Box::new(Renderer {
            calls,
            result: Ok("<svg></svg>".to_owned()),
        }),
        NotFound::Throw,
        None,
    );

    let attributes = array(vec![
        (
            "data-action",
            html_attr_type(&Value::from("click->menu#toggle"), b"sst").unwrap(),
        ),
        (
            "class",
            Value::Array(PhpArray::list([Value::from("a"), Value::from("b")])),
        ),
        ("aria-expanded", Value::Bool(false)),
        ("data-open", Value::Bool(true)),
        ("hidden", Value::Bool(true)),
        (
            "title",
            StringableObject::object("Stringable@anonymous", "User"),
        ),
        ("gone", Value::Null),
    ]);
    assert_eq!(
        "<svg></svg>",
        runtime.render_icon("foo", &attributes).unwrap()
    );

    let mut expected = strings(&[
        ("data-action", "click->menu#toggle"),
        ("class", "a b"),
        ("aria-expanded", "false"),
        ("data-open", "true"),
        ("hidden", ""),
        ("title", "User"),
    ]);
    expected.insert("gone", Value::Bool(false));
    // $renderer->expects($this->once())->method('renderIcon')->with('foo', identicalTo(...))
    assert_eq!(vec![("foo".to_owned(), expected)], *calls.lock().unwrap());
}

/// JSON in a constant, as clippy reads braces in a `#[case]` string as
/// format arguments.
const DATA_CONFIG: &str = r#"{"a":1}"#;

/// `provideStringAttributes()`.
#[rstest]
#[case::class("class", "size-4 text-muted")]
#[case::empty_string("class", "")]
#[case::aria_with_true("aria-hidden", "true")]
#[case::aria_with_false("aria-expanded", "false")]
#[case::data_with_a_word("data-icon", "inline-start")]
#[case::data_with_json("data-config", DATA_CONFIG)]
#[case::data_with_true("data-open", "true")]
#[case::style("style", "color: red; width: 1em")]
#[case::numeric_string("width", "24")]
#[case::zero("width", "0")]
#[case::quotes_and_entities("title", "a \"b\" & <c>")]
#[case::utf_8("title", "Étoile ★")]
fn testStringAttributesReachTheRendererExactlyAsHtmlAttrValueWouldLeaveThem(
    #[case] name: &str,
    #[case] value: &str,
) {
    assert_eq!(
        Some(value.as_bytes().to_vec()),
        html_attr_value(name.as_bytes(), &Value::from(value)).unwrap()
    );
    let calls = calls();
    let runtime = UXIconRuntime::new(
        Box::new(Renderer {
            calls,
            result: Ok("<svg></svg>".to_owned()),
        }),
        NotFound::Throw,
        None,
    );

    let attributes = strings(&[(name, value)]);
    runtime.render_icon("foo", &attributes).unwrap();

    assert_eq!(vec![("foo".to_owned(), attributes)], *calls.lock().unwrap());
}
