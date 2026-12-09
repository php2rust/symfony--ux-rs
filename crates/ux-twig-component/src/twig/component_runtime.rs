//! Port of `Symfony\UX\TwigComponent\Twig\ComponentRuntime` (internal):
//! the runtime of the `component`, `provide` and `inject` functions and
//! of the `{% component %}` tag.
//!
//! PHP's `$renderers` container (`ux.twig_component.component_renderer_locator`)
//! is a map of [`ComponentNameRenderer`]s here, by lower-case name. The
//! component stack is the renderer's ([`ComponentRenderer::component_stack`]),
//! the same service in PHP.
//!
//! Upstream: symfony/ux-twig-component src/Twig/ComponentRuntime.php

use std::collections::HashMap;
use std::fmt;

use php_value::value::new_object;
use php_value::{Key, Object, PhpArray, PhpString, Thrown, Value};
use twig::runtime::core::to_array;
use twig::runtime::{Call, R, to_php_string};
use twig::template::{Blocks, Context, Template};
use twig::{Environment, Error};

use crate::block_stack::{BlockStack, TemplateFrame};
use crate::component_renderer::ComponentRenderer;
use crate::component_renderer_interface::ComponentRendererInterface;
use crate::event::pre_render_event::PreRenderEvent;

/// The runtime's class.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\Twig\\ComponentRuntime";

/// A service of the renderer locator: renders the component of its name
/// from its props (`->render($props)`, as `UXIconRuntime` does for
/// `UX:Icon`).
pub trait ComponentNameRenderer {
    /// `render($props)`.
    ///
    /// # Errors
    ///
    /// What rendering throws.
    fn render(&self, props: &PhpArray) -> Result<Vec<u8>, Error>;
}

/// `ComponentRuntime`.
pub struct ComponentRuntime {
    renderer: ComponentRenderer,
    renderers: HashMap<Vec<u8>, Box<dyn ComponentNameRenderer>>,
}

impl fmt::Debug for ComponentRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentRuntime")
            .field("renderers", &self.renderers.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl ComponentRuntime {
    /// `new ComponentRuntime($renderer, $renderers, $componentStack)`.
    /// The keys of `renderers` are lower-case component names.
    #[must_use]
    pub fn new(
        renderer: ComponentRenderer,
        renderers: HashMap<Vec<u8>, Box<dyn ComponentNameRenderer>>,
    ) -> Self {
        Self {
            renderer,
            renderers,
        }
    }

    /// The renderer.
    #[must_use]
    pub const fn renderer(&self) -> &ComponentRenderer {
        &self.renderer
    }

    /// `finishEmbedComponent()`.
    ///
    /// # Errors
    ///
    /// What a listener throws.
    pub fn finish_embed_component(&self) -> Result<(), Error> {
        self.renderer.finish_embedded_component_render()
    }

    /// `preRender($name, $props)`.
    ///
    /// # Errors
    ///
    /// What a listener throws.
    pub fn pre_render(&self, name: &[u8], props: &PhpArray) -> Result<Option<Vec<u8>>, Error> {
        self.renderer.pre_create_for_render(name, props)
    }

    /// `render($name, $props)`.
    ///
    /// # Errors
    ///
    /// What creating or rendering the component throws.
    pub fn render(
        &self,
        env: &Environment,
        name: &[u8],
        props: PhpArray,
    ) -> Result<Vec<u8>, Error> {
        if let Some(renderer) = self.renderers.get(&name.to_ascii_lowercase()) {
            return renderer.render(&props);
        }

        self.renderer.create_and_render(env, name, props)
    }

    /// `startEmbedComponent($name, $props, $context, $hostTemplateName,
    /// $index)`.
    ///
    /// # Errors
    ///
    /// What creating the component and the listeners throw.
    pub fn start_embed_component(
        &self,
        name: &[u8],
        props: PhpArray,
        context: PhpArray,
        host_template_name: &[u8],
        index: i64,
    ) -> Result<PreRenderEvent, Error> {
        self.renderer.start_embedded_component_render(
            name,
            props,
            context,
            host_template_name,
            index,
        )
    }

    /// `provide($key, $value)`.
    ///
    /// # Errors
    ///
    /// The `LogicException` outside of a component template.
    pub fn provide(&self, key: &[u8], value: Value) -> Result<(), Error> {
        let Some(current) = self.renderer.component_stack().current_component()? else {
            return Err(Error::exception(
                "LogicException",
                format!(
                    "The \"provide()\" Twig function cannot be called outside of a component template, \"{}\" key was being provided.",
                    String::from_utf8_lossy(key)
                ),
            ));
        };

        current.provide(key, value)
    }

    /// `inject($key, $default)`: the value the nearest parent component
    /// provides.
    ///
    /// # Errors
    ///
    /// None in PHP; a poisoned stack lock.
    pub fn inject(&self, key: &[u8], default: Value) -> Result<Value, Error> {
        for mounted in self
            .renderer
            .component_stack()
            .components_from_current()?
            .into_iter()
            .skip(1)
        {
            if mounted.has_provided(key)? {
                return mounted.provided(key);
            }
        }

        Ok(default)
    }
}

/// PHP's `TypeError` for a parameter of a runtime method.
fn type_error(
    method: &str,
    position: usize,
    parameter: &str,
    expected: &str,
    given: &Value,
) -> Error {
    Error::exception(
        "TypeError",
        format!(
            "{CLASS}::{method}(): Argument #{position} (${parameter}) must be of type {expected}, {} given",
            given.debug_type()
        ),
    )
}

/// A `string` parameter in PHP's coercive typing mode.
fn string_arg(method: &str, position: usize, parameter: &str, value: &Value) -> R<PhpString> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => to_php_string(value),
        Value::Object(o) if o.is_stringable() => to_php_string(value),
        other => Err(type_error(method, position, parameter, "string", other)),
    }
}

