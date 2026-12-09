//! Port of `Symfony\UX\TwigComponent\Test\InteractsWithTwigComponents`:
//! mount or render a component in a test.
//!
//! PHP's trait reads the services of `KernelTestCase`'s container, and
//! throws a `LogicException` in other test cases. The Rust trait asks the
//! test for the services instead ([`InteractsWithTwigComponents::component_factory`]
//! and [`InteractsWithTwigComponents::twig`]), so it has no such check.
//!
//! twig-rs compiles templates ahead of time: `renderTwigComponent()`
//! renders through `createTemplate()`, so its template strings
//! ([`template_source`]) must be in the strings the application
//! compiles.
//!
//! Upstream: symfony/ux-twig-component src/Test/InteractsWithTwigComponents.php

use php_value::{Key, Object, PhpArray, Value};
use twig::{Environment, Error};

use crate::component_factory::ComponentFactory;
use crate::test::rendered_component::RenderedComponent;

/// The template `renderTwigComponent()` creates: for no blocks, or for
/// the component `name` with these blocks.
#[must_use]
pub fn template_source(name: &str, blocks: &[Vec<u8>]) -> Vec<u8> {
    if blocks.is_empty() {
        return b"{{ component(name, data) }}".to_vec();
    }

    let mut template = format!("{{% component \"{}\" with data %}}", addslashes(name)).into_bytes();

    for block_name in blocks {
        template.extend_from_slice(b"{% block ");
        template.extend_from_slice(block_name);
        template.extend_from_slice(b" %}{{ blocks.");
        template.extend_from_slice(block_name);
        template.extend_from_slice(b"|raw }}{% endblock %}");
    }

    template.extend_from_slice(b"{% endcomponent %}");
    template
}

/// PHP's `addslashes()`.
fn addslashes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\'' | '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\0' => out.push_str("\\0"),
            _ => out.push(c),
        }
    }
    out
}

/// `InteractsWithTwigComponents`.
pub trait InteractsWithTwigComponents {
    /// `static::getContainer()->get('ux.twig_component.component_factory')`.
    fn component_factory(&self) -> &ComponentFactory;

    /// `self::getContainer()->get('twig')`.
    fn twig(&self) -> &Environment;

    /// `mountTwigComponent($name, $data)`.
    ///
    /// # Errors
    ///
    /// What `ComponentFactory::create()` throws.
    fn mount_twig_component(&self, name: &str, data: PhpArray) -> Result<Object, Error> {
        Ok(self
            .component_factory()
            .create(name.as_bytes(), data)?
            .component()
            .clone())
    }

    /// `renderTwigComponent($name, $data, $content, $blocks)`.
    ///
    /// # Errors
    ///
    /// A template that is not compiled ([`template_source`]), or what
    /// the rendering throws.
    fn render_twig_component(
        &self,
        name: &str,
        data: PhpArray,
        content: Option<&str>,
        blocks: PhpArray,
    ) -> Result<RenderedComponent, Error> {
        let mut merged = blocks;
        merged.insert("content", content.map_or(Value::Null, Value::from));
        let mut blocks = PhpArray::new();
        for (key, value) in merged.iter() {
            if value.is_truthy() {
                blocks.insert(key.clone(), value.clone());
            }
        }

        let twig = self.twig();
        let mut context = PhpArray::new();
        if blocks.is_empty() {
            context.insert("name", Value::from(name));
            context.insert("data", Value::Array(data));
            let template = twig.create_template(&template_source(name, &[]), None)?;
            return Ok(rendered(template.render(twig, context)?));
        }

        let names: Vec<Vec<u8>> = blocks
            .keys()
            .map(|key| match key {
                Key::Int(i) => i.to_string().into_bytes(),
                Key::Str(s) => s.as_bytes().to_vec(),
            })
            .collect();
        let template = twig.create_template(&template_source(name, &names), None)?;
        context.insert("data", Value::Array(data));
        context.insert("blocks", Value::Array(blocks));
        Ok(rendered(template.render(twig, context)?))
    }
}

/// `new RenderedComponent($html)`.
fn rendered(html: Vec<u8>) -> RenderedComponent {
    RenderedComponent::new(
        String::from_utf8(html)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()),
    )
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{addslashes, template_source};

    #[rstest]
    #[case::plain("a_b", "a_b")]
    #[case::quotes("a\"b'c\\d", "a\\\"b\\'c\\\\d")]
    #[case::nul("a\0b", "a\\0b")]
    fn addslashes_escapes(#[case] input: &str, #[case] expected: &str) {
        assert_eq!(addslashes(input), expected);
    }

    #[rstest]
    #[case::no_blocks("x", &[], "{{ component(name, data) }}")]
    #[case::blocks(
        "WithSlots",
        &[b"slot1".to_vec(), b"content".to_vec()],
        "{% component \"WithSlots\" with data %}{% block slot1 %}{{ blocks.slot1|raw }}{% endblock %}{% block content %}{{ blocks.content|raw }}{% endblock %}{% endcomponent %}"
    )]
    fn template(#[case] name: &str, #[case] blocks: &[Vec<u8>], #[case] expected: &str) {
        assert_eq!(template_source(name, blocks), expected.as_bytes());
    }
}
