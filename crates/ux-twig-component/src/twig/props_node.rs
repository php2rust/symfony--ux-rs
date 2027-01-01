//! Port of `Symfony\UX\TwigComponent\Twig\PropsNode` (internal): the
//! node of `{% props %}`, and its `compile()` into Rust.
//!
//! The compiled code calls the helpers of
//! `symfony_ux_twig_component::twig::component_runtime` for what PHP
//! writes inline (`$context['attributes']->without(...)`, the class
//! check, the `unset()` of the attributes). A build script can include
//! this file, so it only uses `twig`.
//!
//! Upstream: symfony/ux-twig-component src/Twig/PropsNode.php

use twig::compiler::{Compiler, byte_lit};
use twig::node::Node;
use twig::node::statement::extension_node;
use twig::{Attr, Error, Key};

use crate::twig::component_extension::EXTENSION;

/// The node's class.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\Twig\\PropsNode";

/// The helpers of the compiled code.
const RUNTIME: &str = "::symfony_ux_twig_component::twig::component_runtime";

/// `new PropsNode($propsNames, $values, $documentations, $lineno)`.
///
/// # Errors
///
/// None in practice: setting a child node of a new node.
pub fn new(
    names: Vec<Vec<u8>>,
    values: Vec<(Vec<u8>, Node)>,
    documentations: Vec<(Key, Attr)>,
    lineno: i64,
) -> Result<Node, Error> {
    let names = names
        .into_iter()
        .enumerate()
        .map(|(i, n)| (i.into(), Attr::Str(n)))
        .collect();
    let node = extension_node(
        EXTENSION,
        CLASS,
        Vec::new(),
        vec![
            ("names", Attr::Array(names)),
            ("documentations", Attr::Array(documentations)),
        ],
        lineno,
    );
    for (name, value) in values {
        node.set_node(Key::Str(name), value)?;
    }
    Ok(node)
}

/// `getPropDocumentation($name)`.
#[must_use]
pub fn prop_documentation(node: &Node, name: &[u8]) -> Option<Vec<u8>> {
    let Some(Attr::Array(documentations)) = node.attr("documentations") else {
        return None;
    };
    documentations
        .into_iter()
        .find(|(key, _)| matches!(key, Key::Str(k) if k.as_slice() == name))
        .and_then(|(_, documentation)| documentation.as_bytes().map(<[u8]>::to_vec))
}

/// The prop names of the node.
pub fn names(node: &Node) -> Vec<Vec<u8>> {
    let Some(Attr::Array(names)) = node.attr("names") else {
        return Vec::new();
    };
    names
        .into_iter()
        .filter_map(|(_, name)| name.as_bytes().map(<[u8]>::to_vec))
        .collect()
}

/// `compile()`.
///
/// # Errors
///
/// What compiling a default value gives.
pub fn compile(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    compiler.add_debug_info(node);

    let props_names = names(node);
    if props_names.is_empty() {
        return Ok(());
    }

    let list = props_names
        .iter()
        .map(|name| format!("&{}[..]", byte_lit(name)))
        .collect::<Vec<_>>()
        .join(", ");
    compiler.write_line(&format!(
        "{RUNTIME}::props_without(&mut context, &[{list}])?;"
    ));

    let template_name = node.template_name().unwrap_or_default();
    for name in &props_names {
        let literal = byte_lit(name);
        compiler.write_line(&format!(
            "{RUNTIME}::props_check_class(&context, {literal}, {})?;",
            byte_lit(template_name.as_bytes())
        ));

        compiler.write_line(&format!("if !rt::has(&context, {literal}) {{"));
        compiler.indent();
        let Some(value) = node.node(Key::Str(name.clone())) else {
            let message = format!(
                "Prop \"{}\" should be defined.",
                String::from_utf8_lossy(name)
            );
            compiler.write_line(&format!(
                "return Err(rt::runtime_error({}.to_vec(), {}, this));",
                byte_lit(message.as_bytes()),
                node.line()
            ));
            compiler.outdent();
            compiler.write_line("}");
            continue;
        };
        let code = compiler.expr(&value)?;
        compiler.write_line(&format!("let __prop = {code};"));
        compiler.write_line(&format!("rt::set(&mut context, {literal}, __prop);"));
        compiler.outdent();
        compiler.write_line("}");

        // overwrite the context value if a props with a similar name and a default value exist
        compiler.write_line(&format!(
            "if {RUNTIME}::props_in_outer_context(&context, {literal}) {{"
        ));
        compiler.indent();
        let code = compiler.expr(&value)?;
        compiler.write_line(&format!("let __prop = {code};"));
        compiler.write_line(&format!("rt::set(&mut context, {literal}, __prop);"));
        compiler.outdent();
        compiler.write_line("}");
    }

    compiler.write_line(&format!(
        "{RUNTIME}::props_unset_attributes(&mut context)?;"
    ));
    Ok(())
}
