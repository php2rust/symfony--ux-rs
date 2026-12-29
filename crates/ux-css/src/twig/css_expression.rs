//! Port of `Symfony\UX\Css\Twig\CssExpression` (internal): a `css()` call
//! resolved when the template compiled, with its classes, plus a runtime
//! call for the part of the hash only known when it renders.
//!
//! It stays a function call for Twig, so that the escaper asks `css()`
//! whether its classes need escaping. Its function is one of
//! `css_runtime::{class_list_function, append_function, printed_function}`.
//!
//! Upstream: symfony/ux-css src/Twig/CssExpression.php

#[expect(clippy::disallowed_types, reason = "twig shares its callables (Rc)")]
use std::rc::Rc;

use twig::node::expression::{array, conditional_ternary, constant, function};
use twig::util::callable_arguments::Parameter;
use twig::{Attr, Key, Node, NodeClass};

use crate::engine::class_name_generator::Classes;
use crate::twig::css_callables;

/// The classes of a part of the hash.
#[derive(Debug)]
pub enum Part {
    /// The classes of the constants.
    Constant(Classes),
    /// The classes of the branches of a ternary.
    Ternary {
        /// The test of the ternary.
        test: Node,
        /// The classes when the test is true.
        left: Classes,
        /// The classes when the test is false.
        right: Classes,
    },
}

impl Part {
    fn branches(&self) -> Vec<&Classes> {
        match self {
            Self::Constant(classes) => vec![classes],
            Self::Ternary { left, right, .. } => vec![left, right],
        }
    }

    /// The expression that gives `value` of the classes of this part.
    fn expression(self, line: i64, value: fn(&Classes) -> Attr) -> Node {
        match self {
            Self::Constant(classes) => constant(value(&classes), line),
            Self::Ternary { test, left, right } => conditional_ternary(
                test,
                constant(value(&left), line),
                constant(value(&right), line),
                line,
            ),
        }
    }
}

/// `new CssExpression($function, $parts, $dynamic, $lineno)`; `is_printed`
/// tells that the template prints the call (`printAsString()`), as only
/// merging attributes needs its `CssClassList`.
#[must_use]
#[expect(clippy::disallowed_types, reason = "twig shares its callables (Rc)")]
pub fn new(parts: Vec<Part>, dynamic: Option<Node>, line: i64, is_printed: bool) -> Node {
    let safe = if dynamic.is_none() && need_no_html_escaping(&parts) {
        vec![(Key::Int(0), Attr::from("html"))]
    } else {
        Vec::new()
    };
    let is_string = is_printed && dynamic.is_none() && joins_like_a_class_list(&parts);
    let value: fn(&Classes) -> Attr = if is_string {
        |classes| Attr::Str(join(classes).into_bytes())
    } else {
        class_array
    };
    let elements = parts
        .into_iter()
        .zip(0_i64..)
        .flat_map(|(part, index)| [constant(index, line), part.expression(line, value)])
        .collect();
    let mut arguments = vec![array(elements, line)];
    let mut parameters = vec![Parameter::required("parts")];
    let name = if is_string {
        "printed_function"
    } else if let Some(dynamic) = dynamic {
        arguments.push(dynamic);
        parameters.push(Parameter::required("styles"));
        "append_function"
    } else {
        "class_list_function"
    };
    let arguments = Node::list(arguments, line);
    arguments.set_attr("safe", Attr::Array(safe));
    function(
        NodeClass::FunctionExpression,
        Rc::new(css_callables::css(name, parameters)),
        arguments,
        line,
    )
}

/// `safeFor()`: the escaping strategies that would not change the classes
/// of a resolved call, for the `is_safe_callback` of `css()`.
#[must_use]
pub fn safe_for(arguments: &Node) -> Option<Vec<Vec<u8>>> {
    let Some(Attr::Array(safe)) = arguments.attr("safe") else {
        return Some(Vec::new());
    };
    safe.iter().map(|(_, name)| name.to_php_string()).collect()
}

/// `needNoHtmlEscaping()`: without the charset of the environment, only
/// printable ASCII is known to stay the same.
fn need_no_html_escaping(parts: &[Part]) -> bool {
    let is_plain = |byte: u8| {
        matches!(byte, b' '..=b'~') && !matches!(byte, b'&' | b'<' | b'>' | b'"' | b'\'')
    };
    parts
        .iter()
        .flat_map(Part::branches)
        .all(|classes| classes.keys().all(|class| class.bytes().all(is_plain)))
}

/// `joinsLikeAClassList()`: whether joining the parts with spaces gives the
/// string of their `CssClassList`, which skips empty parts and repeated
/// classes.
fn joins_like_a_class_list(parts: &[Part]) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for part in parts {
        let branches = part.branches();
        for classes in &branches {
            if classes.is_empty() || classes.keys().any(|class| seen.contains(&class.as_str())) {
                return false;
            }
        }
        seen.extend(
            branches
                .into_iter()
                .flatten()
                .map(|(class, _)| class.as_str()),
        );
    }
    true
}

fn join(classes: &Classes) -> String {
    let classes: Vec<&str> = classes.keys().map(String::as_str).collect();
    classes.join(" ")
}

fn class_array(classes: &Classes) -> Attr {
    let items = classes
        .iter()
        .map(|(class, key)| (Key::from_bytes(class.as_bytes()), Attr::from(key.as_str())));
    Attr::Array(items.collect())
}
