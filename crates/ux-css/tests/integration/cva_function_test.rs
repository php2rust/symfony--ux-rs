//! Port of `Symfony\UX\Css\Tests\Integration\CvaFunctionTest`.
//!
//! Upstream: symfony/ux-css tests/Integration/CvaFunctionTest.php

#[expect(clippy::disallowed_types, reason = "twig shares its extensions (Rc)")]
use std::rc::Rc;

use php_value::PhpArray;
use rstest::rstest;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_twig_bridge::service::{ExtensionObject, RuntimeObject};
use symfony_ux_css::dumper::stylesheet_dumper::StylesheetDumper;
use symfony_ux_css::engine::css_escaper;
use symfony_ux_css::twig::css_runtime;
use twig::Environment;
use twig::extension::Extension;
use twig::extension::sandbox::SandboxExtension;
use twig::loader::CompiledArrayLoader;
use twig::runtime_loader::FactoryRuntimeLoader;
use twig::sandbox::SecurityPolicy;

use super::test_kernel::{App, Options, Project};
use super::{assert_contains, assert_not_contains, generated, message};
use crate::json;

/// `self::CONFIG`.
const CONFIG: &str = r##"{
    "tokens": {
        "colors": {"red": "#f00", "blue": "#00f"},
        "radii": {"md": "0.375rem"},
        "spacing": {"1": "0.25rem", "3": "0.75rem", "5": "1.25rem"}
    },
    "semantic_tokens": {"colors": {"primary": "{colors.red}", "fg": "{colors.blue}"}}
}"##;

/// `self::BUTTON`.
const BUTTON: &str = "cva(base: { rounded: 'md', px: '3' }, variants: { size: { sm: { py: '1' }, lg: { px: '5' } } }, defaultVariants: { size: 'sm' })";

/// The end of a call of `compiledCva()` without precomputed classes.
const NO_CLASSES: &str =
    "__a.push(rt::s(b\"[]\")); ::symfony_ux_css::twig::css_runtime::compiled_cva_function";

/// The call of `compiledCva()`.
const COMPILED_CVA: &str = "css_runtime::compiled_cva_function";

fn boot(project_dir: Option<String>) -> App {
    App::boot(Options {
        config: json(CONFIG),
        project_dir,
        ..Options::default()
    })
    .unwrap()
}

/// `$this->render($template)`.
#[track_caller]
fn render(template: &str) -> String {
    boot(None).render(template, PhpArray::new()).unwrap()
}

#[test]
fn testApplyReturnsTheClassesOfTheChosenVariants() {
    let template = format!("{{% set button = {BUTTON} %}}{{{{ button.apply({{ size: 'lg' }}) }}}}");
    assert_eq!("bdr_md px_5", render(&template));
    assert_contains(COMPILED_CVA, &boot(None).compile(&template).unwrap());
}

#[test]
fn testAVariantChosenAtRuntimeHasItsCss() {
    let project = Project::new(&["templates"]);
    let template = format!(
        "{{% set button = {BUTTON} %}}<button class=\"{{{{ button.apply({{ size: size }}) }}}}\"></button>"
    );
    project.write_template("button.html.twig", &template, true);
    let app = boot(Some(project.dir.clone()));
    app.service::<StylesheetDumper>("ux_css.stylesheet_dumper")
        .update()
        .unwrap();
    let css = project.read_stylesheet();
    for class in ["bdr_md", "px_3", "py_1", "px_5"] {
        assert_contains(&format!(".{} {{", css_escaper::escape(class)), &css);
    }
}

#[test]
fn testAConstantSetBeforeTheCallCanBeUsedAnywhereInTheConfig() {
    let html = render(
        "{% set base = { rounded: 'md' } %}\n{% set large = 'lg' %}\n{% set padding = '5' %}\n{% set button = cva(base: base, variants: { size: { sm: { py: '1' }, lg: { px: padding } } }, defaultVariants: { size: large }) %}\n{{- button.apply() -}}",
    );
    assert_eq!("bdr_md px_5", html.trim());
}

#[test]
fn testPositionalArgumentsFollowTheOrderOfTheParameters() {
    let html = render(
        "{{ cva({ rounded: 'md' }, { size: { sm: { py: '1' }, lg: { px: '5' } } }, [{ size: 'lg', css: { color: 'red' } }], { size: 'lg' }).apply() }}",
    );
    assert_eq!("bdr_md px_5 c_red", html);
}