/// The `component` function: `getRuntime(ComponentRuntime::class)->render()`.
pub fn component_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let name = string_arg("render", 1, "name", &arguments.next().unwrap_or_default())?;
    let props = match arguments.next() {
        None => PhpArray::new(),
        Some(Value::Array(props)) => props,
        Some(other) => return Err(type_error("render", 2, "props", "array", &other)),
    };
    let runtime = call.env.runtime_of::<ComponentRuntime>(CLASS)?;
    Ok(Value::String(PhpString::from(runtime.render(
        call.env,
        name.as_bytes(),
        props,
    )?)))
}

/// The `provide` function.
pub fn provide_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let key = string_arg("provide", 1, "key", &arguments.next().unwrap_or_default())?;
    let value = arguments.next().unwrap_or_default();
    let runtime = call.env.runtime_of::<ComponentRuntime>(CLASS)?;
    runtime.provide(key.as_bytes(), value)?;
    Ok(Value::Null)
}

/// The `inject` function.
pub fn inject_function(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let mut arguments = arguments.into_iter();
    let key = string_arg("inject", 1, "key", &arguments.next().unwrap_or_default())?;
    let default = arguments.next().unwrap_or_default();
    let runtime = call.env.runtime_of::<ComponentRuntime>(CLASS)?;
    runtime.inject(key.as_bytes(), default)
}

/// What the compiled `{% component %}` tag gives [`embed_component`].
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the attributes of ComponentNode, as the compiled code gives them"
)]
pub struct Embed<'a> {
    /// The component name: the bare name, or the value of the expression.
    pub name: &'a Value,
    /// Whether `name` is the bare name (`{% component Alert %}`).
    pub literal_name: bool,
    /// The props expression's value (`[]` without `with`).
    pub props: &'a Value,
    /// `only`.
    pub only: bool,
    /// The embedded template's name.
    pub template: &'a [u8],
    /// The embedded template's index.
    pub index: i64,
    /// The tag's line.
    pub line: i64,
}

/// `ComponentNode::compile()`'s code: renders an embedded component.
///
/// # Errors
///
/// The `SyntaxError` for a name that is not a string, scalar or
/// `Stringable`; the `TypeError` for props that are not an array; and
/// what creating and rendering the component throws.
pub fn embed_component(
    env: &Environment,
    this: &Template,
    context: &Context,
    blocks: &Blocks,
    embed: Embed<'_>,
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    let runtime = env.runtime_of::<ComponentRuntime>(CLASS)?;

    let name = if embed.literal_name {
        to_php_string(embed.name)?
    } else {
        match embed.name {
            Value::Null | Value::Array(_) => return Err(component_name_error(this, &embed)),
            Value::Object(o) if !o.is_stringable() => {
                return Err(component_name_error(this, &embed));
            }
            other => to_php_string(other)?,
        }
    };

    let props = match to_array(env, embed.props, true)? {
        Value::Array(props) => props,
        other => return Err(type_error("preRender", 2, "props", "array", &other)),
    };

    /*
     * Block 1) PreCreateForRender handling
     *
     * We call code to trigger the PreCreateForRender event. If the event returns
     * a string, we return that string and skip the rest of the rendering process.
     */
    if let Some(pre_rendered) = runtime.pre_render(name.as_bytes(), &props)? {
        out.extend_from_slice(&pre_rendered);
        return Ok(());
    }

    /*
     * Block 2) Create the component & return render info
     */
    let pre_render_event = runtime.start_embed_component(
        name.as_bytes(),
        props,
        if embed.only {
            PhpArray::new()
        } else {
            context.clone()
        },
        this.name(),
        embed.index,
    )?;

    let mut embedded_context = pre_render_event.variables().clone();
    // Add __parent__ to the embedded context: this is used in its extends
    embedded_context.insert(
        "__parent__",
        Value::String(pre_render_event.template().clone()),
    );

    /*
     * Block 3) Add & update the block stack
     */
    let outer_blocks = match embedded_context.get(&Key::from("outerBlocks")) {
        None | Some(Value::Null) => {
            let stack = new_object(BlockStack::new());
            embedded_context.insert("outerBlocks", Value::Object(stack.clone()));
            stack
        }
        Some(Value::Object(stack)) => stack.clone(),
        Some(other) => {
            return Err(Error::exception(
                "Error",
                format!(
                    "Call to a member function convert() on {}",
                    other.debug_type()
                ),
            ));
        }
    };
    let Some(stack) = outer_blocks.downcast_ref::<BlockStack>() else {
        return Err(Error::exception(
            "Error",
            format!(
                "Call to undefined method {}::convert()",
                outer_blocks.class()
            ),
        ));
    };
    let embedded_blocks = stack.convert(blocks, embed.index, Some(TemplateFrame::of(this)), &[])?;

    /*
     * Block 4) Render the component template
     */
    this.load(
        env,
        &Value::String(embed.template.into()),
        embed.line,
        Some(embed.index),
    )?
    .display(env, embedded_context, &embedded_blocks, out)?;

    runtime.finish_embed_component()
}

