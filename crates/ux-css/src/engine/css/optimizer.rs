//! Port of `Symfony\UX\Css\Engine\Css\Optimizer` (internal): the postcss
//! passes of Panda's `Stylesheet::toCss()`, in their execution order.
//!
//! Panda's `prettify` is a plain function plugin, so postcss runs it before
//! the `OnceExit` plugins (discard-duplicates, merge-rules, discard-empty):
//! a merged rule keeps the whitespace it had before.
//!
//! Upstream: symfony/ux-css src/Engine/Css/Optimizer.php

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::engine::at_rule_sorter;
use crate::engine::condition_parser::trim;
use crate::engine::css::{NodeId, NodeKind, Root, merge_rules};
use crate::php::usort;

/// `toCss()`.
#[must_use]
pub fn to_css(mut root: Root) -> String {
    optimize(&mut root);
    root.to_string()
}

/// `optimize()`.
pub fn optimize(root: &mut Root) {
    sort_media_queries(root, Root::ROOT);
    prettify(root, Root::ROOT, 0);
    if let Some(&first) = root[Root::ROOT].nodes.first() {
        root[first].before.clear();
    }
    discard_duplicates(root, Root::ROOT);
    merge_rules::process(root);
    root.each(Root::ROOT, &mut |root, node| {
        discard_empty(root, node);
        true
    });
}

/// The params of an at-rule whose name is `media` or `container`.
fn media_params(root: &Root, node: NodeId) -> Option<&str> {
    match &root[node].kind {
        NodeKind::AtRule { name, params, .. } if name == "media" || name == "container" => {
            Some(params)
        }
        _ => None,
    }
}

/// `sortMediaQueries()`.
fn sort_media_queries(root: &mut Root, container: NodeId) {
    let mut nodes = root[container].nodes.clone();
    usort(&mut nodes, |a, b| {
        match (media_params(root, *a), media_params(root, *b)) {
            (Some(a), Some(b)) => at_rule_sorter::compare(a, b),
            (Some(_), None) => Ordering::Greater,
            (None, Some(_)) => Ordering::Less,
            (None, None) => Ordering::Equal,
        }
    });
    for &node in &nodes {
        if root[node].kind.is_container() {
            sort_media_queries(root, node);
        }
    }
    root[container].nodes = nodes;
}

/// `prettify()`.
fn prettify(root: &mut Root, container: NodeId, indent: usize) {
    let is_rule = root[container].kind.is_rule();
    for (index, node) in root[container].nodes.clone().into_iter().enumerate() {
        let before = &mut root[node].before;
        if trim(before).is_empty() || before.contains('\n') {
            let blank_line = if !is_rule && index > 0 { "\n" } else { "" };
            *before = format!("\n{blank_line}{}", "  ".repeat(indent));
        }
        if root[node].kind.is_container() {
            prettify(root, node, indent + 1);
        }
    }
}

/// `discardDuplicates()`.
fn discard_duplicates(root: &mut Root, container: NodeId) {
    discard_duplicate_declarations(root, container);
    let nodes = root[container].nodes.clone();
    let mut rules_of_selector: HashMap<String, Vec<NodeId>> = HashMap::new();
    let mut rank_of_rule = HashMap::new();
    for &node in &nodes {
        if let NodeKind::Rule { selector } = &root[node].kind {
            let rules = rules_of_selector.entry(selector.clone()).or_default();
            rank_of_rule.insert(node, rules.len());
            rules.push(node);
        }
    }

    for &last in nodes.iter().rev() {
        if root[last].parent.is_none() {
            continue;
        }
        if root[last].kind.is_container() {
            discard_duplicates(root, last);
        }
        match &root[last].kind {
            NodeKind::Rule { selector } => {
                let earlier = rules_of_selector
                    .get(selector)
                    .zip(rank_of_rule.get(&last))
                    .and_then(|(rules, rank)| rules.get(..*rank))
                    .unwrap_or_default();
                dedupe_rule(root, last, earlier);
            }
            NodeKind::AtRule { name, .. } if name != "layer" => {
                dedupe_node(root, last, container);
            }
            _ => {}
        }
    }
}

/// `discardDuplicateDeclarations()`: the last one of each stays.
fn discard_duplicate_declarations(root: &mut Root, container: NodeId) {
    let mut last_of_key = HashMap::new();
    let mut duplicates = Vec::new();
    for node in root.declarations(container) {
        let key = (root[node].kind.clone(), trim(&root[node].before).to_owned());
        duplicates.extend(last_of_key.insert(key, node));
    }
    for duplicate in duplicates {
        root.remove(duplicate);
    }
}

/// `dedupeRule()`: `earlier` holds the sibling rules before `last` that
/// have its selector, in document order.
fn dedupe_rule(root: &mut Root, last: NodeId, earlier: &[NodeId]) {
    for &node in earlier.iter().rev() {
        if root[node].parent.is_none() {
            continue;
        }
        for child in root.declarations(last) {
            dedupe_node(root, child, node);
        }
        if root[node].nodes.is_empty() {
            root.remove(node);
        }
    }
}

/// `dedupeNode()`.
fn dedupe_node(root: &mut Root, last: NodeId, container: NodeId) {
    let end = root
        .index_of(container, last)
        .unwrap_or(root[container].nodes.len());
    for index in (0..end).rev() {
        if let Some(&node) = root[container].nodes.get(index)
            && equals(root, node, last)
        {
            root.remove(node);
        }
    }
}

/// `equals()`.
fn equals(root: &Root, a: NodeId, b: NodeId) -> bool {
    let (a, b) = (&root[a], &root[b]);
    let same = match (&a.kind, &b.kind) {
        (NodeKind::Declaration { .. }, NodeKind::Declaration { .. }) => {
            return a.kind == b.kind && trim(&a.before) == trim(&b.before);
        }
        (
            NodeKind::AtRule {
                name: name_a,
                params: params_a,
                ..
            },
            NodeKind::AtRule {
                name: name_b,
                params: params_b,
                ..
            },
        ) => name_a == name_b && params_a == params_b && trim(&a.before) == trim(&b.before),
        (kind_a, kind_b) => kind_a == kind_b,
    };
    same && a.nodes.len() == b.nodes.len()
        && a.nodes
            .iter()
            .zip(&b.nodes)
            .all(|(a, b)| equals(root, *a, *b))
}

/// `discardEmpty()`.
fn discard_empty(root: &mut Root, node: NodeId) {
    if root[node].kind.is_container() {
        root.each(node, &mut |root, node| {
            discard_empty(root, node);
            true
        });
    }
    let is_empty = match &root[node].kind {
        NodeKind::Declaration {
            property, value, ..
        } => value.is_empty() && !property.starts_with("--"),
        NodeKind::Rule { selector } => selector.is_empty() || root[node].nodes.is_empty(),
        _ => root[node].nodes.is_empty(),
    };
    if is_empty {
        root.remove(node);
    }
}
