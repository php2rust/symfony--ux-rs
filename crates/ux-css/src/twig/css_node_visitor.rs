//! Port of `Symfony\UX\Css\Twig\CssNodeVisitor` (internal).
//!
//! It replaces each `css()` call by its classes, and reads each `cva()`
//! config, when the template compiles, and hands every style hash it
//! resolves to a collector.
//!
//! A constant value, a ternary whose branches are constants or hashes of
//! constants, a variable set once to a constant before the call in the same
//! body, and a nested hash of those are resolved; the rest of the hash is
//! left to `CssRuntime`.
//!
//! Upstream: symfony/ux-css src/Twig/CssNodeVisitor.php

#![expect(
    clippy::disallowed_types,
    reason = "the extension, the scanner and the parser share the visitor, as in PHP"
)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::{fmt, slice};

use php_value::{PhpArray, Value};
use twig::node::WeakNode;
use twig::node::expression::{array, constant};
use twig::node_visitor::NodeVisitor;
use twig::util::callable_arguments::extract_arguments;
use twig::{Attr, Environment, Node, NodeClass};

use crate::engine::Engine;
use crate::engine::class_name_generator::Classes;
use crate::engine::cva_recipe::CvaRecipe;
use crate::exception::Error;
use crate::twig::constant::{from_key, to_value};
use crate::twig::css_expression::{self, Part};
use crate::twig::{css_syntax_error, cva_expression};
use crate::validation::StyleValidator;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\Twig\\CssNodeVisitor";

const PRECOMPUTED_COMBINATIONS: usize = 256;
const UNKNOWN_CVA_CONFIG: &str = "The cva() config must be known when the template compiles: write it as a hash of constants, or of variables set once to a constant before the call.";
const CVA_ARGUMENTS: [&str; 4] = ["base", "variants", "compoundVariants", "defaultVariants"];
const CVA_AT_MOST_FOUR: &str =
    "cva() takes at most four arguments: base, variants, compoundVariants, defaultVariants.";
const CVA_NAMED_ARGUMENTS: &str =
    "cva() takes named arguments, like cva(base: {...}, variants: {...}).";

/// A `\Closure(): T` that gives a shared service.
pub type ServiceClosure<T> = Box<dyn Fn() -> Result<Arc<T>, Error> + Send + Sync>;

/// Receives every style hash resolved while templates compile.
pub type Collector = Box<dyn FnMut(&PhpArray) + Send>;

struct Shared {
    engine: ServiceClosure<Engine>,
    validator: ServiceClosure<StyleValidator>,
    collector: Mutex<Option<Collector>>,
}

/// `CssNodeVisitor`; a clone is the same PHP object.
#[derive(Clone)]
pub struct CssNodeVisitor(Arc<Shared>);

impl fmt::Debug for CssNodeVisitor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CssNodeVisitor").finish_non_exhaustive()
    }
}

#[expect(clippy::unwrap_used, reason = "a collector does not panic")]
impl CssNodeVisitor {
    /// `new CssNodeVisitor($engine, $validator)`.
    #[must_use]
    pub fn new(engine: ServiceClosure<Engine>, validator: ServiceClosure<StyleValidator>) -> Self {
        Self(Arc::new(Shared {
            engine,
            validator,
            collector: Mutex::new(None),
        }))
    }

    /// `collectInto()`.
    ///
    /// # Panics
    ///
    /// When a collector panicked.
    pub fn collect_into(&self, collector: Option<Collector>) {
        *self.0.collector.lock().unwrap() = collector;
    }

    /// The visitor of one parser.
    #[must_use]
    pub fn traversal(&self) -> Traversal {
        Traversal {
            visitor: self.clone(),
            ancestors: Vec::new(),
            assignments: HashMap::new(),
            constants: HashMap::new(),
        }
    }

    /// `classes()`.
    fn classes(&self, styles: &PhpArray) -> Result<Classes, Error> {
        self.collect(styles);
        (self.0.engine)()?.classes(styles)
    }

    /// `collect()`.
    fn collect(&self, styles: &PhpArray) {
        let mut collector = self.0.collector.lock().unwrap();
        if let Some(collector) = collector.as_mut() {
            collector(styles);
        }
    }

    fn validator(&self) -> Result<Arc<StyleValidator>, Error> {
        (self.0.validator)()
    }
}

/// The constants set once in a body, by variable name.
type Constants = HashMap<Vec<u8>, Value>;

/// Why a call is not resolved.
enum Refusal {
    /// An exception of the package, for a `CssSyntaxError`.
    Style(Error),
    /// An error of Twig.
    Twig(twig::Error),
}

