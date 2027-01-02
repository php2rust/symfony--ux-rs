//! Port of `Symfony\UX\Css\Tests\Integration\CssFunctionTest`.
//!
//! PHP's compiled template calls the class `CssRuntime` for the classes
//! that it does not know, and makes a `CssClassList` of those it knows.
//! Here, these are functions of the module `css_runtime`.
//!
//! Upstream: symfony/ux-css tests/Integration/CssFunctionTest.php

#[expect(clippy::disallowed_types, reason = "twig shares its extensions (Rc)")]
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Thrown, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_twig_bridge::service::{ExtensionObject, RuntimeObject};
use symfony_ux_css::css_generator::{CssGenerator, Format};
use symfony_ux_css::engine::class_name_generator::ClassNameGenerator;
use symfony_ux_css::engine::{Engine, css_escaper};
use symfony_ux_css::twig::css_node_visitor::CssNodeVisitor;
use symfony_ux_css::twig::{css_runtime, css_syntax_error};
use twig::Environment;
use twig::extension::Extension;
use twig::extension::sandbox::SandboxExtension;
use twig::interpreter::functions::missing;
use twig::loader::CompiledArrayLoader;
use twig::runtime_loader::FactoryRuntimeLoader;
use twig::sandbox::SecurityPolicy;
use twig::source::Source;

use super::test_kernel::{App, Options};
use super::{assert_contains, assert_not_contains, generated, hash, message};
use crate::{assert_same_list, json};

/// `self::CONFIG`.
const CONFIG: &str = r##"{
    "tokens": {
        "colors": {"red": "#f00", "blue": "#00f"},
        "spacing": {"md": "1rem", "lg": "2rem"}
    },
    "semantic_tokens": {"colors": {"primary": "{colors.red}", "fg": "{colors.blue}"}}
}"##;

/// The call of the escaper (`->escape(` in PHP).
const ESCAPER: &str = "rt::core::escape(";

/// The call that gives a class list whose classes are known.
const CLASS_LIST: &str = "css_runtime::class_list_function";

fn boot(debug: bool) -> App {
    App::boot(Options {
        config: json(CONFIG),
        debug,
        ..Options::default()
    })
    .unwrap()
}

/// `$this->render($template, $context)`.
#[track_caller]
fn render(template: &str, context: PhpArray) -> String {
    boot(true).render(template, context).unwrap()
}

/// `$this->compile($template)`.
#[track_caller]
fn compile(template: &str) -> String {
    boot(true).compile(template).unwrap()
}

/// Whether a compiled template calls the runtime for some classes
/// (`CssRuntime` in PHP).
fn calls_the_runtime(compiled: &str) -> bool {
    ["css_runtime::css_function", "css_runtime::append_function"]
        .iter()
        .any(|function| compiled.contains(function))
}

/// `assertStringNotContainsString('CssRuntime', $compiled)`.
#[track_caller]
fn assert_no_runtime(compiled: &str) {
    assert!(!calls_the_runtime(compiled), "{compiled}");
}

/// `assertStringContainsString('CssRuntime', $compiled)`.
#[track_caller]
fn assert_runtime(compiled: &str) {
    assert!(calls_the_runtime(compiled), "{compiled}");
}

/// The message of a `RuntimeError`.
#[track_caller]
fn runtime_error(rendered: Result<String, Thrown>) -> String {
    let error = rendered.unwrap_err();
    assert_eq!("Twig\\Error\\RuntimeError", error.class);
    message(&error)
}

#[test]
fn testAConstantHashCompilesToItsClasses() {
    let template =
        "<div class=\"{{ css({ p: 'md', color: 'primary', _hover: { color: 'fg' } }) }}\"></div>";
    let html = render(template, PhpArray::new());
    let compiled = compile(template);
    assert_eq!("<div class=\"p_md c_primary hover:c_fg\"></div>", html);
    assert_contains("\"p_md c_primary hover:c_fg\"", &compiled);
    assert_no_runtime(&compiled);
}

