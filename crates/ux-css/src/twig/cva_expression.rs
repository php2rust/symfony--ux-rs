//! Port of `Symfony\UX\Css\Twig\CvaExpression` (internal): a `cva()` call
//! resolved when the template compiled, with the classes of every
//! combination of its variants when they are few enough.
//!
//! It stays a function call for Twig, so that the sandbox checks `cva()`.
//! Its function is `css_runtime::compiled_cva_function`.
//!
//! Upstream: symfony/ux-css src/Twig/CvaExpression.php

#[expect(clippy::disallowed_types, reason = "twig shares its callables (Rc)")]
use std::rc::Rc;

use php_value::{PhpArray, Value};
use twig::node::expression::{constant, function};
use twig::util::callable_arguments::Parameter;
use twig::{Attr, Node, NodeClass};

use crate::php;
use crate::twig::constant::to_attribute;
use crate::twig::css_callables;

/// `new CvaExpression($function, $config, $id, $classes, $lineno)`. The
/// template holds the classes as JSON, because the runtime reads them only
/// once.
#[must_use]
#[expect(clippy::disallowed_types, reason = "twig shares its callables (Rc)")]
pub fn new(config: PhpArray, id: &str, classes: PhpArray, line: i64) -> Node {
    let config = to_attribute(&Value::Array(config));
    let classes = php::json_encode_unescaped(&Value::Array(classes));
    let callable = css_callables::cva(
        "compiled_cva_function",
        ["config", "id", "classes"]
            .map(Parameter::required)
            .to_vec(),
    );
    let arguments = Node::list(
        vec![
            constant(config, line),
            constant(id, line),
            constant(Attr::from(classes.as_str()), line),
        ],
        line,
    );
    function(
        NodeClass::FunctionExpression,
        Rc::new(callable),
        arguments,
        line,
    )
}
