//! tests/Integration/Twig/ComponentNodeTest.php: names, data providers and
//! assertions are PHPUnit's. The Rust code of a template is compiled
//! here, and by `build.rs` for the render (`create_template.json`). In
//! that code, a name or props written in the template are a constant or a
//! `PhpArray`, the conversions at run time are in `embed_component()`
//! (`literal_name: false`), and `uses_outer_blocks` tells whether it calls
//! `convert()` or `passThrough()`.
//!
//! The tests of tests/Unit/ComponentNodeTest.php that read the same facts
//! in the PHP code have the names given in their comments.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/Twig/ComponentNodeTest.php tests/Unit/ComponentNodeTest.php

use php_value::object::ArrayIterator;
use php_value::value::new_object;
use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_ux_twig_component::twig::component_lexer::ComponentLexer;
use twig::compiler;

use crate::kernel::{render_template, twig};

/// `$environment->compileSource($source)`.
fn compile_source(template: &str) -> String {
    let mut environment = twig();
    let lexer = ComponentLexer::lexer(&environment);
    environment.set_lexer(lexer);
    compiler::compile_set_with(
        &environment,
        &[],
        &[(None, template.as_bytes().to_vec())],
        true,
    )
    .unwrap()
}

/// `new \ArrayIterator($array)`.
fn array_iterator(array: PhpArray) -> Value {
    Value::Object(new_object(ArrayIterator::new(array)))
}

fn render(template: &str, context: PhpArray) -> String {
    render_template(template, context)
        .unwrap()
        .trim()
        .to_owned()
}

/// And `testCompilesAQuotedNameAndLiteralPropsWithoutRuntimeConversion`.
#[rstest]
#[case::quoted_name_without_props(
    "{% component 'JustAttributes' %}{% endcomponent %}",
    PhpArray::new(),
    "<div/>"
)]
#[case::quoted_name_with_literal_props(
    "{% component 'JustAttributes' with {class: 'foo'} %}{% endcomponent %}",
    PhpArray::new(),
    "<div class=\"foo\"/>"
)]
#[case::parenthesized_quoted_name(
    "{% component ('JustAttributes') with {class: 'foo'} %}{% endcomponent %}",
    PhpArray::new(),
    "<div class=\"foo\"/>"
)]
#[case::bare_name_with_literal_props(
    "{% component JustAttributes with {class: 'foo'} %}{% endcomponent %}",
    PhpArray::new(),
    "<div class=\"foo\"/>"
)]
#[case::literal_props_holding_a_variable("{% component \"JustAttributes\" with {class: class} %}{% endcomponent %}", php_array!["class" => "foo"], "<div class=\"foo\"/>")]
#[case::literal_props_holding_a_spread("{% component 'JustAttributes' with {class: 'foo', ...extra} %}{% endcomponent %}", php_array!["extra" => php_array!["id" => "bar"]], "<div class=\"foo\" id=\"bar\"/>")]
#[case::html_syntax("<twig:JustAttributes class=\"foo\" id=\"{{ id }}\"></twig:JustAttributes>", php_array!["id" => "bar"], "<div class=\"foo\" id=\"bar\"/>")]
fn testStaticNameAndPropsAreCompiledWithoutRuntimeConversion(
    #[case] template: &str,
    #[case] context: PhpArray,
    #[case] expected: &str,
) {
    let code = compile_source(template);

    assert!(code.contains("literal_name: true"), "{code}");
    assert!(
        code.contains("let __component_name = rt::s(b\"JustAttributes\");"),
        "{code}"
    );
    assert_eq!(expected, render(template, context));
}

/// And `testKeepsTheRuntimeConversionForADynamicNameAndDynamicProps`.
#[rstest]
#[case::variable("{% component (name) with {class: 'foo'} %}{% endcomponent %}", php_array!["name" => "JustAttributes"], "<div class=\"foo\"/>")]
#[case::concatenation("{% component ('Just' ~ suffix) with {class: 'foo'} %}{% endcomponent %}", php_array!["suffix" => "Attributes"], "<div class=\"foo\"/>")]
fn testDynamicNameIsCheckedAtRuntime(
    #[case] template: &str,
    #[case] context: PhpArray,
    #[case] expected: &str,
) {
    let code = compile_source(template);

    assert!(code.contains("literal_name: false"), "{code}");
    assert_eq!(expected, render(template, context));
}