#[rstest]
#[case::static_hash("css({ p: 'md', color: 'primary' })", "p_md c_primary")]
#[case::ternary_of_values("css({ p: 'md', color: active ? 'primary' : 'fg' })", "p_md c_primary")]
#[case::ternary_of_hashes("css(active ? { color: 'primary' } : { p: 'lg' })", "c_primary")]
#[case::set_constant("css(styles)", "c_primary p_md")]
#[case::dynamic_hash("css(dynamic)", "p_md hover:c_fg")]
#[case::hash_with_a_spread("css({ ...dynamic, color: 'primary' })", "p_md hover:c_fg c_primary")]
#[case::null("css(null)", "EMPTY")]
#[case::empty_hash("css({})", "EMPTY")]
fn testEveryCallReturnsAClassList(#[case] call: &str, #[case] expected: &str) {
    let template = format!(
        "{{% set styles = {{ color: 'primary', p: 'md' }} %}}{{% set list = {call} %}}{{{{ list.value ?? 'EMPTY' }}}}"
    );
    let context = json(r#"{"active": true, "dynamic": {"p": "md", "_hover": {"color": "fg"}}}"#);
    assert_eq!(expected, render(&template, context));
}

#[rstest]
#[case::static_hash("{{ css({ p: 'md', color: 'primary' }) }}")]
#[case::ternary_of_values("{{ css({ p: 'md', color: active ? 'primary' : 'fg' }) }}")]
#[case::ternary_of_hashes("{{ css(active ? { color: 'primary' } : { p: 'lg' }) }}")]
#[case::class_that_needs_escaping("{{ css({ w: '[a&b]' }) }}")]
#[case::without_autoescaping(
    "{% autoescape false %}{{ css({ p: 'md', color: 'primary' }) }}{% endautoescape %}"
)]
fn testAPrintedCallBuildsNoClassList(#[case] template: &str) {
    assert_not_contains(CLASS_LIST, &compile(template));
}

#[rstest]
#[case::repeated_class("{{ css({ p: 'md', padding: active ? 'md' : 'lg' }) }}")]
#[case::empty_branch("{{ css({ p: 'md', color: active ? null : 'primary' }) }}")]
fn testAPrintedCallPrintsTheClassesOfItsClassList(#[case] template: &str) {
    assert_eq!("p_md", render(template, hash("active", true)));
}

#[test]
fn testTwoClassListsMergeThroughHtmlAttrMerge() {
    let html = render(
        "{{ html_attr({ class: css({ p: 'md', color: 'primary' }) }|html_attr_merge({ class: css({ padding: 'lg' }) })) }}",
        PhpArray::new(),
    );
    assert_contains("class=\"c_primary p_lg\"", &html);
}

#[test]
fn testAConditionalOverrideKeepsTheBaseValue() {
    let html = render(
        "{{ html_attr({ class: css({ p: 'md', color: 'primary' }) }|html_attr_merge({ class: css({ _hover: { p: 'lg' } }) })) }}",
        PhpArray::new(),
    );
    assert_contains("class=\"p_md c_primary hover:p_lg\"", &html);
}

/// A template whose classes are all known, for both values of `active`.
#[track_caller]
fn assert_both_branches(template: &str, when_active: &str, when_inactive: &str) {
    let app = boot(true);
    let html = |active: bool| app.render(template, hash("active", active)).unwrap();
    assert_eq!(when_active, html(true));
    assert_eq!(when_inactive, html(false));
    assert_no_runtime(&app.compile(template).unwrap());
}

#[test]
fn testATernaryWithConstantBranchesCompilesToBothClassLists() {
    assert_both_branches(
        "{{ css({ p: 'md', color: active ? 'primary' : 'fg' }) }}",
        "p_md c_primary",
        "p_md c_fg",
    );
}

#[test]
fn testATernaryOfHashesCompilesToBothClassLists() {
    assert_both_branches(
        "{{ css(active ? { color: 'primary' } : { p: 'lg' }) }}",
        "c_primary",
        "p_lg",
    );
}

#[test]
fn testATernaryOfHashesUnderAConditionCompilesToBothClassLists() {
    assert_both_branches(
        "{{ css({ p: 'md', _hover: active ? { color: 'primary' } : { color: 'fg' } }) }}",
        "p_md hover:c_primary",
        "p_md hover:c_fg",
    );
}

