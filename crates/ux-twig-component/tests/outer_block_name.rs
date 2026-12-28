//! The runtime of `outer_block_name_extension.rs`.
//!
//! Upstream: symfony/ux-twig-component tests/Integration/Twig/ComponentNodeTest.php

use php_value::{Key, Value};
use twig::runtime::{Call, R, to_php_string};

#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature of a Twig function"
)]
/// `static fn (array $context, string $name): string => $context['outerBlocks']->$name()`.
pub fn outer_block_name(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let name = to_php_string(&arguments[0])?;
    let Some(Value::Object(outer_blocks)) = call.context.get(&Key::from("outerBlocks")) else {
        panic!("no outerBlocks");
    };
    Ok(outer_blocks
        .call_method(&name.to_string_lossy(), &[])
        .expect("__call()")?)
}
