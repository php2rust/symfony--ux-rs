//! Port of `Symfony\UX\Css\Engine\Stylesheet` (internal): Panda's
//! `Stylesheet::processDecoder()` and `toCss()`
//! (packages/core/src/stylesheet.ts) for the utilities layer.
//!
//! Upstream: symfony/ux-css src/Engine/Stylesheet.php

use crate::engine::atomic_style::AtomicStyle;
use crate::engine::breakpoints::Breakpoints;
use crate::engine::css::{NodeKind, Root, optimizer};
use crate::engine::{sort_style_rules, style_stringifier};
use crate::exception::Error;

/// `Stylesheet`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stylesheet<'a> {
    breakpoints: Option<&'a Breakpoints>,
}

impl<'a> Stylesheet<'a> {
    /// `new Stylesheet($breakpoints)`.
    #[must_use]
    pub const fn new(breakpoints: Option<&'a Breakpoints>) -> Self {
        Self { breakpoints }
    }

    /// `render()`: `tokens` is the content of the tokens layer, see
    /// [`crate::engine::token_css`], and `reset` the content of the reset
    /// layer, see [`crate::engine::reset_css`].
    pub fn render(
        self,
        styles: &[AtomicStyle],
        tokens: &Root,
        reset: &Root,
    ) -> Result<String, Error> {
        Ok(self.build(styles, tokens, reset)?.to_string())
    }

    /// `build()`.
    pub fn build(self, styles: &[AtomicStyle], tokens: &Root, reset: &Root) -> Result<Root, Error> {
        let mut root = Root::new();
        for (name, content) in [("reset", reset), ("tokens", tokens)] {
            if !content.is_empty() {
                let layer = root.create_in(Root::ROOT, NodeKind::at_rule("layer", name));
                root.graft(layer, content);
            }
        }
        let layer = root.create_in(Root::ROOT, NodeKind::at_rule("layer", "utilities"));
        for style in sort_style_rules::sort(styles) {
            root.graft(layer, &style_stringifier::stringify(&style.result)?);
        }
        self.expand_breakpoint_at_rules(&mut root)?;
        optimizer::optimize(&mut root);
        Ok(root)
    }

    /// `expandBreakpointAtRules()`: port of
    /// `Breakpoints::expandScreenAtRule()`
    /// (packages/core/src/breakpoints.ts).
    fn expand_breakpoint_at_rules(self, root: &mut Root) -> Result<(), Error> {
        let conditions = self
            .breakpoints
            .map(Breakpoints::conditions)
            .transpose()?
            .unwrap_or_default();
        let mut result = Ok(());
        root.walk(Root::ROOT, &mut |root, node| {
            if let NodeKind::AtRule { name, params, .. } = &mut root[node].kind
                && name == "breakpoint"
            {
                let Some(condition) = conditions.get(params) else {
                    result = Err(Error::InvalidArgument(format!(
                        "No \"{params}\" breakpoint found."
                    )));
                    return false;
                };
                "media".clone_into(name);
                *params = condition.params.clone().unwrap_or_default();
            }
            true
        });
        result
    }
}
