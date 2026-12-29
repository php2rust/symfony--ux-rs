//! Port of `Symfony\UX\Css\Engine\Css\MergeRules` (internal): the
//! postcss-merge-rules copy inlined in Panda
//! (packages/core/src/plugins/merge-rules.ts).
//!
//! Upstream: symfony/ux-css src/Engine/Css/MergeRules.php

use crate::engine::css::root::selectors;
use crate::engine::css::{NodeId, NodeKind, Root};
use crate::preg;

/// `VENDOR_PREFIX`.
const VENDOR_PREFIX: &str = "/-(ah|apple|atsc|epub|hp|khtml|moz|ms|o|rim|ro|tc|wap|webkit|xv)-/";

/// `process()`.
pub fn process(root: &mut Root) {
    let mut cache = None;
    root.walk_rules(&mut |root, rule| cache = Some(merge(root, cache, rule)));
}

/// `merge()`: gives the rule to compare the next one with.
fn merge(root: &mut Root, cache: Option<NodeId>, rule: NodeId) -> NodeId {
    let Some(cache) = cache.filter(|cache| can_merge(root, rule, *cache)) else {
        return rule;
    };
    if cache == rule {
        return cache;
    }
    merge_parents(root, cache, rule);
    if same_declarations_and_order(root, rule, cache) {
        root[rule].kind = NodeKind::rule(format!(
            "{},{}",
            root[cache].kind.selector(),
            root[rule].kind.selector()
        ));
        root.remove(cache);
        return rule;
    }
    if root[cache].kind.selector() == root[rule].kind.selector() {
        let cached = root.declarations(cache);
        root.walk(rule, &mut |root, node| {
            if !root[node].kind.is_container() && contains(root, &cached, node) {
                root.remove(node);
            } else {
                root.append(cache, node);
            }
            true
        });
        root.remove(rule);
        return cache;
    }
    partial_merge(root, cache, rule)
}

/// `partialMerge()`.
fn partial_merge(root: &mut Root, first: NodeId, second: NodeId) -> NodeId {
    let (mut first, mut second) = (first, second);
    let mut intersection = intersect(root, first, second);
    if intersection.is_empty() {
        return second;
    }

    let next_rule = root.next(second).or_else(|| {
        let parent_sibling = root.next(root[second].parent?)?;
        root[parent_sibling].nodes.first().copied()
    });
    if let Some(next_rule) = next_rule
        && root[next_rule].kind.is_rule()
        && can_merge(root, second, next_rule)
    {
        let next_intersection = intersect(root, second, next_rule);
        if next_intersection.len() > intersection.len() {
            merge_parents(root, second, next_rule);
            first = second;
            second = next_rule;
            intersection = next_intersection;
        }
    }

    let intersection = without_conflicts_in_first(root, first, &intersection);
    let intersection = without_conflicts_in_second(root, second, &intersection);
    let Some(parent) = root[second].parent.filter(|_| !intersection.is_empty()) else {
        return second;
    };

    let receiving_block = root.create(NodeKind::rule(format!(
        "{},{}",
        root[first].kind.selector(),
        root[second].kind.selector()
    )));
    let (before, after) = (root[second].before.clone(), root[second].after.clone());
    root[receiving_block].before = before;
    root[receiving_block].after = after;
    root.insert_before(parent, second, receiving_block);

    let first_clone = root.clone_node(first);
    let second_clone = root.clone_node(second);
    for declaration in root.declarations(first_clone) {
        if contains(root, &intersection, declaration) {
            root.append(receiving_block, declaration);
        }
    }
    for declaration in root.declarations(second_clone) {
        if contains(root, &intersection, declaration) {
            root.remove(declaration);
        }
    }

    let merged = [first_clone, receiving_block, second_clone];
    if rule_length(root, &merged) >= rule_length(root, &[first, second]) {
        root.remove(receiving_block);
        return second;
    }
    root.replace_with(first, first_clone);
    root.replace_with(second, second_clone);
    for rule in merged {
        if root[rule].nodes.is_empty() {
            root.remove(rule);
        }
    }
    if root[second_clone].parent.is_none() {
        receiving_block
    } else {
        second_clone
    }
}

/// The shared declarations that no later declaration of the first rule
/// overrides in another way.
fn without_conflicts_in_first(root: &Root, first: NodeId, intersection: &[NodeId]) -> Vec<NodeId> {
    let first_declarations = root.declarations(first);
    intersection
        .iter()
        .enumerate()
        .filter(|(intersect_index, declaration)| {
            let conflicts = |later: &[NodeId]| -> Vec<NodeId> {
                later
                    .iter()
                    .copied()
                    .filter(|later| {
                        is_conflicting_property(
                            property(root, *later),
                            property(root, **declaration),
                        )
                    })
                    .collect()
            };
            let index = first_declarations
                .iter()
                .position(|candidate| equals(root, *candidate, **declaration))
                .map_or(0, |index| index + 1);
            let in_first = conflicts(&first_declarations[index..]);
            if in_first.is_empty() {
                return true;
            }
            let in_intersection = conflicts(&intersection[intersect_index + 1..]);
            in_first.len() == in_intersection.len()
                && in_first
                    .iter()
                    .zip(&in_intersection)
                    .all(|(a, b)| equals(root, *a, *b))
        })
        .map(|(_, declaration)| *declaration)
        .collect()
}