#[test]
fn testADynamicHashUnderAConditionIsResolvedAtRuntime() {
    let classes = render(
        "{{ css({ p: 'md', _hover: hoverStyles, md: wide }) }}",
        json(r#"{"hoverStyles": {"color": "fg"}, "wide": {"p": "lg"}}"#),
    );
    assert_eq!("p_md hover:c_fg md:p_lg", classes);
}

#[test]
fn testAHashWithASpreadIsResolvedAtRuntime() {
    let classes = render(
        "{{ css({ ...base, p: 'md' }) }}",
        json(r#"{"base": {"color": "fg"}}"#),
    );
    assert_eq!("c_fg p_md", classes);
}

#[test]
fn testAVariableSetOnceBeforeTheCallIsResolvedWhenTheTemplateCompiles() {
    let template = "{% set color = 'primary' %}\n{{ css({ color }) }}|{{ css({ color: color }) }}|{% if active %}{{ css({ color: color, p: 'md' }) }}{% endif %}";
    let html = render(template, hash("active", true));
    assert_eq!("c_primary|c_primary|c_primary p_md", html.trim());
    assert_no_runtime(&compile(template));
}

#[test]
fn testAHashSetOnceBeforeTheCallIsResolvedWhenTheTemplateCompiles() {
    let template = "{% set styles = { color: 'primary', p: 'md' } %}{{ css(styles) }}";
    assert_eq!("c_primary p_md", render(template, PhpArray::new()));
    assert_no_runtime(&compile(template));
}

#[rstest]
#[case::set_twice(
    "{% set color = 'fg' %}{% if active %}{% set color = 'primary' %}{% endif %}{{ css({ color }) }}"
)]
#[case::set_in_a_condition(
    "{% if active %}{% set color = 'primary' %}{% endif %}{{ css({ color }) }}"
)]
#[case::set_after_the_call("{{ css({ color }) }}{% set color = 'fg' %}")]
#[case::loop_variable(
    "{% for color in ['primary'] %}{% set color = 'fg' %}{% endfor %}{{ css({ color }) }}"
)]
#[case::for_target_after_a_set(
    "{% set color = 'fg' %}{% for color in ['primary'] %}{{ css({ color }) }}{% endfor %}"
)]
#[case::with(
    "{% set color = 'primary' %}{% with { color: 'fg' } %}{{ css({ color }) }}{% endwith %}"
)]
#[case::with_only(
    "{% set color = 'primary' %}{% with { color: 'fg' } only %}{{ css({ color }) }}{% endwith %}"
)]
#[case::whole_hash_under_with(
    "{% set styles = { color: 'primary' } %}{% with { styles: { color: 'fg' } } %}{{ css(styles) }}{% endwith %}"
)]
#[case::a_loop(
    "{% set loop = { color: 'primary' } %}{% for i in [1] %}{{ css(loop) }}{% endfor %}"
)]
fn testAVariableThatCanChangeIsResolvedAtRuntime(#[case] template: &str) {
    assert_runtime(&compile(template));
}

#[test]
fn testAFailedCompilationLeavesNoConstantForTheNextTemplates() {
    let app = boot(true);
    app.compile("{{ css({ colr: color }) }}").unwrap_err();
    for _ in 0..50 {
        app.compile("{% set color = 'primary' %}{{ css({ color }) }}")
            .unwrap();
        assert_runtime(&app.compile("{{ css({ color: color }) }}").unwrap());
    }
}

#[test]
fn testAnInvalidValueSetBeforeTheCallIsASyntaxError() {
    let error = boot(true)
        .compile("{% set color = 'primry' %}\n{{ css({ color }) }}")
        .unwrap_err();
    assert!(css_syntax_error::is(&error));
    assert_contains(
        "Unknown colors token \"primry\"",
        &String::from_utf8_lossy(error.message()),
    );
}

#[test]
fn testTheDynamicPartOfAHashIsResolvedAtRuntime() {
    let template = "{{ css({ p: 'md', _hover: { color: color } }) }}";
    assert_eq!("p_md hover:c_fg", render(template, hash("color", "fg")));
    assert_contains("\"p_md\"", &compile(template));
}