/// The `SyntaxError` of a component expression that is no name.
fn component_name_error(this: &Template, embed: &Embed<'_>) -> Error {
    Error::syntax(
        format!(
            "The component expression passed to \"{{% component %}}\" must evaluate to a component name (string/scalar/Stringable). Got \"{}\".",
            embed.name.debug_type()
        ),
        embed.line,
        Some(this.source().clone()),
    )
}

/// The attributes of the context (`$context['attributes']`).
fn context_attributes(context: &Context, method: &str) -> Result<Object, Error> {
    match context.get(&Key::from("attributes")) {
        Some(Value::Object(attributes)) => Ok(attributes.clone()),
        other => Err(Error::exception(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                other.map_or_else(|| "null".to_owned(), Value::debug_type)
            ),
        )),
    }
}

/// A method of the attributes object.
fn call_attributes(attributes: &Object, method: &str, arguments: &[Value]) -> R {
    attributes
        .call_method(method, arguments)
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::{method}()",
                    attributes.class()
                ),
                0,
            ))
        })
        .map_err(Error::from)
}

/// `PropsNode::compile()`'s
/// `$context['attributes'] = $context['attributes']->without(...$propsNames);`.
///
/// # Errors
///
/// PHP's `Error` when the context has no attributes object.
pub fn props_without(context: &mut Context, names: &[&[u8]]) -> Result<(), Error> {
    let attributes = context_attributes(context, "without")?;
    let names: Vec<Value> = names
        .iter()
        .map(|name| Value::String((*name).into()))
        .collect();
    let without = call_attributes(&attributes, "without", &names)?;
    context.insert("attributes", without);
    Ok(())
}

/// `PropsNode::compile()`'s check that the component class does not
/// define the prop (`$context['__props']`).
///
/// # Errors
///
/// The `RuntimeError` when it does.
pub fn props_check_class(context: &Context, name: &[u8], template: &[u8]) -> Result<(), Error> {
    let defined = matches!(
        context.get(&Key::from("__props")),
        Some(Value::Array(props)) if props.contains_key(&Key::from_bytes(name))
    );
    if !defined {
        return Ok(());
    }

    let component_class = match context.get(&Key::from("this")) {
        None | Some(Value::Null) => String::new(),
        Some(this) => this.debug_type(),
    };
    Err(Error::runtime(
        format!(
            "Cannot define prop \"{}\" in template \"{}\". Property already defined in component class \"{component_class}\".",
            String::from_utf8_lossy(name),
            String::from_utf8_lossy(template)
        ),
        -1,
        None,
    ))
}

/// `array_key_exists($name, $context['__context'] ?? [])`.
#[must_use]
pub fn props_in_outer_context(context: &Context, name: &[u8]) -> bool {
    matches!(
        context.get(&Key::from("__context")),
        Some(Value::Array(outer)) if outer.contains_key(&Key::from_bytes(name))
    )
}

/// `PropsNode::compile()`'s
/// `foreach ($context['attributes']->all() as $key => $value) unset($context[$key]);`.
///
/// # Errors
///
/// PHP's `Error` when the context has no attributes object.
pub fn props_unset_attributes(context: &mut Context) -> Result<(), Error> {
    let attributes = context_attributes(context, "all")?;
    let Value::Array(all) = call_attributes(&attributes, "all", &[])? else {
        return Ok(());
    };
    for (key, _) in all.iter() {
        context.remove(key);
    }
    Ok(())
}
