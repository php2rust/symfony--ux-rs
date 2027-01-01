//! The `component` and `props` tags, and the functions of the extension, in
//! a template that is read at run time (`twig::interpreter`).
//!
//! Each tag does what `component_node::compile()` and
//! `props_node::compile()` compile. The build scripts include those files,
//! which only use `twig`, so the code that calls the runtime is here and
//! [`register`] gives it to Twig.
//!
//! Upstream: none

use php_value::{PhpArray, Value};
use twig::interpreter::functions::{self, NamedFunction};
use twig::interpreter::{Expression, Interpreter, Statement, tags};
use twig::node::Node;
use twig::{Attr, Error, Key, NodeClass, runtime as rt};

use crate::twig::component_runtime::{
    self, Embed, component_function, inject_function, props_check_class, props_in_outer_context,
    props_unset_attributes, props_without, provide_function,
};
use crate::twig::{component_node, props_node};

/// The functions of `callables::functions()`, by the path they have there.
const FUNCTIONS: [NamedFunction; 3] = [
    (
        "::symfony_ux_twig_component::twig::component_runtime::component_function",
        component_function,
    ),
    (
        "::symfony_ux_twig_component::twig::component_runtime::provide_function",
        provide_function,
    ),
    (
        "::symfony_ux_twig_component::twig::component_runtime::inject_function",
        inject_function,
    ),
];

/// Gives the tags and functions to Twig. A second call changes nothing.
pub fn register() {
    functions::add(&FUNCTIONS);
    tags::add(&[
        (component_node::CLASS, component),
        (props_node::CLASS, props),
    ]);
}

/// `ComponentNode`.
fn component(interpreter: &mut Interpreter<'_>, node: &Node) -> Result<Statement, Error> {
    let line = interpreter.debug_info(node);
    let component = node.get_node("component")?;
    let constant = if component_node::is_name(&component) {
        Some(component.attr_bytes("name").unwrap_or_default())
    } else if component.is(NodeClass::ConstantExpression)
        && let Some(Attr::Str(name)) = component.attr("value")
    {
        Some(name)
    } else {
        None
    };
    let literal_name = constant.is_some();
    let name = match constant {
        Some(name) => Expression::constant(Value::String(name.into())),
        None => interpreter.expression(&component)?,
    };
    let props = match node.node("props") {
        Some(props) => interpreter.expression(&props)?,
        None => Expression::constant(Value::Array(PhpArray::new())),
    };
    let template = node.attr_bytes("embedded_template").unwrap_or_default();
    let index = node
        .attr("embedded_index")
        .and_then(|a| a.as_int())
        .unwrap_or_default();
    let only = node.attr_true("only");
    let uses_outer_blocks = node.attr_true("uses_outer_blocks");
    let node_line = node.line();

    Ok(Statement::new(move |frame| {
        frame.set_line(line);
        let name = name.eval(frame)?;
        let props = props.eval(frame)?;
        component_runtime::embed_component(
            frame.env,
            frame.this,
            &frame.context,
            frame.blocks,
            Embed {
                name: &name,
                literal_name,
                props: &props,
                only,
                template: &template,
                index,
                uses_outer_blocks,
                line: node_line,
            },
            frame.out,
        )
    }))
}

/// One name of `{% props %}`.
struct Prop {
    name: Vec<u8>,
    /// The default value, for a prop that is not there and for one of the
    /// outer context: PHP compiles the expression two times.
    default: Option<(Expression, Expression)>,
}

/// `PropsNode`.
fn props(interpreter: &mut Interpreter<'_>, node: &Node) -> Result<Statement, Error> {
    let line = interpreter.debug_info(node);
    let mut props = Vec::new();
    for name in props_node::names(node) {
        let default = match node.node(Key::Str(name.clone())) {
            Some(value) => Some((
                interpreter.expression(&value)?,
                interpreter.expression(&value)?,
            )),
            None => None,
        };
        props.push(Prop { name, default });
    }
    let template_name = node.template_name().unwrap_or_default().into_bytes();
    let node_line = node.line();

    Ok(Statement::new(move |frame| {
        frame.set_line(line);
        if props.is_empty() {
            return Ok(());
        }
        let names: Vec<&[u8]> = props.iter().map(|prop| prop.name.as_slice()).collect();
        props_without(&mut frame.context, &names)?;
        for Prop { name, default } in &props {
            props_check_class(&frame.context, name, &template_name)?;
            let missing = !rt::has(&frame.context, name);
            let Some((when_missing, when_outer)) = default else {
                if missing {
                    let message = [b"Prop \"", name.as_slice(), b"\" should be defined."].concat();
                    return Err(rt::runtime_error(message, node_line, frame.this));
                }
                continue;
            };
            if missing {
                let value = when_missing.eval(frame)?;
                rt::set(&mut frame.context, name, value);
            }
            // overwrite the context value if a props with a similar name and a default value exist
            if props_in_outer_context(&frame.context, name) {
                let value = when_outer.eval(frame)?;
                rt::set(&mut frame.context, name, value);
            }
        }
        props_unset_attributes(&mut frame.context)
    }))
}