/// The conversion itself is in `embed_component()`.
#[rstest]
#[case::array_variable("{% component 'JustAttributes' with props %}{% endcomponent %}", php_array!["props" => php_array!["class" => "foo"]], "<div class=\"foo\"/>")]
#[case::filtered_literal(
    "{% component 'JustAttributes' with {class: 'foo'}|merge({id: 'bar'}) %}{% endcomponent %}",
    PhpArray::new(),
    "<div class=\"foo\" id=\"bar\"/>"
)]
#[case::traversable_variable("{% component 'JustAttributes' with props %}{% endcomponent %}", php_array!["props" => array_iterator(php_array!["class" => "foo"])], "<div class=\"foo\"/>")]
fn testDynamicPropsAreConvertedAtRuntime(
    #[case] template: &str,
    #[case] context: PhpArray,
    #[case] expected: &str,
) {
    assert_eq!(expected, render(template, context));
}

/// The last case is
/// `testOuterBlocksAreConvertedForAContentCallingAFunctionThatReceivesTheContext`.
#[rstest]
#[case::content_without_outer_blocks(
    "<twig:OuterBlocksPassThrough:Box>content</twig:OuterBlocksPassThrough:Box>",
    PhpArray::new(),
    0,
    1,
    "<box>content</box>"
)]
#[case::content_reading_outer_blocks(
    "<twig:OuterBlocksPassThrough:Box>[{{ block(outerBlocks.missing) }}]</twig:OuterBlocksPassThrough:Box>",
    PhpArray::new(),
    1,
    0,
    "<box>[]</box>"
)]
#[case::content_reading_the_whole_context(
    "<twig:OuterBlocksPassThrough:Box>{{ _context.outerBlocks is defined ? 'yes' }}</twig:OuterBlocksPassThrough:Box>",
    PhpArray::new(),
    1,
    0,
    "<box>yes</box>"
)]
#[case::content_rendering_a_block_by_a_runtime_name("<twig:OuterBlocksPassThrough:Box>{{ block(name) }}{% block foo %}foo{% endblock %}</twig:OuterBlocksPassThrough:Box>", php_array!["name" => "foo"], 1, 0, "<box>foo</box>")]
#[case::content_rendering_a_block_by_a_constant_name(
    "<twig:OuterBlocksPassThrough:Box>{{ block('foo') }}{% block foo %}foo{% endblock %}</twig:OuterBlocksPassThrough:Box>",
    PhpArray::new(),
    0,
    1,
    "<box>foo</box>"
)]
#[case::outer_blocks_read_only_by_a_nested_component(
    "<twig:OuterBlocksPassThrough:Box><twig:OuterBlocksPassThrough:Box>[{{ block(outerBlocks.missing) }}]</twig:OuterBlocksPassThrough:Box></twig:OuterBlocksPassThrough:Box>",
    PhpArray::new(),
    1,
    1,
    "<box><box>[]</box>\n</box>"
)]
#[case::content_calling_a_function_that_receives_the_context(
    "{% block foo %}foo{% endblock %}|<twig:OuterBlocksPassThrough:Box><twig:OuterBlocksPassThrough:Show :name=\"outer_block_name('foo')\">content</twig:OuterBlocksPassThrough:Show></twig:OuterBlocksPassThrough:Box>",
    PhpArray::new(),
    1,
    1,
    "foo|<box><show>foo|content</show>\n</box>"
)]
fn testOuterBlocksAreConvertedOnlyForAContentThatMayReadThem(
    #[case] template: &str,
    #[case] context: PhpArray,
    #[case] conversions: usize,
    #[case] pass_throughs: usize,
    #[case] expected: &str,
) {
    let code = compile_source(template);

    assert_eq!(conversions, code.matches("uses_outer_blocks: true").count());
    assert_eq!(
        pass_throughs,
        code.matches("uses_outer_blocks: false").count()
    );
    assert_eq!(expected, render(template, context));
}
