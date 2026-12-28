//! Port of `Symfony\UX\TwigComponent\Twig\ComponentNode` (internal): the
//! node of `{% component %}`, and its `compile()` into Rust.
//!
//! PHP writes the steps inline (pre-create, start, the block stack, the
//! embedded template, finish); the compiled Rust calls
//! `symfony_ux_twig_component::twig::component_runtime::embed_component`,
//! which does the same steps. A build script can include this file, so it
//! only uses `twig`.
//!
//! Upstream: symfony/ux-twig-component src/Twig/ComponentNode.php

use twig::compiler::{Compiler, byte_lit};
use twig::node::Node;
use twig::node::statement::extension_output_node;
use twig::{Attr, Error, NodeClass};

use crate::twig::component_extension::EXTENSION;

/// The node's class.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\Twig\\ComponentNode";

/// `new ComponentNode($component, $embeddedTemplateName,
/// $embeddedTemplateIndex, $props, $only, $lineno, $usesOuterBlocks)`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the parameters of PHP's constructor"
)]
#[must_use]
pub fn new(
    component: Node,
    embedded_template_name: &[u8],
    embedded_template_index: i64,
    props: Option<Node>,
    only: bool,
    lineno: i64,
    uses_outer_blocks: bool,
) -> Node {
    let mut nodes = vec![("component", component)];
    if let Some(props) = props {
        nodes.push(("props", props));
    }

    extension_output_node(
        EXTENSION,
        CLASS,
        nodes,
        vec![
            ("only", Attr::Bool(only)),
            (
                "embedded_template",
                Attr::Str(embedded_template_name.to_vec()),
            ),
            ("embedded_index", Attr::Int(embedded_template_index)),
            ("uses_outer_blocks", Attr::Bool(uses_outer_blocks)),
        ],
        lineno,
    )
}

/// A bare name (`{% component Alert %}`): a `NameExpression` on Twig 3,
/// a `ContextVariable` on Twig 4, without parentheses.
#[must_use]
pub fn is_name(expression: &Node) -> bool {
    (expression.is(NodeClass::NameExpression) || expression.is(NodeClass::ContextVariable))
        && !expression.has_explicit_parentheses()
}

/// `compile()`.
///
/// # Errors
///
/// What compiling the name and props expressions gives.
pub fn compile(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    compiler.add_debug_info(node);

    let component = node.get_node("component")?;
    let (name, literal) = if is_name(&component) {
        let name = component.attr_bytes("name").unwrap_or_default();
        (format!("rt::s({})", byte_lit(&name)), true)
    } else if component.is(NodeClass::ConstantExpression)
        && let Some(Attr::Str(name)) = component.attr("value")
    {
        (format!("rt::s({})", byte_lit(&name)), true)
    } else {
        (compiler.expr(&component)?, false)
    };

    // Compile props once: Twig 3.24+ null-safe chains are stateful when compiled.
    let props = match node.node("props") {
        Some(props) => compiler.expr(&props)?,
        None => "rt::Value::Array(rt::PhpArray::new())".to_owned(),
    };

    let template = byte_lit(&node.attr_bytes("embedded_template").unwrap_or_default());
    let index = node
        .attr("embedded_index")
        .and_then(|a| a.as_int())
        .unwrap_or_default();
    let only = node.attr_true("only");
    let uses_outer_blocks = node.attr_true("uses_outer_blocks");

    compiler.write_line("{");
    compiler.indent();
    compiler.write_line(&format!("let __component_name = {name};"));
    compiler.write_line(&format!("let __component_props = {props};"));
    compiler.write_line(&format!(
        "::symfony_ux_twig_component::twig::component_runtime::embed_component(env, &this, &context, &blocks, ::symfony_ux_twig_component::twig::component_runtime::Embed {{ name: &__component_name, literal_name: {literal}, props: &__component_props, only: {only}, template: {template}, index: {index}, uses_outer_blocks: {uses_outer_blocks}, line: {} }}, out)?;",
        node.line()
    ));
    compiler.outdent();
    compiler.write_line("}");
    Ok(())
}