#[test]
fn testADynamicHashIsResolvedAtRuntime() {
    let styles = json(r#"{"p": "md", "md": {"p": "lg"}, "_hover": {"color": "primary"}}"#);
    assert_eq!(
        "p_md md:p_lg hover:c_primary",
        render("{{ css(styles) }}", hash("styles", styles))
    );
}

#[rstest]
#[case::flat(
    "{ display: 'flex', alignItems: 'center', gap: 'md', p: 'lg', color: 'primary' }",
    r#"{"display":"flex","alignItems":"center","gap":"md","p":"lg","color":"primary"}"#
)]
#[case::conditions("{ color: 'fg', _hover: { color: 'primary', bg: 'fg' }, _dark: { _focus: { color: 'primary' } } }", r#"{"color":"fg","_hover":{"color":"primary","bg":"fg"},"_dark":{"_focus":{"color":"primary"}}}"#)]
#[case::responsive(
    "{ p: { base: 'md', md: 'lg' }, lg: { display: 'grid' } }",
    r#"{"p":{"base":"md","md":"lg"},"lg":{"display":"grid"}}"#
)]
#[case::important_and_shorthand(
    "{ p: 'md!', _hover: { padding: 'lg' } }",
    r#"{"p":"md!","_hover":{"padding":"lg"}}"#
)]
#[case::selector("{ '&:hover': { color: 'fg' } }", r#"{"&:hover":{"color":"fg"}}"#)]
#[case::at_rule(
    "{ '@media (min-width: 1px)': { p: 'md' } }",
    r#"{"@media (min-width: 1px)":{"p":"md"}}"#
)]
#[case::breakpoint_under_a_condition(
    "{ _hover: { md: { p: 'lg' } } }",
    r#"{"_hover":{"md":{"p":"lg"}}}"#
)]
#[case::numbers(
    "{ zIndex: 10, opacity: 0.5, flexGrow: 1 }",
    r#"{"zIndex":10,"opacity":0.5,"flexGrow":1}"#
)]
fn testStaticAndDynamicCallsGiveTheSameClasses(#[case] hash_code: &str, #[case] styles: &str) {
    let app = boot(true);
    let dynamic_classes = app
        .render("{{ css(styles) }}", hash("styles", json(styles)))
        .unwrap();
    let static_classes = app
        .render(&format!("{{{{ css({hash_code}) }}}}"), PhpArray::new())
        .unwrap();
    assert_eq!(dynamic_classes, static_classes);
}

#[rstest]
#[case::flat(
    "{ display: 'flex', alignItems: 'center', gap: 'md', p: 'lg', color: 'primary' }",
    r#"{"display":"flex","alignItems":"center","gap":"md","p":"lg","color":"primary"}"#
)]
#[case::conditions("{ color: 'fg', _hover: { color: 'primary', bg: 'fg' }, _dark: { _focus: { color: 'primary' } } }", r#"{"color":"fg","_hover":{"color":"primary","bg":"fg"},"_dark":{"_focus":{"color":"primary"}}}"#)]
#[case::responsive(
    "{ p: { base: 'md', md: 'lg' }, lg: { display: 'grid' } }",
    r#"{"p":{"base":"md","md":"lg"},"lg":{"display":"grid"}}"#
)]
#[case::important_and_shorthand(
    "{ p: 'md!', _hover: { padding: 'lg' } }",
    r#"{"p":"md!","_hover":{"padding":"lg"}}"#
)]
#[case::selector("{ '&:hover': { color: 'fg' } }", r#"{"&:hover":{"color":"fg"}}"#)]
#[case::at_rule(
    "{ '@media (min-width: 1px)': { p: 'md' } }",
    r#"{"@media (min-width: 1px)":{"p":"md"}}"#
)]
#[case::breakpoint_under_a_condition(
    "{ _hover: { md: { p: 'lg' } } }",
    r#"{"_hover":{"md":{"p":"lg"}}}"#
)]
#[case::numbers(
    "{ zIndex: 10, opacity: 0.5, flexGrow: 1 }",
    r#"{"zIndex":10,"opacity":0.5,"flexGrow":1}"#
)]
fn testBothProducersGiveTheSameMergeKeys(#[case] _hash: &str, #[case] styles: &str) {
    let app = boot(true);
    let styles = json(styles);
    let engine = app.service::<Engine>("ux_css.engine");
    let runtime = app.service::<ClassNameGenerator>("ux_css.class_name_generator");
    let engine_classes: Vec<_> = engine.classes(&styles).unwrap().into_iter().collect();
    let runtime_classes: Vec<_> = runtime.classes(&styles).unwrap().into_iter().collect();
    assert_eq!(engine_classes, runtime_classes);
}

