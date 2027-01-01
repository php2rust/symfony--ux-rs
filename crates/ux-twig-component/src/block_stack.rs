//! Port of `Symfony\UX\TwigComponent\BlockStack`: unique names for the
//! "outer blocks" of a component.
//!
//! With them, `block(outerBlocks.name)` in a component template finds
//! the block of the template that wrote the component tag.
//!
//! PHP finds the templates on the call stack with `debug_backtrace()`;
//! twig-rs gives them with `twig::template::backtrace()` ([`frames`]).
//! A template's class in PHP is `__TwigTemplate_<hash>___<index>`, so a
//! [`TemplateFrame`] is the template name with the embedded template
//! index (twig's `Template::index()`).
//!
//! Upstream: symfony/ux-twig-component src/BlockStack.php

use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasher, Hasher};
#[expect(
    clippy::disallowed_types,
    reason = "the call stack of twig-rs shares its templates"
)]
use std::rc::Rc;
use std::sync::Mutex;

use php_value::{PhpArray, PhpObject, Thrown, Value};
use twig::Error;
use twig::template::{self, Blocks, Template};

/// `OUTER_BLOCK_PREFIX`.
const OUTER_BLOCK_PREFIX: &[u8] = b"outer__";

/// `OUTER_BLOCK_FALLBACK_NAME`.
pub const OUTER_BLOCK_FALLBACK_NAME: &[u8] = b"outer__block_fallback";

/// A `Template` object on the call stack: its class, as the template
/// name and the embedded template index (`0` for a template of its own,
/// as PHP's `(int)` of a class name without `___` gives).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateFrame<'a> {
    /// `getTemplateName()`.
    pub name: &'a [u8],
    /// The `N` of `__TwigTemplate_<hash>___N`.
    pub index: i64,
}

impl<'a> TemplateFrame<'a> {
    /// The frame of a twig template.
    #[must_use]
    pub fn of(template: &'a Template) -> Self {
        Self {
            name: template.name(),
            index: template.index().unwrap_or(0),
        }
    }
}

/// The frames of the `Template` objects of `debug_backtrace()`
/// ([`twig::template::backtrace`]), innermost first.
#[must_use]
#[expect(
    clippy::disallowed_types,
    reason = "the call stack of twig-rs shares its templates"
)]
pub fn frames(templates: &[Rc<Template>]) -> Vec<TemplateFrame<'_>> {
    templates
        .iter()
        .map(|template| TemplateFrame::of(template))
        .collect()
}

/// `mt_rand()`: a number from 0 to `mt_getrandmax()`.
///
/// No crate is added for it: as twig-rs's `random()`, the random keys of
/// std's `RandomState` give the number.
fn mt_rand() -> i64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u8(0);
    i64::try_from(hasher.finish() % (1 << 31)).unwrap_or(0)
}

/// The new names of one block: target (embedded template) index, then
/// host index, to the new name.
type NewNames = BTreeMap<i64, BTreeMap<i64, Vec<u8>>>;

/// The class.
pub const CLASS: &str = "Symfony\\UX\\TwigComponent\\BlockStack";

/// `BlockStack`: a PHP object (the `outerBlocks` template variable).
#[derive(Debug, Default)]
pub struct BlockStack {
    /// `$stack`: the new names of each block.
    stack: Mutex<HashMap<Vec<u8>, NewNames>>,
}

/// The error of a poisoned lock.
fn poisoned() -> Error {
    Error::exception("LogicException", "The block stack lock is poisoned.")
}

