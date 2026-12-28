//! Port of tests/Integration/Twig/DeterministicTwigIdCalculatorTest.php.
//! Upstream renders `deterministic_id.html.twig` with the test kernel's
//! `twig` service; here the environment has the kernel's extensions and
//! the compiled fixture templates, and the calculator is the one
//! `get_id_for_test` (the fixture `TestingDeterministicIdTwigExtension`)
//! calls. `services_resetter` resets the calculator, as the kernel's does
//! (the service has the `kernel.reset` tag).
//!
//! Upstream: symfony/ux-live-component tests/Integration/Twig/DeterministicTwigIdCalculatorTest.php
#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions and loader as Rc, as PHP shares them"
)]

use std::rc::Rc;

use ::twig::loader::CompiledArrayLoader;
use ::twig::runtime::{Call, R};
use ::twig::{Environment, EnvironmentOptions};
use php_value::{PhpArray, Value};
use rstest::{fixture, rstest};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_ux_live_component::twig::deterministic_twig_id_calculator::DeterministicTwigIdCalculator;
use symfony_ux_live_component::twig::live_component_extension::LiveComponentExtension;

use crate::generated::fixtures::TEMPLATES;
use crate::test_kernel::{add_template_map, kernel_test_case, one_at_a_time};
use crate::testing_deterministic_id_twig_extension::TestingDeterministicIdTwigExtension;

const CLASS: &str =
    "Symfony\\UX\\LiveComponent\\Tests\\Integration\\DeterministicTwigIdCalculatorTest";

thread_local! {
    /// `ux.live_component.deterministic_id_calculator` of the test.
    static CALCULATOR: DeterministicTwigIdCalculator = DeterministicTwigIdCalculator::default();
}

/// `TestingDeterministicIdTwigExtension::getIdForTest()`.
pub fn get_id_for_test(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    let id = CALCULATOR.with(|calculator| calculator.calculate_deterministic_id(true, None))?;
    Ok(Value::from(id.as_str()))
}

/// `self::getContainer()->get('twig')`.
#[fixture]
fn twig() -> Environment {
    CALCULATOR.with(DeterministicTwigIdCalculator::reset);
    let options = EnvironmentOptions {
        debug: true,
        strict_variables: true,
        ..EnvironmentOptions::default()
    };
    let env = Environment::with_options(
        vec![
            Rc::new(LiveComponentExtension),
            Rc::new(TestingDeterministicIdTwigExtension),
        ],
        options,
    )
    .unwrap();
    env.set_loader(Rc::new(CompiledArrayLoader {
        templates: TEMPLATES,
    }));
    env
}

fn render(twig: &Environment) -> String {
    String::from_utf8(
        twig.render(b"deterministic_id.html.twig", PhpArray::new())
            .unwrap(),
    )
    .unwrap()
}

#[rstest]
fn testReturnsDeterministicId(twig: Environment) {
    let rendered = render(&twig);
    assert!(rendered.contains(r#"Deterministic Id Line1-1: "live-3860148629-0""#));
    assert!(rendered.contains(r#"Deterministic Id Line1-2: "live-3860148629-1""#));
    assert!(rendered.contains(r#"Deterministic Id Line3: "live-136007865-0""#));

    // what if deterministic_id.html.twig is included by another file?
    CALCULATOR.with(DeterministicTwigIdCalculator::reset);
    assert!(rendered.contains(r#"Deterministic Id Line1-1: "live-3860148629-0""#));
    assert!(rendered.contains(r#"Deterministic Id Line1-2: "live-3860148629-1""#));
    assert!(rendered.contains(r#"Deterministic Id Line3: "live-136007865-0""#));
}

#[rstest]
fn testUsesTheTemplateBeingRenderedNotTheIncludingOne(twig: Environment) {
    let rendered = String::from_utf8(
        twig.render(b"includes_deterministic_id.html.twig", PhpArray::new())
            .unwrap(),
    )
    .unwrap();

    assert!(rendered.contains(r#"Deterministic Id Line1-1: "live-3860148629-0""#));
    assert!(rendered.contains(r#"Deterministic Id Line1-2: "live-3860148629-1""#));
    assert!(rendered.contains(r#"Deterministic Id Line3: "live-136007865-0""#));
}

/// The stack of rendered components resets the calculator: this test
/// needs the kernel's `twig`.
#[test]
fn testIsResetBetweenTopLevelComponents() {
    let _one = one_at_a_time();
    let case = kernel_test_case(CLASS);
    let twig = case
        .with_test_container(|container| {
            add_template_map(
                container,
                "d9bcb8935cbb4282ac5d227fc82ae782",
                "components/todo_list.html.twig",
            )?;
            container.get("twig", InvalidBehavior::Exception)
        })
        .unwrap()
        .expect("twig");
    let render = || {
        twig.as_object()
            .and_then(|twig| {
                twig.call_method("render", &[Value::from("render_todo_list.html.twig")])
            })
            .expect("render()")
            .expect("render()")
            .to_php_string()
            .expect("a string")
            .to_string_lossy()
            .into_owned()
    };

    render();
    let rendered = render();

    assert!(rendered.contains(r#"id="live-1715058793-0""#), "{rendered}");
    assert!(rendered.contains(r#"id="live-1715058793-1""#), "{rendered}");
    case.tear_down().unwrap();
}

#[rstest]
fn testIsResetBetweenRequests(twig: Environment) {
    render(&twig);
    // self::getContainer()->get('services_resetter')->reset()
    CALCULATOR.with(DeterministicTwigIdCalculator::reset);
    let rendered = render(&twig);

    assert!(rendered.contains(r#"Deterministic Id Line1-1: "live-3860148629-0""#));
    assert!(rendered.contains(r#"Deterministic Id Line3: "live-136007865-0""#));
}

/// Without a template rendering, upstream's `LogicException`.
#[rstest]
fn outside_of_a_template() {
    let error = DeterministicTwigIdCalculator::default()
        .calculate_deterministic_id(true, None)
        .unwrap_err();
    assert_eq!(
        (
            error.class.as_str(),
            error.message.to_string_lossy().as_ref()
        ),
        (
            "LogicException",
            "Could not determine template while generating deterministic id."
        )
    );
}