#[rstest]
#[case::numeric_string(r#"{"opacity":"0.50"}"#)]
#[case::repeated_spaces(r#"{"display":"inline  flex"}"#)]
#[case::hexadecimal_string(r#"{"zIndex":"0x10"}"#)]
#[case::top_level_base(r#"{"base":{"color":"fg"},"color":"primary"}"#)]
fn testStaticClassesAlwaysHaveTheirCss(#[case] styles: &str) {
    let app = boot(true);
    let styles = json(styles);
    let css = app
        .service::<CssGenerator>("ux_css.css_generator")
        .generate([&styles], Format::Readable)
        .unwrap();
    let class_names = app
        .service::<Engine>("ux_css.engine")
        .class_names(&styles)
        .unwrap();
    for class in class_names.split(' ') {
        assert_contains(&format!(".{} {{", css_escaper::escape(class)), &css);
    }
}

#[test]
fn testDynamicValuesCannotBreakTheAttribute() {
    let html = boot(false)
        .render(
            "<div class=\"{{ css(styles) }}\"></div>",
            json(r#"{"styles": {"content": "\"><script>"}}"#),
        )
        .unwrap();
    assert_eq!(
        "<div class=\"content_&quot;&gt;&lt;script&gt;\"></div>",
        html
    );
}

#[test]
fn testAFunctionAsADynamicValueIsRefused() {
    let closure = Closure::object(|_| Ok(Value::from("fg")));
    let error =
        runtime_error(boot(false).render("{{ css({ color: color }) }}", hash("color", closure)));
    assert_contains(
        "The value of \"color\" must be a string, a number or a boolean, \"Closure\" given.",
        &error,
    );
}

#[test]
fn testACssStringIsEscapedInTheClassAttributeAndMatchesItsSelector() {
    let app = boot(true);
    let template = "<div class=\"{{ css({ _before: { content: '\"\"' } }) }}\"></div>";
    let styles = json(r#"{"_before": {"content": "\"\""}}"#);
    let html = app.render(template, PhpArray::new()).unwrap();
    let dynamic_html = app
        .render(
            "<div class=\"{{ css(styles) }}\"></div>",
            hash("styles", styles.clone()),
        )
        .unwrap();
    let css = app
        .service::<CssGenerator>("ux_css.css_generator")
        .generate([&styles], Format::Readable)
        .unwrap();

    assert_eq!("<div class=\"before:content_&quot;&quot;\"></div>", html);
    assert_eq!(html, dynamic_html);
    assert_no_runtime(&app.compile(template).unwrap());
    assert_contains(r#".before\:content_\"\"::before {"#, &css);
    assert_contains("content: \"\";", &css);
    let class = css_escaper::escape("before:content_\"\"");
    assert_contains(&format!(".{class}::before {{"), &css);
}

#[test]
fn testSingleQuotedStringsAreEscapedInTheClassAttribute() {
    let html = render(
        "<div class=\"{{ css({ _after: { content: \"'”'\" } }) }}\"></div>",
        PhpArray::new(),
    );
    assert_eq!("<div class=\"after:content_&#039;”&#039;\"></div>", html);
}

#[test]
fn testAnUnbalancedQuoteIsASyntaxError() {
    let error = boot(true)
        .compile("{{ css({ _before: { content: '\"a' } }) }}")
        .unwrap_err();
    assert!(css_syntax_error::is(&error));
    assert_contains(
        "a quote that does not open and close a string, \"\"a\" given",
        &String::from_utf8_lossy(error.message()),
    );
}

#[test]
fn testDynamicStringsAreValidatedInDebug() {
    let error = runtime_error(boot(true).render(
        "{{ css(styles) }}",
        json(r#"{"styles": {"content": "\"\" } body { color: red; \""}}"#),
    ));
    assert_contains("a quote that does not open and close a string", &error);
}

#[test]
fn testStaticValuesAreEscapedToo() {
    let html = render(
        "<div class=\"{{ css({ w: '[a&b>c]' }) }}\"></div>",
        PhpArray::new(),
    );
    assert_eq!("<div class=\"w_[a&amp;b&gt;c]\"></div>", html);
}

#[rstest]
#[case::constant_hash(
    r#"<div class="{{ css({ p: 'md', color: 'primary', _hover: { color: 'fg' } }) }}"></div>"#
)]
#[case::ternary_values(
    "{{ css({ p: 'md', color: active ? 'primary' : 'fg', _hover: { color: active ? 'fg' : 'primary' } }) }}"
)]
#[case::ternary_of_hashes("{{ css(active ? { color: 'primary' } : { p: 'lg' }) }}")]
#[case::hash_set_once("{% set styles = { color: 'primary', p: 'md' } %}{{ css(styles) }}")]
#[case::calls_in_a_ternary("{{ active ? css({ p: 'md' }) : css({ p: 'lg' }) }}")]
fn testClassesKnownWhenTheTemplateCompilesArePrintedWithoutTheEscaper(#[case] template: &str) {
    assert_not_contains(ESCAPER, &compile(template));
}