impl From<Error> for Refusal {
    fn from(error: Error) -> Self {
        Self::Style(error)
    }
}

impl From<twig::Error> for Refusal {
    fn from(error: twig::Error) -> Self {
        Self::Twig(error)
    }
}

/// The test and both branches of a ternary, constants or hashes of
/// constants.
struct Branches {
    test: Node,
    left: Value,
    right: Value,
}

/// A hash, by what is known of each of its values.
struct Split {
    constants: PhpArray,
    /// The ternaries, each under the path of its key.
    ternaries: Vec<(Vec<php_value::Key>, Branches)>,
    /// The values left to the runtime.
    dynamic: Node,
}

/// The state of a [`CssNodeVisitor`] while it visits the nodes of a parser.
pub struct Traversal {
    visitor: CssNodeVisitor,
    /// `$ancestors`: the nodes the traversal is in, outermost first.
    ancestors: Vec<Node>,
    /// `$assignments`: how many times each variable is assigned, by
    /// template.
    assignments: HashMap<usize, (WeakNode, HashMap<Vec<u8>, usize>)>,
    /// `$constants`: the constants set once in each body, by body.
    constants: HashMap<usize, (WeakNode, Constants)>,
}

impl fmt::Debug for Traversal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Traversal")
            .field("ancestors", &self.ancestors.len())
            .finish_non_exhaustive()
    }
}

impl NodeVisitor for Traversal {
    fn enter_node(&mut self, node: Node, _env: &Environment) -> Result<Node, twig::Error> {
        // a traversal stopped by an error leaves its nodes behind
        if node.is(NodeClass::ModuleNode)
            && let Some(parent) = self.ancestors.last()
            && !parent.child_nodes().iter().any(|child| child.ptr_eq(&node))
        {
            self.ancestors.clear();
        }
        if node.is(NodeClass::SetNode) {
            self.record_constant(&node)?;
        }
        self.ancestors.push(node.clone());
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _env: &Environment) -> Result<Option<Node>, twig::Error> {
        self.ancestors.pop();
        if !node.is(NodeClass::FunctionExpression) {
            return Ok(Some(node));
        }
        let resolved = match node.attr_bytes("name").as_deref() {
            Some(b"css") => self.resolve(&node),
            Some(b"cva") => self.resolve_cva(&node),
            _ => return Ok(Some(node)),
        };
        match resolved {
            Ok(resolved) => Ok(Some(resolved)),
            Err(Refusal::Style(error)) => Err(css_syntax_error::new(&error, &node)),
            Err(Refusal::Twig(error)) => Err(error),
        }
    }

    fn priority(&self) -> i64 {
        -10
    }
}

impl Traversal {
    /// `resolve()`.
    fn resolve(&self, node: &Node) -> Result<Node, Refusal> {
        let arguments = node.get_node("arguments")?.child_nodes();
        if arguments.len() > 1 {
            return Err(
                Error::InvalidStyle("css() takes a single hash of styles.".to_owned()).into(),
            );
        }
        let Some(hash) = arguments.first() else {
            return Ok(node.clone());
        };
        let line = node.line();
        let is_printed = self
            .ancestors
            .last()
            .is_some_and(|parent| parent.is(NodeClass::PrintNode));
        if let Some(Value::Array(constant)) = self.visible_constant(hash)
            && is_hash(&constant)
        {
            self.visitor.validator()?.validate(&constant)?;
            let classes = Part::Constant(self.visitor.classes(&constant)?);
            return Ok(css_expression::new(vec![classes], None, line, is_printed));
        }
        if let Some(branches) = constant_branches(hash)? {
            let part = self.ternary_of_hashes(branches)?;
            return Ok(part.map_or_else(
                || node.clone(),
                |part| css_expression::new(vec![part], None, line, is_printed),
            ));
        }
        if !hash.is(NodeClass::ArrayExpression) || hash.is_sequence() {
            return Ok(node.clone());
        }

        let mut ternaries = Vec::new();
        let Some((constants, dynamic)) = self.split(hash, &[], &mut ternaries)? else {
            return Ok(node.clone());
        };
        let split = Split {
            constants,
            ternaries,
            dynamic,
        };
        self.validate(&split)?;

        let mut parts = Vec::new();
        if !split.constants.is_empty() {
            parts.push(Part::Constant(self.visitor.classes(&split.constants)?));
        }
        for (path, Branches { test, left, right }) in split.ternaries {
            parts.push(Part::Ternary {
                test,
                left: self.visitor.classes(&nest(&path, left))?,
                right: self.visitor.classes(&nest(&path, right))?,
            });
        }
        let dynamic = (split.dynamic.count() > 0).then_some(split.dynamic);
        Ok(css_expression::new(parts, dynamic, line, is_printed))
    }

