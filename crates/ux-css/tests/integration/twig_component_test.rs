//! Port of `Symfony\UX\Css\Tests\Integration\TwigComponentTest`.
//!
//! Upstream: symfony/ux-css tests/Integration/TwigComponentTest.php

use php_value::PhpArray;

use super::test_kernel::{App, Options, Project};
use super::{assert_contains, hash};
use crate::{at, json_file, text};

/// `$this->render($template, $context)`: the components and the config are
/// in the set `component` of `tests/fixtures/templates.json`.
#[track_caller]
fn render(template: &str, context: PhpArray) -> String {
    let set = json_file("templates.json");
    let project = Project::new(&["templates/components"]);
    for (name, code) in &at(&set, &["component", "files"]) {
        project.write_template(&crate::key(name), text(code), true);
    }
    App::boot(Options {
        config: at(&set, &["component", "config"]),
        project_dir: Some(project.dir.clone()),
        with_twig_component: true,
        ..Options::default()
    })
    .unwrap()
    .render(template, context)
    .unwrap()
}

#[test]
fn testTheCallerClassListWins() {
    let html = render(
        "<twig:Button class=\"{{ css({ p: 'lg' }) }}\" />",
        PhpArray::new(),
    );
    assert_contains("class=\"c_primary p_lg\"", &html);
}

#[test]
fn testTheDynamicPropSyntaxWorksToo() {
    let html = render(
        "<twig:Button :class=\"css({ p: 'lg' })\" />",
        PhpArray::new(),
    );
    assert_contains("class=\"c_primary p_lg\"", &html);
}

#[test]
fn testARuntimeValueTakesPartInTheMerge() {
    let html = render(
        "<twig:Button class=\"{{ css({ p: size }) }}\" />",
        hash("size", "lg"),
    );
    assert_contains("class=\"c_primary p_lg\"", &html);
}

#[test]
fn testAPlainStringIsAppended() {
    let html = render("<twig:Button class=\"card\" />", PhpArray::new());
    assert_contains("class=\"p_md c_primary card\"", &html);
}

#[test]
fn testWithoutClassTheDefaultsApply() {
    let html = render("<twig:Button />", PhpArray::new());
    assert_contains("class=\"p_md c_primary\"", &html);
}

#[test]
fn testACvaComponentRendersItsVariantClasses() {
    let html = render("<twig:Badge size=\"lg\" />", PhpArray::new());
    assert_contains("class=\"c_primary px_lg\"", &html);
}

#[test]
fn testACvaComponentWithoutPropsRendersItsDefaultVariant() {
    let html = render("<twig:Badge />", PhpArray::new());
    assert_contains("class=\"c_primary px_md\"", &html);
}

#[test]
fn testTheCallerClassListWinsOverACvaVariant() {
    let html = render(
        "<twig:Badge size=\"lg\" class=\"{{ css({ px: 'md' }) }}\" />",
        PhpArray::new(),
    );
    assert_contains("class=\"c_primary px_md\"", &html);
}
