//! Port of `Symfony\UX\Css\Engine\Css\{Node, Container, Root, Rule, AtRule, Declaration}`
//! (internal): a minimal CSS tree that mirrors the postcss behaviors Panda
//! relies on.
//!
//! PHP's nodes point at each other. Here one [`Root`] owns every node of
//! its tree, and a [`NodeId`] names one; a node keeps its id when it leaves
//! its parent. Where upstream passes a list of nodes, a `Root` that holds
//! them is passed, and [`Root::graft()`] copies them into another tree.
//!
//! Upstream: symfony/ux-css src/Engine/Css/AtRule.php src/Engine/Css/Container.php src/Engine/Css/Declaration.php src/Engine/Css/Node.php src/Engine/Css/Root.php src/Engine/Css/Rule.php

use std::ops::{Index, IndexMut};

use crate::engine::condition_parser::trim;

/// A node of a [`Root`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(usize);

/// The class of a node, with its own properties.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// `Root`.
    Root,
    /// `Rule`.
    Rule {
        /// `$selector`.
        selector: String,
    },
    /// `AtRule`.
    AtRule {
        /// `$name`.
        name: String,
        /// `$params`.
        params: String,
        /// `$afterName`.
        after_name: String,
    },
    /// `Declaration`.
    Declaration {
        /// `$property`.
        property: String,
        /// `$value`.
        value: String,
        /// `$important`.
        important: bool,
    },
}

impl NodeKind {
    /// `new Rule($selector)`.
    #[must_use]
    pub fn rule(selector: impl Into<String>) -> Self {
        Self::Rule {
            selector: selector.into(),
        }
    }

    /// `new AtRule($name, $params)`.
    #[must_use]
    pub fn at_rule(name: impl Into<String>, params: impl Into<String>) -> Self {
        Self::AtRule {
            name: name.into(),
            params: params.into(),
            after_name: " ".to_owned(),
        }
    }

    /// `new Declaration($property, $value, $important)`.
    #[must_use]
    pub fn declaration(
        property: impl Into<String>,
        value: impl Into<String>,
        important: bool,
    ) -> Self {
        Self::Declaration {
            property: property.into(),
            value: value.into(),
            important,
        }
    }

    /// `$node instanceof Container`.
    #[must_use]
    pub const fn is_container(&self) -> bool {
        !matches!(self, Self::Declaration { .. })
    }

    /// `$node instanceof Rule`.
    #[must_use]
    pub const fn is_rule(&self) -> bool {
        matches!(self, Self::Rule { .. })
    }

    /// `$selector` of a rule, `""` for another node.
    #[must_use]
    pub fn selector(&self) -> &str {
        match self {
            Self::Rule { selector } => selector,
            _ => "",
        }
    }
}

/// A node: its kind, its place in the tree, and the whitespace around it.
#[derive(Debug, Clone)]
pub struct Node {
    /// The class.
    pub kind: NodeKind,
    /// `$parent`.
    pub parent: Option<NodeId>,
    /// `$before`.
    pub before: String,
    /// `$nodes`.
    pub nodes: Vec<NodeId>,
    /// `$after`.
    pub after: String,
    /// `$iterators`: for each `each()` that runs, the index of the node it
    /// goes to next.
    iterators: Vec<usize>,
}

/// `Root`: a tree.
#[derive(Debug, Clone)]
pub struct Root {
    nodes: Vec<Node>,
}

impl Default for Root {
    fn default() -> Self {
        Self::new()
    }
}

impl Index<NodeId> for Root {
    type Output = Node;

    fn index(&self, node: NodeId) -> &Node {
        &self.nodes[node.0]
    }
}

impl IndexMut<NodeId> for Root {
    fn index_mut(&mut self, node: NodeId) -> &mut Node {
        &mut self.nodes[node.0]
    }
}

/// What `each()` and `walk()` call; `false` stops them.
type Callback<'a> = &'a mut dyn FnMut(&mut Root, NodeId) -> bool;

impl Root {
    /// The root node.
    pub const ROOT: NodeId = NodeId(0);

