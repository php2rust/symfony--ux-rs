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
use symfony_ux_live_component::twig::deterministic_twig_id_calculator::DeterministicTwigIdCalculator;
use symfony_ux_live_component::twig::live_component_extension::LiveComponentExtension;

use crate::generated::fixtures::TEMPLATES;
use crate::testing_deterministic_id_twig_extension::TestingDeterministicIdTwigExtension;

thread_local! {
    /// `ux.live_component.deterministic_id_calculator` of the test.
    static CALCULATOR: DeterministicTwigIdCalculator = DeterministicTwigIdCalculator::new();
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
    let error = DeterministicTwigIdCalculator::new()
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