#[rstest]
#[case::dynamic_part("{{ css({ p: 'md', color: color }) }}")]
#[case::dynamic_hash("{{ css(styles) }}")]
#[case::js_strategy(
    "{% autoescape 'js' %}{{ css({ p: 'md', _hover: { color: 'fg' } }) }}{% endautoescape %}"
)]
#[case::class_with_an_ampersand("{{ css({ w: '[a&b>c]' }) }}")]
#[case::class_with_quotes(r#"{{ css({ _before: { content: '""' } }) }}"#)]
#[case::class_with_a_non_ascii_character("{{ css({ fontFamily: 'Gärten' }) }}")]
#[case::ternary_branch_with_an_ampersand("{{ css({ p: 'md', w: active ? '[a&b]' : '[10px]' }) }}")]
fn testOtherCallsAreEscapedAtRuntime(#[case] template: &str) {
    assert_contains(ESCAPER, &compile(template));
}

#[test]
fn testAHashWithSeveralTernariesPrintsEveryPart() {
    let app = boot(true);
    let template = "{{ css({ p: 'md', color: active ? 'primary' : 'fg', _hover: { color: active ? 'fg' : 'primary' } }) }}";
    let html = |active: bool| app.render(template, hash("active", active)).unwrap();
    assert_eq!("p_md c_primary hover:c_fg", html(true));
    assert_eq!("p_md c_fg hover:c_primary", html(false));
}

#[test]
fn testATernaryBranchThatNeedsEscapingIsEscaped() {
    let html = render(
        "<div class=\"{{ css({ p: 'md', w: active ? '[a&b]' : '[10px]' }) }}\"></div>",
        hash("active", true),
    );
    assert_eq!("<div class=\"p_md w_[a&amp;b]\"></div>", html);
}

/// `self::sandboxedTwig($template, $allowedFunctions)`: the templates are
/// in the set `sandbox` of `tests/fixtures/templates.json`.
#[expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions and loaders (Rc)"
)]
fn sandboxed_twig(allowed_functions: &[&str]) -> Environment {
    let app = boot(true);
    let extension =
        ExtensionObject::of(&initialize_lazy_object(&app.get("ux_css.twig.extension")).unwrap())
            .unwrap();
    let runtime = RuntimeObject::of(&app.get("ux_css.twig.runtime")).unwrap();
    let methods: [(&str, &[&str]); 1] = [("Symfony\\UX\\Css\\CssClassList", &["__toString"])];
    let policy = SecurityPolicy::new(&[], &["escape"], &methods, &[], allowed_functions, &[]);
    let extensions: Vec<Rc<dyn Extension>> = vec![
        extension.extension().unwrap(),
        Rc::new(SandboxExtension::new(Rc::new(policy), true, None)),
    ];
    let twig = Environment::new(extensions).unwrap();
    twig.set_loader(Rc::new(CompiledArrayLoader {
        templates: generated::sandbox::TEMPLATES,
    }));
    let runtimes =
        FactoryRuntimeLoader::default().with(css_runtime::CLASS, move || runtime.runtime());
    twig.add_runtime_loader(Rc::new(runtimes));
    twig
}

#[test]
fn testTheSandboxChecksACallResolvedWhenTheTemplateCompiles() {
    let error = sandboxed_twig(&[])
        .render(b"static.html.twig", PhpArray::new())
        .unwrap_err();
    assert_eq!(
        "Twig\\Sandbox\\SecurityNotAllowedFunctionError",
        error.class()
    );
}

#[test]
fn testASandboxThatAllowsCssRendersIt() {
    let html = sandboxed_twig(&["css"])
        .render(b"dynamic.html.twig", hash("color", "fg"))
        .unwrap();
    assert_eq!("p_md c_fg", String::from_utf8(html).unwrap());
}