    /// `resolveTernaryOfHashes()`.
    fn ternary_of_hashes(&self, branches: Branches) -> Result<Option<Part>, Error> {
        let Branches { test, left, right } = branches;
        let (Value::Array(left), Value::Array(right)) = (left, right) else {
            return Ok(None);
        };
        if !is_hash(&left) || !is_hash(&right) {
            return Ok(None);
        }
        let validator = self.visitor.validator()?;
        validator.validate(&left)?;
        validator.validate(&right)?;
        Ok(Some(Part::Ternary {
            test,
            left: self.visitor.classes(&left)?,
            right: self.visitor.classes(&right)?,
        }))
    }

    /// `split()`: `None` when a key is not a constant, which leaves the
    /// whole hash to the runtime.
    fn split(
        &self,
        hash: &Node,
        path: &[php_value::Key],
        ternaries: &mut Vec<(Vec<php_value::Key>, Branches)>,
    ) -> Result<Option<(PhpArray, Node)>, Refusal> {
        let mut constants = PhpArray::new();
        let dynamic = array(Vec::new(), hash.line());
        for (key_node, value) in hash.key_value_pairs() {
            let Some(key) = constant_key(&key_node).filter(|_| !value.is(NodeClass::SpreadUnary))
            else {
                return Ok(None);
            };
            let key_path = [path, slice::from_ref(&key)].concat();
            let add_dynamic = |value: Node| {
                let key = to_key_attribute(&key);
                dynamic.add_element(value, Some(constant(key, key_node.line())));
            };
            if value.is(NodeClass::ArrayExpression) && !value.is_sequence() {
                let Some((nested, nested_dynamic)) = self.split(&value, &key_path, ternaries)?
                else {
                    return Ok(None);
                };
                if !nested.is_empty() {
                    constants.insert(key.clone(), Value::Array(nested));
                }
                if nested_dynamic.count() > 0 {
                    add_dynamic(nested_dynamic);
                }
            } else if is_constant(&value) {
                constants.insert(key, constant_value(&value)?);
            } else if let Some(constant) = self.visible_constant(&value) {
                constants.insert(key, constant);
            } else if let Some(branches) = constant_branches(&value)? {
                ternaries.push((key_path, branches));
            } else {
                add_dynamic(value);
            }
        }
        Ok(Some((constants, dynamic)))
    }

    /// `validate()`.
    fn validate(&self, split: &Split) -> Result<(), Error> {
        let validator = self.visitor.validator()?;
        validator.validate(&split.constants)?;
        for (path, branches) in &split.ternaries {
            validator.validate(&nest(path, branches.left.clone()))?;
            validator.validate(&nest(path, branches.right.clone()))?;
        }
        validator.validate(&keys(&split.dynamic))
    }

    /// `resolveCva()`.
    fn resolve_cva(&self, node: &Node) -> Result<Node, Refusal> {
        let Some(Attr::Callable(callable)) = node.attr("twig_callable") else {
            return Ok(node.clone());
        };
        let parameters = callable
            .rust_callable()
            .map_or(&[][..], |function| function.parameters.as_slice());
        let arguments =
            extract_arguments(node, &callable, parameters, &node.get_node("arguments")?)?;
        if arguments.len() > CVA_ARGUMENTS.len() {
            return Err(Error::InvalidStyle(CVA_AT_MOST_FOUR.to_owned()).into());
        }
        if let Some(first) = arguments.first()
            && first.is(NodeClass::ArrayExpression)
        {
            let is_argument_name = |(key, _): (Node, Node)| {
                key.is(NodeClass::ConstantExpression)
                    && matches!(key.attr("value"), Some(Attr::Str(name))
                        if CVA_ARGUMENTS.iter().any(|argument| argument.as_bytes() == name))
            };
            if first.key_value_pairs().into_iter().any(is_argument_name) {
                return Err(Error::InvalidStyle(CVA_NAMED_ARGUMENTS.to_owned()).into());
            }
        }

        let mut config = PhpArray::new();
        for (argument, name) in arguments.iter().zip(CVA_ARGUMENTS) {
            let value = self.config_value(argument)?;
            if !value.as_array().is_some_and(PhpArray::is_empty) {
                config.insert(name, value);
            }
        }

        let recipe = CvaRecipe::from_config(&config)?;
        let validator = self.visitor.validator()?;
        for styles in recipe.styles() {
            validator.validate(styles)?;
            self.visitor.collect(styles);
        }

        let engine = (self.visitor.0.engine)()?;
        let generator = engine.class_name_generator()?;
        let mut table = PhpArray::new();
        for props in recipe
            .combinations(PRECOMPUTED_COMBINATIONS)?
            .unwrap_or_default()
        {
            let classes = generator.classes(&recipe.resolve(&props, generator)?)?;
            let classes: PhpArray = classes
                .into_iter()
                .map(|(class, key)| (php_value::Key::from(class), Value::from(key)))
                .collect();
            table.insert(recipe.key(&props)?, Value::Array(classes));
        }
        Ok(cva_expression::new(config, recipe.id(), table, node.line()))
    }