#[test]
fn testAConfigWithTooManyCombinationsIsResolvedAtRuntime() {
    let values = "{ a: { color: 'red' }, b: { color: 'blue' }, c: { color: 'primary' }, d: { color: 'fg' }, e: { px: '1' }, f: { px: '3' }, g: { px: '5' } }";
    let template = format!(
        "{{% set recipe = cva(variants: {{ one: {values}, two: {values}, three: {values} }}) %}}{{{{ recipe.apply({{ one: 'a', two: 'f', three: 'b' }}) }}}}"
    );
    let html = render(&template);
    let compiled = boot(None).compile(&template).unwrap();
    assert_eq!("c_blue px_3", html);
    assert_contains(COMPILED_CVA, &compiled);
    assert_not_contains(r#"[\"one\",\"a\"]"#, &compiled);
    assert_contains(NO_CLASSES, &compiled);
}

#[test]
fn testInDebugAnUndeclaredPropIsARuntimeError() {
    let template = format!("{{% set button = {BUTTON} %}}{{{{ button.apply({{ size: 'xl' }}) }}}}");
    let error = boot(None).render(&template, PhpArray::new()).unwrap_err();
    assert_eq!("Twig\\Error\\RuntimeError", error.class);
    assert_contains(
        "The value \"xl\" of the cva() variant \"size\" is not declared, declared values are \"sm\", \"lg\"",
        &message(&error),
    );
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "twig shares its extensions and loaders (Rc)"
)]
fn testTheSandboxChecksACallResolvedWhenTheTemplateCompiles() {
    let app = boot(None);
    let extension =
        ExtensionObject::of(&initialize_lazy_object(&app.get("ux_css.twig.extension")).unwrap())
            .unwrap();
    let runtime = RuntimeObject::of(&app.get("ux_css.twig.runtime")).unwrap();
    let methods: [(&str, &[&str]); 2] = [
        ("Symfony\\UX\\Css\\Cva", &["apply"]),
        ("Symfony\\UX\\Css\\CssClassList", &["__toString"]),
    ];
    let policy = SecurityPolicy::new(&[], &["escape"], &methods, &[], &[], &[]);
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

    let error = twig.render(b"cva.html.twig", PhpArray::new()).unwrap_err();
    assert_eq!(
        "Twig\\Sandbox\\SecurityNotAllowedFunctionError",
        error.class()
    );
}

#[rstest]
#[case::unknown_argument("\n{{ cva(bse: {}).apply() }}", r#"Unknown argument "bse" for function "cva(base, variants, compound_variants, default_variants)"."#, 2)]
#[case::unknown_token_in_a_variant(
    "\n\n{{ cva(variants: { tone: { main: { color: 'primry' } } }).apply() }}",
    r#"Unknown colors token "primry". Did you mean "primary"?"#,
    3
)]
#[case::default_with_an_undeclared_value("{{ cva(variants: { size: { sm: {} } }, defaultVariants: { size: 'lg' }).apply() }}", r#"The value "lg" of the cva() default variant "size" is not declared, declared values are "sm"."#, 1)]
#[case::compound_with_an_undeclared_variant(
    "{{ cva(variants: { size: { sm: {} } }, compoundVariants: [{ tone: 'main', css: {} }]).apply() }}",
    r#"The cva() compound variant "tone" is not a declared variant, declared variants are "size"."#,
    1
)]
#[case::config_from_a_context_variable(
    "\n{{ cva(base: config).apply() }}",
    "The cva() config must be known when the template compiles: write it as a hash of constants, or of variables set once to a constant before the call.",
    2
)]
#[case::config_with_a_ternary(
    "{{ cva(base: active ? { p: '1' } : {}).apply() }}",
    "The cva() config must be known when the template compiles: write it as a hash of constants, or of variables set once to a constant before the call.",
    1
)]
#[case::constant_set_inside_an_if(
    "{% if active %}{% set base = { p: '1' } %}{% endif %}\n{{ cva(base: base).apply() }}",
    "The cva() config must be known when the template compiles: write it as a hash of constants, or of variables set once to a constant before the call.",
    2
)]
#[case::set_after_the_call(
    "{{ cva(base: base).apply() }}{% set base = { p: '1' } %}",
    "The cva() config must be known when the template compiles: write it as a hash of constants, or of variables set once to a constant before the call.",
    1
)]
#[case::assigned_twice(
    "{% set base = { p: '1' } %}{% set base = { p: '3' } %}\n\n{{ cva(base: base).apply() }}",
    "The cva() config must be known when the template compiles: write it as a hash of constants, or of variables set once to a constant before the call.",
    3
)]
#[case::positional_variants_not_a_hash(
    "{{ cva({}, 'size').apply() }}",
    r#"The cva() "variants" must be a hash, got "string"."#,
    1
)]
#[case::too_many_positional_arguments(
    "{{ cva({}, {}, [], {}, {}).apply() }}",
    "cva() takes at most four arguments: base, variants, compoundVariants, defaultVariants.",
    1
)]
#[case::the_former_single_config_hash_with_a_variable(
    "\n{{ cva({ base: color, variants: {} }).apply() }}",
    "cva() takes named arguments, like cva(base: {...}, variants: {...}).",
    2
)]
#[case::the_former_single_config_hash(
    "\n{{ cva({ base: { p: '1' }, variants: {} }).apply() }}",
    "cva() takes named arguments, like cva(base: {...}, variants: {...}).",
    2
)]
fn testInvalidConfigsAreSyntaxErrors(
    #[case] template: &str,
    #[case] message: &str,
    #[case] line: i64,
) {
    let error = boot(None).compile(template).unwrap_err();
    assert_eq!("Twig\\Error\\SyntaxError", error.class());
    assert_eq!(message, String::from_utf8_lossy(error.raw_message()));
    assert_eq!(line, error.template_line());
}