impl BlockStack {
    /// `new BlockStack()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `convert($blocks, $targetEmbeddedTemplateIndex, $caller)`: the
    /// blocks with each outer block renamed to `outer__<name>_<random>`,
    /// so that the blocks of nested components do not override each
    /// other.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub fn convert(
        &self,
        blocks: &Blocks,
        target_embedded_template_index: i64,
        caller: Option<TemplateFrame<'_>>,
    ) -> Result<Blocks, Error> {
        self.convert_with(
            blocks,
            target_embedded_template_index,
            caller,
            &frames(&template::backtrace()),
            mt_rand,
        )
    }

    /// [`Self::convert`] with this call stack and `mt_rand()`.
    fn convert_with(
        &self,
        blocks: &Blocks,
        target_embedded_template_index: i64,
        caller: Option<TemplateFrame<'_>>,
        backtrace: &[TemplateFrame<'_>],
        mut random: impl FnMut() -> i64,
    ) -> Result<Blocks, Error> {
        let mut stack = self.stack.lock().map_err(|_| poisoned())?;
        let mut new_blocks = Blocks::new();
        let mut host_embedded_template_index = None;
        for (block_name, block) in blocks.iter() {
            // Keep already converted outer blocks untouched
            if block_name.starts_with(OUTER_BLOCK_PREFIX) {
                new_blocks.insert(block_name, block.clone());
                continue;
            }

            // Determine the location of the block where it is defined in the host Template.
            // Each component has its own embedded template. That template's index uniquely
            // identifies the block definition.
            let host = *host_embedded_template_index
                .get_or_insert_with(|| Self::find_host_embedded_template_index(caller, backtrace));

            // Change the name of outer blocks to something unique so blocks of nested components aren't overridden,
            // which otherwise might cause a recursion loop when nesting components.
            let new_name = [
                OUTER_BLOCK_PREFIX,
                block_name,
                b"_",
                random().to_string().as_bytes(),
            ]
            .concat();
            new_blocks.insert(new_name.clone(), block.clone());

            // The host index combined with the index of the embedded template where the block can be used (target)
            // allows us to remember the link between the original name and the new randomized name.
            // That way we can map a call like `block(outerBlocks.block_name)` to the randomized name.
            stack
                .entry(block_name.to_vec())
                .or_default()
                .entry(target_embedded_template_index)
                .or_default()
                .insert(host, new_name);
        }
        drop(stack);

        Ok(new_blocks)
    }

    /// `passThrough($blocks)`: only the blocks an earlier conversion
    /// renamed.
    #[must_use]
    pub fn pass_through(blocks: &Blocks) -> Blocks {
        let mut passed_through_blocks = Blocks::new();
        for (block_name, block) in blocks.iter() {
            if block_name.starts_with(OUTER_BLOCK_PREFIX) {
                passed_through_blocks.insert(block_name, block.clone());
            }
        }
        passed_through_blocks
    }

    /// `__call($name, $arguments)` (`outerBlocks.<name>`): the new name of
    /// the outer block `name` for the template that calls it, or
    /// [`OUTER_BLOCK_FALLBACK_NAME`].
    ///
    /// # Errors
    ///
    /// None in PHP; a poisoned lock.
    pub fn call(&self, name: &[u8]) -> Result<Vec<u8>, Error> {
        self.call_with(name, &frames(&template::backtrace()))
    }

    /// [`Self::call`] with this call stack.
    fn call_with(&self, name: &[u8], backtrace: &[TemplateFrame<'_>]) -> Result<Vec<u8>, Error> {
        let (calling_embedded_template_index, host_embedded_template_index) =
            Self::find_calling_and_host_embedded_template_indexes(backtrace);

        Ok(self
            .stack
            .lock()
            .map_err(|_| poisoned())?
            .get(name)
            .and_then(|targets| targets.get(&calling_embedded_template_index))
            .and_then(|hosts| hosts.get(&host_embedded_template_index))
            .cloned()
            .unwrap_or_else(|| OUTER_BLOCK_FALLBACK_NAME.to_vec()))
    }

    fn find_host_embedded_template_index(
        caller: Option<TemplateFrame<'_>>,
        backtrace: &[TemplateFrame<'_>],
    ) -> i64 {
        // The template calling convert() is the first one the call stack scan below would find
        if let Some(caller) = caller
            && caller.index != 0
        {
            return caller.index;
        }

        // If there's no template index, then we're in a component template
        // and we need to go up until we find the embedded template
        // (which will have the block definitions).
        backtrace
            .iter()
            .map(|trace| trace.index)
            .find(|&index| index != 0)
            .unwrap_or(0)
    }

    /// The index of the template calling `outerBlocks`, and the index of
    /// the embedded template that has the outer block definition.
    fn find_calling_and_host_embedded_template_indexes(
        backtrace: &[TemplateFrame<'_>],
    ) -> (i64, i64) {
        let calling_embedded_template_index = backtrace.first().map_or(0, |trace| trace.index);
        let mut block_caller_stack: Vec<TemplateFrame<'_>> = Vec::new();
        let mut renderer: Option<TemplateFrame<'_>> = None;

        for &trace in backtrace {
            let Some(renderer) = renderer else {
                if trace.index != 0 {
                    // This class is an embedded template.
                    // Next class is either the renderer or a previous template that's passing blocks through.
                    block_caller_stack.push(trace);
                    continue;
                }
                // If it's not an embedded template anymore, we've reached the renderer.
                // From now on we'll travel back up the hierarchy.
                renderer = Some(trace);
                continue;
            };
            if trace == renderer || block_caller_stack.contains(&trace) {
                continue;
            }

            if trace.index == 0 {
                continue;
            }

            // This is the first template that's not part of the callstack,
            // so it's the template that has the outer block definition.
            return (calling_embedded_template_index, trace.index);
        }

        // If the component is not an embedded one, just return 0, so the fallback content (aka nothing) is used.
        (calling_embedded_template_index, 0)
    }
}

/// The object behind `outerBlocks`: `outerBlocks.<name>` is `__call()`.
impl PhpObject for BlockStack {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["convert".to_owned(), "__call".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let _ = arguments;
        Some(
            self.call(name.as_bytes())
                .map(|name| Value::String(name.into()))
                .map_err(|e| {
                    Thrown::new(
                        e.class(),
                        String::from_utf8_lossy(e.message()).into_owned(),
                        0,
                    )
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{BlockStack, OUTER_BLOCK_FALLBACK_NAME, TemplateFrame};

    const fn frame(name: &'static [u8], index: i64) -> TemplateFrame<'static> {
        TemplateFrame { name, index }
    }

    /// The first frame that is not embedded is the renderer; the first
    /// embedded frame after it that is not the renderer and not one of
    /// the frames before it is the host.
    #[rstest]
    #[case::component_then_page(
        &[frame(b"component", 0), frame(b"page", 2), frame(b"page", 0), frame(b"page", 1)],
        2
    )]
    #[case::no_host(&[frame(b"component", 0)], 0)]
    #[case::renderer_skipped(&[frame(b"embed", 3), frame(b"renderer", 0), frame(b"renderer", 0), frame(b"embed", 3), frame(b"host", 5)], 5)]
    fn host_from_caller(#[case] backtrace: &[TemplateFrame<'static>], #[case] expected: i64) {
        assert_eq!(
            BlockStack::find_calling_and_host_embedded_template_indexes(backtrace),
            (backtrace[0].index, expected)
        );
    }

    #[rstest]
    #[case::caller(Some(frame(b"page", 4)), &[frame(b"page", 7)], 4)]
    #[case::caller_not_embedded(Some(frame(b"page", 0)), &[frame(b"x", 0), frame(b"page", 7)], 7)]
    #[case::nothing(None, &[], 0)]
    fn host(
        #[case] caller: Option<TemplateFrame<'static>>,
        #[case] backtrace: &[TemplateFrame<'static>],
        #[case] expected: i64,
    ) {
        assert_eq!(
            BlockStack::find_host_embedded_template_index(caller, backtrace),
            expected
        );
    }

    #[rstest]
    fn call_falls_back_without_a_converted_block() {
        let stack = BlockStack::new();
        assert_eq!(
            stack
                .call_with(b"content", &[frame(b"component", 1)])
                .unwrap(),
            OUTER_BLOCK_FALLBACK_NAME
        );
    }

    #[rstest]
    fn call_without_a_template_falls_back() {
        let stack = BlockStack::new();
        assert_eq!(
            stack.call_with(b"content", &[]).unwrap(),
            OUTER_BLOCK_FALLBACK_NAME
        );
    }
}