    /// `configValue()`.
    fn config_value(&self, node: &Node) -> Result<Value, Error> {
        let unknown = || Error::InvalidStyle(UNKNOWN_CVA_CONFIG.to_owned());
        if node.is(NodeClass::ArrayExpression) {
            let mut value = PhpArray::new();
            for (key, item) in node.key_value_pairs() {
                let key = constant_key(&key).filter(|_| !item.is(NodeClass::SpreadUnary));
                value.insert(key.ok_or_else(unknown)?, self.config_value(&item)?);
            }
            return Ok(Value::Array(value));
        }
        if is_constant(node) {
            return constant_value(node);
        }
        self.constant_of(node).ok_or_else(unknown)
    }

    /// `visibleConstant()`: a constant that is not null.
    fn visible_constant(&self, node: &Node) -> Option<Value> {
        self.constant_of(node).filter(|value| !value.is_null())
    }

    /// The constant a variable is set to, which the call being resolved can
    /// see (`constantsInScope()`).
    fn constant_of(&self, node: &Node) -> Option<Value> {
        if !node.is(NodeClass::ContextVariable) {
            return None;
        }
        let scope = scope_of(&self.ancestors, true)?;
        let (_, constants) = self.constants.get(&scope.id())?;
        constants.get(&node.attr_bytes("name")?).cloned()
    }

    /// `recordConstant()`.
    fn record_constant(&mut self, set: &Node) -> Result<(), twig::Error> {
        let names = set.get_node("names")?;
        let values = set.get_node("values")?;
        if set.attr_true("capture") || (names.is(NodeClass::Nodes) && names.count() != 1) {
            return Ok(());
        }
        let first = |node: Node| {
            if node.is(NodeClass::Nodes) {
                node.get_node(0i64)
            } else {
                Ok(node)
            }
        };
        let (target, value) = (first(names)?, first(values)?);
        if !target.is(NodeClass::AssignContextVariable) || !is_resolvable(&value) {
            return Ok(());
        }
        let name = target.attr_bytes("name").unwrap_or_default();
        if name == b"loop" || name.starts_with(b"_") {
            return Ok(());
        }
        let module = self
            .ancestors
            .iter()
            .rfind(|ancestor| ancestor.is(NodeClass::ModuleNode));
        let (Some(module), Some(scope)) = (module, scope_of(&self.ancestors, false)) else {
            return Ok(());
        };
        // walking the module for its assignments is only worth it once a
        // template has a set
        let (_, assignments) = self.assignments.entry(module.id()).or_insert_with(|| {
            let mut counts = HashMap::new();
            count_assignments(module, &mut counts);
            (module.downgrade(), counts)
        });
        if assignments.get(&name) != Some(&1) {
            return Ok(());
        }
        // a value that cannot be resolved leaves the variable to the runtime
        if let Ok(value) = resolved_value(&value) {
            let (_, constants) = self
                .constants
                .entry(scope.id())
                .or_insert_with(|| (scope.downgrade(), Constants::new()));
            constants.insert(name, value);
        }
        Ok(())
    }
}

/// `scopeOf()`: the body of the template, block or macro the ancestors lead
/// to, or `None` when a node that may not run in order, like an `if` or a
/// `for`, stands in between and `through_any_node` is false.
fn scope_of(ancestors: &[Node], through_any_node: bool) -> Option<&Node> {
    for ancestor in ancestors.iter().rev() {
        match ancestor.class() {
            NodeClass::BodyNode | NodeClass::BlockNode => return Some(ancestor),
            NodeClass::WithNode => return None,
            NodeClass::Nodes | NodeClass::Node => {}
            _ if through_any_node => {}
            _ => return None,
        }
    }
    None
}

/// `countAssignments()`.
fn count_assignments(node: &Node, counts: &mut HashMap<Vec<u8>, usize>) {
    for child in node.child_nodes() {
        if child.is(NodeClass::AssignContextVariable) {
            *(counts.entry(child.attr_bytes("name").unwrap_or_default())).or_default() += 1;
        }
        count_assignments(&child, counts);
    }
}