    /// `new Root()`.
    #[must_use]
    pub fn new() -> Self {
        let mut root = Self { nodes: Vec::new() };
        root.create(NodeKind::Root);
        root
    }

    /// Whether the tree has no content.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self[Self::ROOT].nodes.is_empty()
    }

    /// A new node, without a parent.
    pub fn create(&mut self, kind: NodeKind) -> NodeId {
        self.nodes.push(Node {
            kind,
            parent: None,
            before: String::new(),
            nodes: Vec::new(),
            after: "\n".to_owned(),
            iterators: Vec::new(),
        });
        NodeId(self.nodes.len() - 1)
    }

    /// A new node, at the end of `container`.
    pub fn create_in(&mut self, container: NodeId, kind: NodeKind) -> NodeId {
        let node = self.create(kind);
        self.append(container, node);
        node
    }

    /// `append()`.
    pub fn append(&mut self, container: NodeId, node: NodeId) {
        self.remove(node);
        self[node].parent = Some(container);
        self[container].nodes.push(node);
    }

    /// Copies the content of another tree to the end of `container`.
    pub fn graft(&mut self, container: NodeId, other: &Self) {
        for &node in &other[Self::ROOT].nodes {
            self.graft_node(container, other, node);
        }
    }

    fn graft_node(&mut self, container: NodeId, other: &Self, node: NodeId) {
        let source = &other[node];
        let copy = self.create_in(container, source.kind.clone());
        self[copy].before.clone_from(&source.before);
        self[copy].after.clone_from(&source.after);
        for &child in &source.nodes {
            self.graft_node(copy, other, child);
        }
    }

    /// `insertBefore()`.
    pub fn insert_before(&mut self, container: NodeId, existing: NodeId, node: NodeId) {
        self.remove(node);
        let index = self.index_of(container, existing).unwrap_or_default();
        self[container].nodes.insert(index, node);
        self[node].parent = Some(container);
        for next in &mut self[container].iterators {
            // the iterator is at `next - 1`
            if index < *next {
                *next += 1;
            }
        }
    }

    /// `remove()`.
    pub fn remove(&mut self, node: NodeId) {
        let Some(parent) = self[node].parent else {
            return;
        };
        let Some(index) = self.index_of(parent, node) else {
            return;
        };
        self[parent].nodes.remove(index);
        self[node].parent = None;
        for next in &mut self[parent].iterators {
            if *next > index {
                *next -= 1;
            }
        }
    }

    /// `indexOf()`.
    #[must_use]
    pub fn index_of(&self, container: NodeId, node: NodeId) -> Option<usize> {
        self[container]
            .nodes
            .iter()
            .position(|child| *child == node)
    }

    /// `next()`.
    #[must_use]
    pub fn next(&self, node: NodeId) -> Option<NodeId> {
        let parent = self[node].parent?;
        let index = self.index_of(parent, node)?;
        self[parent].nodes.get(index + 1).copied()
    }

    /// `replaceWith()`.
    pub fn replace_with(&mut self, node: NodeId, replacement: NodeId) {
        if let Some(parent) = self[node].parent {
            self.insert_before(parent, node, replacement);
            self.remove(node);
        }
    }

    /// `clone $node`: a deep copy, without a parent.
    pub fn clone_node(&mut self, node: NodeId) -> NodeId {
        let source = self[node].clone();
        let copy = self.create(source.kind);
        self[copy].before = source.before;
        self[copy].after = source.after;
        for child in source.nodes {
            let child = self.clone_node(child);
            self[child].parent = Some(copy);
            self[copy].nodes.push(child);
        }
        copy
    }

    /// `each()`: keeps postcss' iteration contract: removing or inserting a
    /// node while it runs shifts the running index.
    pub fn each(&mut self, container: NodeId, callback: Callback<'_>) -> bool {
        let iterator = self[container].iterators.len();
        self[container].iterators.push(0);
        let mut completed = true;
        loop {
            let index = self[container].iterators[iterator];
            let Some(&child) = self[container].nodes.get(index) else {
                break;
            };
            self[container].iterators[iterator] = index + 1;
            if !callback(self, child) {
                completed = false;
                break;
            }
        }
        self[container].iterators.truncate(iterator);
        completed
    }

    /// `walk()`.
    pub fn walk(&mut self, container: NodeId, callback: Callback<'_>) -> bool {
        self.each(container, &mut |root, child| {
            callback(root, child)
                && (!root[child].kind.is_container() || root.walk(child, callback))
        })
    }

    /// `walkRules()`.
    pub fn walk_rules(&mut self, callback: &mut dyn FnMut(&mut Self, NodeId)) {
        self.walk(Self::ROOT, &mut |root, node| {
            if root[node].kind.is_rule() {
                callback(root, node);
            }
            true
        });
    }

    /// `Rule::declarations()`.
    #[must_use]
    pub fn declarations(&self, rule: NodeId) -> Vec<NodeId> {
        self[rule]
            .nodes
            .iter()
            .copied()
            .filter(|node| !self[*node].kind.is_container())
            .collect()
    }

    /// `toString()` of the tree.
    #[must_use]
    #[expect(
        clippy::inherent_to_string,
        reason = "upstream's method, next to toCompactString()"
    )]
    pub fn to_string(&self) -> String {
        let mut css = String::new();
        self.write(Self::ROOT, &mut css);
        css
    }

    /// `toString()` of a node.
    pub(crate) fn write(&self, node: NodeId, css: &mut String) {
        let node = &self[node];
        match &node.kind {
            NodeKind::Root => {}
            NodeKind::Rule { selector } => {
                css.push_str(selector);
                css.push_str(" {");
            }
            NodeKind::AtRule {
                name,
                params,
                after_name,
            } => {
                css.push('@');
                css.push_str(name);
                if !params.is_empty() {
                    css.push_str(after_name);
                    css.push_str(params);
                }
                css.push_str(" {");
            }
            NodeKind::Declaration {
                property,
                value,
                important,
            } => {
                css.push_str(property);
                css.push_str(": ");
                css.push_str(value);
                css.push_str(if *important { " !important;" } else { ";" });
                return;
            }
        }
        for &child in &node.nodes {
            css.push_str(&self[child].before);
            self.write(child, css);
        }
        if node.kind != NodeKind::Root {
            css.push_str(&node.after);
            css.push('}');
        }
    }

    /// `toCompactString()`: the same CSS without the whitespace that only
    /// serves readability.
    #[must_use]
    pub fn to_compact_string(&self) -> String {
        let mut css = String::new();
        self.write_compact(Self::ROOT, &mut css);
        css
    }

    fn write_compact(&self, node: NodeId, css: &mut String) {
        let node = &self[node];
        match &node.kind {
            NodeKind::Root => {}
            NodeKind::Rule { selector } => {
                css.push_str(&selectors(selector).join(","));
                css.push('{');
            }
            NodeKind::AtRule { name, params, .. } => {
                css.push('@');
                css.push_str(name);
                if !params.is_empty() {
                    css.push(' ');
                    css.push_str(params);
                }
                css.push('{');
            }
            NodeKind::Declaration {
                property,
                value,
                important,
            } => {
                css.push_str(property);
                css.push(':');
                css.push_str(value);
                if *important {
                    css.push_str("!important");
                }
                return;
            }
        }
        let mut after_declaration = false;
        for &child in &node.nodes {
            if after_declaration {
                css.push(';');
            }
            self.write_compact(child, css);
            after_declaration = !self[child].kind.is_container();
        }
        if node.kind != NodeKind::Root {
            css.push('}');
        }
    }
}

/// `Rule::selectors()`: port of postcss' `list.comma()`, which splits on
/// commas outside of parentheses and quotes.
#[must_use]
pub fn selectors(selector: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0_usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in selector.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            _ if quote.is_some() => {
                if quote == Some(c) {
                    quote = None;
                }
            }
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(trim(&selector[start..index]));
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(trim(&selector[start..]));
    parts.retain(|part| !part.is_empty());
    parts
}