/// The shared declarations that no earlier declaration of the second rule
/// conflicts with.
fn without_conflicts_in_second(
    root: &Root,
    second: NodeId,
    intersection: &[NodeId],
) -> Vec<NodeId> {
    let mut second_declarations = root.declarations(second);
    let mut filtered = Vec::new();
    for &declaration in intersection {
        let name = property(root, declaration);
        let conflict = second_declarations
            .iter()
            .position(|candidate| is_conflicting_property(property(root, *candidate), name));
        let Some(index) =
            conflict.filter(|index| equals(root, second_declarations[*index], declaration))
        else {
            continue;
        };
        let is_kept_by_all =
            name.eq_ignore_ascii_case("direction") || name.eq_ignore_ascii_case("unicode-bidi");
        if !is_kept_by_all
            && second_declarations
                .iter()
                .any(|candidate| property(root, *candidate).eq_ignore_ascii_case("all"))
        {
            continue;
        }
        second_declarations.remove(index);
        filtered.push(declaration);
    }
    filtered
}

/// `canMerge()`.
fn can_merge(root: &Root, a: NodeId, b: NodeId) -> bool {
    if !same_parent(root, a, b) {
        return false;
    }
    if let Some(parent) = root[a].parent
        && let NodeKind::AtRule { name, .. } = &root[parent].kind
        && name.contains("keyframes")
    {
        return false;
    }
    if root[a]
        .nodes
        .iter()
        .chain(&root[b].nodes)
        .any(|node| root[*node].kind.is_container())
    {
        return false;
    }
    let selectors_a = selectors(root[a].kind.selector());
    let selectors_b = selectors(root[b].kind.selector());
    let has_vendor = selectors_a
        .iter()
        .chain(&selectors_b)
        .any(|selector| preg::is_match(VENDOR_PREFIX, selector));
    !has_vendor || same_vendor(&selectors_a, &selectors_b)
}

/// `sameVendor()`.
fn same_vendor(a: &[&str], b: &[&str]) -> bool {
    let vendors = |selectors: &[&str]| -> Vec<String> {
        selectors
            .iter()
            .map(|selector| {
                preg::captures(VENDOR_PREFIX, selector)
                    .map_or_else(String::new, |groups| groups.join(","))
            })
            .collect()
    };
    let has_ms_placeholder = |selectors: &[&str]| {
        selectors
            .iter()
            .any(|selector| preg::is_match("/-ms-input-placeholder/i", selector))
    };
    vendors(a).join(",") == vendors(b).join(",")
        && !(has_ms_placeholder(a) && has_ms_placeholder(b))
}

/// `sameParent()`.
fn same_parent(root: &Root, a: NodeId, b: NodeId) -> bool {
    let (parent_a, parent_b) = match (root[a].parent, root[b].parent) {
        (None, None) => return true,
        (Some(parent_a), Some(parent_b)) => (parent_a, parent_b),
        _ => return false,
    };
    let same = match (&root[parent_a].kind, &root[parent_b].kind) {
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
        ) => params_a == params_b && name_a.eq_ignore_ascii_case(name_b),
        (NodeKind::Rule { .. }, NodeKind::Rule { .. }) | (NodeKind::Root, NodeKind::Root) => true,
        _ => false,
    };
    same && same_parent(root, parent_a, parent_b)
}

/// `mergeParents()`.
fn merge_parents(root: &mut Root, first: NodeId, second: NodeId) {
    if let (Some(first_parent), Some(second_parent)) = (root[first].parent, root[second].parent)
        && first_parent != second_parent
    {
        root.append(first_parent, second);
    }
}

/// `sameDeclarationsAndOrder()`.
fn same_declarations_and_order(root: &Root, a: NodeId, b: NodeId) -> bool {
    let a = root.declarations(a);
    let b = root.declarations(b);
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| equals(root, *a, *b))
}

/// `Declaration::equals()`: whitespace does not count.
fn equals(root: &Root, a: NodeId, b: NodeId) -> bool {
    root[a].kind == root[b].kind
}

/// `-1 !== indexOfDeclaration()`.
fn contains(root: &Root, declarations: &[NodeId], declaration: NodeId) -> bool {
    declarations
        .iter()
        .any(|candidate| equals(root, *candidate, declaration))
}

/// `intersect()`.
fn intersect(root: &Root, a: NodeId, b: NodeId) -> Vec<NodeId> {
    let in_b = root.declarations(b);
    root.declarations(a)
        .into_iter()
        .filter(|declaration| contains(root, &in_b, *declaration))
        .collect()
}

/// `ruleLength()`: in UTF-16 code units.
fn rule_length(root: &Root, rules: &[NodeId]) -> usize {
    let mut css = String::new();
    for &rule in rules {
        if !root[rule].nodes.is_empty() {
            root.write(rule, &mut css);
        }
    }
    css.encode_utf16().count()
}

/// The property of a declaration.
fn property(root: &Root, declaration: NodeId) -> &str {
    match &root[declaration].kind {
        NodeKind::Declaration { property, .. } => property,
        _ => "",
    }
}

/// `splitProperty()`: the base, and the rest.
fn split_property(property: &str) -> (Option<&str>, Vec<&str>) {
    let mut parts = property.split('-');
    if !property.starts_with('-') {
        return (parts.next(), parts.collect());
    }
    if property.starts_with("--") {
        return (None, vec![property]);
    }
    let mut parts = parts.skip(2);
    (parts.next(), parts.collect())
}

/// `isConflictingProperty()`.
fn is_conflicting_property(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (base_a, rest_a) = split_property(a);
    let (base_b, rest_b) = split_property(b);
    let is_empty = |base: Option<&str>| base.is_none_or(str::is_empty);
    if is_empty(base_a) && is_empty(base_b) {
        return true;
    }
    if base_a != base_b && base_a != Some("place") && base_b != Some("place") {
        return false;
    }
    if rest_a.len() != rest_b.len() {
        return true;
    }
    if base_a == Some("border")
        && rest_a
            .iter()
            .chain(&rest_b)
            .any(|part| matches!(*part, "image" | "width" | "color" | "style"))
    {
        return true;
    }
    rest_a == rest_b
}
