//! Port of tests/Functional/CalendarLocaleRenderingTest.php.
//!
//! The Shadcn calendar formats its labels server-side, while its Stimulus
//! controller re-formats them client-side with `Intl.DateTimeFormat`.
//! Both sides must resolve the same locale, so the template resolves the
//! locale and exposes it through `data-calendar-locale-value`.
//!
//! Upstream: symfony/ux-toolkit tests/Functional/CalendarLocaleRenderingTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps its kernel and the one-at-a-time lock until the test ends, when PHPUnit's tearDown() runs"
)]

use php_intl::Locale;
use php_value::{Handle, PhpArray};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_ux_toolkit::dependency_injection::service_objects::{
    KitContextRunnerObject, KitFactoryObject,
};

use crate::kernel_case::Case;
use crate::support::kits_dir;

const CLASS: &str = "Symfony\\UX\\Toolkit\\Tests\\Functional\\CalendarLocaleRenderingTest";

/// `setUp()` and `tearDown()`: the default locale is put back.
struct DefaultLocale(String);

impl DefaultLocale {
    fn new() -> Self {
        Self(Locale::get_default())
    }
}

impl Drop for DefaultLocale {
    fn drop(&mut self) {
        Locale::set_default(&self.0);
    }
}

/// `renderInRequestLocale($locale, $code)`.
fn render_in_request_locale(locale: &str, code: &str) -> String {
    let case = Case::new(CLASS);

    let request_stack =
        RequestStackObject::stack(&case.get("request_stack")).expect("a RequestStack");

    let request = Handle::new(Request::create("/").unwrap());
    request.with_mut(|request| request.set_locale(locale));
    request_stack.push(request);

    let kit_factory =
        KitFactoryObject::of(&case.get("ux_toolkit.kit.kit_factory")).expect("a KitFactory");
    let kit = kit_factory
        .create_kit_from_absolute_path(&format!("{}/shadcn", kits_dir()))
        .unwrap();

    let kit_context_runner =
        KitContextRunnerObject::runner(&case.get("ux_toolkit.kit.kit_context_runner")).unwrap();
    let twig = case.twig().environment().unwrap();
    let rendered = twig
        .create_template(code.as_bytes(), None)
        .and_then(|template| {
            kit_context_runner.run_for_kit(&kit, |_| template.render(&twig, PhpArray::new()), None)
        });
    request_stack.pop();

    String::from_utf8(rendered.unwrap()).unwrap()
}

#[test]
fn testItFormatsWithTheRequestLocaleAndExposesItToTheController() {
    let _locale = DefaultLocale::new();
    let rendered_code = render_in_request_locale(
        "fr",
        r#"<twig:Calendar month="2026-09-01" today="2026-09-01" />"#,
    );

    assert!(rendered_code.contains(r#"data-calendar-locale-value="fr""#));
    assert!(rendered_code.contains("septembre 2026"));
}

#[test]
fn testTheLocalePropWinsOverTheRequestLocale() {
    let _locale = DefaultLocale::new();
    let rendered_code = render_in_request_locale(
        "fr",
        r#"<twig:Calendar month="2026-09-01" today="2026-09-01" locale="en" />"#,
    );

    assert!(rendered_code.contains(r#"data-calendar-locale-value="en""#));
    assert!(rendered_code.contains("September 2026"));
}
