//! The kernel tests' templates: the cases of their data providers,
//! recorded with what the PHP kernel renders
//! (`data/create_template.json`, `scripts/record.sh turbo-templates`),
//! and `getContainer()->get('twig')->createTemplate($template)->render($context)`.
//!
//! Upstream: none

use php_value::object::GenericObject;
use php_value::{Key, PhpArray, Value};
use serde_json::Value as Json;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_ux_turbo::php::declare_class;

use crate::test_kernel::{kernel_test_case, one_at_a_time};

/// `Book::class` (tests/Fixtures/Book.php).
pub const BOOK: &str = "Symfony\\UX\\Turbo\\Tests\\Fixtures\\Book";

/// The recording.
fn data() -> Json {
    serde_json::from_str(include_str!("data/create_template.json")).expect("create_template.json")
}

/// One case of a data provider.
pub struct Case {
    pub template: String,
    pub context: PhpArray,
    pub expected: Option<String>,
    /// What the PHP kernel rendered (`Ok`), or the class and message of
    /// what it threw.
    pub rendered: Result<String, (String, String)>,
}

/// `$book = new Book(); $book->id = $id;`.
fn book(id: i64) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("id", Value::Int(id));
    Value::new_object(GenericObject::new(BOOK, properties))
}

/// The context of a case: `{"Book": id}` is the Book fixture.
fn context(json: &Json) -> PhpArray {
    let mut context = PhpArray::new();
    if let Some(vars) = json.as_object() {
        for (name, value) in vars {
            let value = value
                .get("Book")
                .and_then(Json::as_i64)
                .map_or_else(|| Value::from(value.as_str().unwrap_or_default()), book);
            context.insert(Key::from(name.as_str()), value);
        }
    }
    context
}

/// Case `index` of the provider (or test method) `key`.
pub fn case(key: &str, index: usize) -> Case {
    let data = data();
    let case = &data["cases"][key][index];
    Case {
        template: case[1].as_str().expect("template").to_owned(),
        context: context(&case[2]),
        expected: case[3].as_str().map(str::to_owned),
        rendered: case[4].as_str().map_or_else(
            || {
                let thrown = |index: usize| case[4][index].as_str().expect("thrown").to_owned();
                Err((thrown(0), thrown(1)))
            },
            |rendered| Ok(rendered.to_owned()),
        ),
    }
}

/// `self::getContainer()->get('twig')->createTemplate($template)->render($context)`
/// in the test class `class`: the output, or the class and message of
/// what it threw.
pub fn render(
    class: &'static str,
    template: &str,
    context: PhpArray,
) -> Result<String, (String, String)> {
    render_in(class, template, context, None)
}

/// [`render`] while `request` is the current request.
pub fn render_in(
    class: &'static str,
    template: &str,
    context: PhpArray,
    request: Option<&RequestHandle>,
) -> Result<String, (String, String)> {
    let _one = one_at_a_time();
    // The autoloader knows the fixture class (class_exists()).
    declare_class(BOOK);
    let test = kernel_test_case(class);
    let twig = test
        .with_test_container(|container| container.get("twig", InvalidBehavior::Exception))
        .expect("container")
        .expect("twig");
    let environment = EnvironmentObject::of(&twig).expect("a Twig environment");
    if let Some(request) = request {
        let request_stack = test
            .with_test_container(|container| {
                container.get("request_stack", InvalidBehavior::Exception)
            })
            .expect("container")
            .expect("request_stack");
        RequestStackObject::stack(&request_stack)
            .expect("a RequestStack")
            .push(request.clone());
    }
    let output = environment
        .create_template(template.as_bytes(), None)
        .and_then(|template| template.render(context))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|e| {
            (
                e.class().to_owned(),
                String::from_utf8_lossy(e.message()).into_owned(),
            )
        });
    test.tear_down().expect("tearDown()");
    output
}

/// A service of the booted kernel.
pub fn service(class: &'static str, id: &str) -> Value {
    let _one = one_at_a_time();
    let test = kernel_test_case(class);
    let service = test
        .with_test_container(|container| container.get(id, InvalidBehavior::Exception))
        .expect("container")
        .expect(id);
    test.tear_down().expect("tearDown()");
    service
}