/// `constantBranches()`.
fn constant_branches(node: &Node) -> Result<Option<Branches>, Refusal> {
    let [test, left, right] = match node.class() {
        NodeClass::ConditionalTernary => ["test", "left", "right"],
        NodeClass::ConditionalExpression => ["expr1", "expr2", "expr3"],
        _ => return Ok(None),
    };
    let (test, left, right) = (
        node.get_node(test)?,
        node.get_node(left)?,
        node.get_node(right)?,
    );
    if !test.is_expression() || !is_resolvable(&left) || !is_resolvable(&right) {
        return Ok(None);
    }
    Ok(Some(Branches {
        test,
        left: resolved_value(&left)?,
        right: resolved_value(&right)?,
    }))
}

/// `isResolvable()`.
fn is_resolvable(node: &Node) -> bool {
    is_constant(node) || is_constant_hash(node)
}

/// `resolvedValue()`.
fn resolved_value(node: &Node) -> Result<Value, Error> {
    if !is_constant_hash(node) {
        return constant_value(node);
    }
    let mut hash = PhpArray::new();
    for (key, value) in node.key_value_pairs() {
        if let Some(key) = constant_key(&key) {
            hash.insert(key, resolved_value(&value)?);
        }
    }
    Ok(Value::Array(hash))
}

/// `isConstantHash()`.
fn is_constant_hash(node: &Node) -> bool {
    node.is(NodeClass::ArrayExpression)
        && !node.is_sequence()
        && node
            .key_value_pairs()
            .iter()
            .all(|(key, value)| key.is(NodeClass::ConstantExpression) && is_resolvable(value))
}

/// `isHash()` of an array.
fn is_hash(value: &PhpArray) -> bool {
    value.is_empty() || !value.is_list()
}

/// `isConstant()`.
fn is_constant(node: &Node) -> bool {
    let operand = node
        .is(NodeClass::NegUnary)
        .then(|| node.node("node"))
        .flatten();
    let node = operand.as_ref().unwrap_or(node);
    node.is(NodeClass::ConstantExpression)
        || (node.is(NodeClass::ArrayExpression)
            && node.is_sequence()
            && (node.key_value_pairs().iter()).all(|(_, value)| is_constant(value)))
}

/// `constant()`.
fn constant_value(node: &Node) -> Result<Value, Error> {
    if node.is(NodeClass::NegUnary)
        && let Some(operand) = node.node("node")
    {
        return match constant_value(&operand)? {
            Value::Int(value) => Ok(value.checked_neg().map_or_else(
                // PHP gives a float for -PHP_INT_MIN
                || Value::Float(9_223_372_036_854_775_808.0),
                Value::Int,
            )),
            Value::Float(value) => Ok(Value::Float(-value)),
            _ => Err(Error::InvalidStyle(
                "Only a number can be negated. Write a negative token as a string, like \"-md\"."
                    .to_owned(),
            )),
        };
    }
    if node.is(NodeClass::ArrayExpression) {
        let values = node.key_value_pairs().into_iter();
        let values: Result<Vec<_>, _> = values.map(|(_, value)| constant_value(&value)).collect();
        return Ok(Value::Array(PhpArray::list(values?)));
    }
    let value = node.attr("value").as_ref().and_then(to_value);
    Ok(value.unwrap_or_default())
}

/// The array key that a constant is, as PHP converts it.
fn constant_key(node: &Node) -> Option<php_value::Key> {
    if !node.is(NodeClass::ConstantExpression) {
        return None;
    }
    php_value::Key::from_value(&to_value(&node.attr("value")?)?)
}

fn to_key_attribute(key: &php_value::Key) -> Attr {
    match from_key(key) {
        twig::Key::Int(key) => Attr::Int(key),
        twig::Key::Str(key) => Attr::Str(key),
    }
}

/// `keys()`: the keys of a hash, with null for its values: only the keys
/// are known when the template compiles.
fn keys(hash: &Node) -> PhpArray {
    let mut keys = PhpArray::new();
    for (key, value) in hash.key_value_pairs() {
        let Some(key) = constant_key(&key) else {
            continue;
        };
        let is_hash = value.is(NodeClass::ArrayExpression) && !value.is_sequence();
        let value = if is_hash {
            Value::Array(self::keys(&value))
        } else {
            Value::Null
        };
        keys.insert(key, value);
    }
    keys
}

/// `nest()`.
fn nest(path: &[php_value::Key], value: Value) -> PhpArray {
    let nested = path.iter().rev().fold(value, |value, key| {
        let mut array = PhpArray::new();
        array.insert(key.clone(), value);
        Value::Array(array)
    });
    match nested {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}