#[rstest]
#[case::unknown_property(
    "\n\n{{ css({ colr: 'primary' }) }}",
    r#"Unknown property "colr". Did you mean "color"?"#,
    3
)]
#[case::unknown_token_in_a_ternary(
    "{{ css({ color: active ? 'primry' : 'fg' }) }}",
    r#"Unknown colors token "primry". Did you mean "primary"?"#,
    1
)]
#[case::unknown_condition_around_a_dynamic_value(
    "\n{{ css({ _hovr: { color: color } }) }}",
    r#"Unknown condition "_hovr". Did you mean "_hover"?"#,
    2
)]
#[case::several_hashes(
    "{{ css({ color: 'fg' }, { p: 'md' }) }}",
    "css() takes a single hash of styles.",
    1
)]
#[case::negated_string(
    "{{ css({ m: -'md' }) }}",
    r#"Only a number can be negated. Write a negative token as a string, like "-md"."#,
    1
)]
#[case::negated_sequence(
    "{{ css({ m: -['md'] }) }}",
    r#"Only a number can be negated. Write a negative token as a string, like "-md"."#,
    1
)]
#[case::value_the_engine_refuses(
    "\n{{ css({ zIndex: 1e999 }) }}",
    r#"The number "INF" cannot be used as a style value."#,
    2
)]
fn testInvalidStylesAreSyntaxErrors(
    #[case] template: &str,
    #[case] message: &str,
    #[case] line: i64,
) {
    let error = boot(true).compile(template).unwrap_err();
    assert!(css_syntax_error::is(&error));
    assert_eq!(message, String::from_utf8_lossy(error.raw_message()));
    assert_eq!(line, error.template_line());
}

#[test]
fn testDynamicStylesAreValidatedInDebug() {
    let error = runtime_error(boot(true).render(
        "{{ css(styles) }}",
        json(r#"{"styles": {"color": "primry"}}"#),
    ));
    assert_contains(
        "Unknown colors token \"primry\". Did you mean \"primary\"?",
        &error,
    );
}

#[test]
fn testLintTwigReportsInvalidStyles() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/invalid_templates/unknown_property.html.twig"
    );
    let (status, display) =
        boot(true).run_command("lint:twig", php_array!["filename" => php_array![file]]);
    assert_eq!(1, status);
    assert_contains(
        "Unknown property \"colr\". Did you mean \"color\"?",
        &display,
    );
    assert_contains("3", &display);
}

/// What the visitor collects when Twig parses `template`.
#[expect(clippy::disallowed_types, reason = "the collected styles are shared")]
fn collect(template: &str) -> Vec<PhpArray> {
    let app = boot(true);
    let visitor = app.service::<CssNodeVisitor>("ux_css.twig.node_visitor");
    let styles = Arc::new(Mutex::new(Vec::new()));
    let collected = Arc::clone(&styles);
    visitor.collect_into(Some(Box::new(move |hash: &PhpArray| {
        collected.lock().unwrap().push(hash.clone());
    })));
    let source = Source::new(template.as_bytes().to_vec(), "collect.html.twig");
    app.twig()
        .with_environment(|twig| twig.parse(twig.tokenize(source)?).map(|_| ()))
        .unwrap();
    visitor.collect_into(None);
    Arc::into_inner(styles).unwrap().into_inner().unwrap()
}

#[test]
fn testTheVisitorCollectsEveryStaticHashAndBothBranchesOfATernary() {
    assert_same_list(
        collect(
            "{{ css({ p: 'md', color: active ? 'primary' : 'fg', _hover: { color: color } }) }}",
        ),
        r#"[{"p": "md"}, {"color": "primary"}, {"color": "fg"}]"#,
    );
}

#[test]
fn testTheVisitorCollectsBothBranchesOfATernaryOfHashes() {
    assert_same_list(
        collect("{{ css(active ? { color: 'primary' } : { p: 'lg' }) }}"),
        r#"[{"color": "primary"}, {"p": "lg"}]"#,
    );
}

/// A template that is read at run time can use each function.
#[test]
fn each_callable_has_a_named_function() {
    let app = boot(true);
    let extension =
        ExtensionObject::of(&initialize_lazy_object(&app.get("ux_css.twig.extension")).unwrap())
            .unwrap()
            .extension()
            .unwrap();
    assert_eq!(missing(&*extension), Vec::<String>::new());
}
