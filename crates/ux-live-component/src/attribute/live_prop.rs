//! Port of `Symfony\UX\LiveComponent\Attribute\LiveProp`: marks a
//! property as a live prop, with how it is written, hydrated and mapped
//! to the URL.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ux-live-component src/Attribute/LiveProp.php

use php_value::value::{debug_class_name, new_object};
use php_value::{PhpArray, PhpObject, Thrown, Value};

use crate::metadata::url_mapping::UrlMapping;

/// `bool|array $writable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Writable {
    /// `true` or `false`.
    Bool(bool),
    /// The writable paths; [`LiveProp::IDENTITY`] for the prop itself.
    Paths(Vec<String>),
}

impl Default for Writable {
    fn default() -> Self {
        Self::Bool(false)
    }
}

/// The arguments of `new LiveProp(...)`, with upstream's defaults.
/// `url: true` is `Some(UrlMapping::default())`.
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the PHP constructor's arguments"
)]
pub struct LivePropArgs {
    /// `$writable`.
    pub writable: Writable,
    /// `$hydrateWith`.
    pub hydrate_with: Option<String>,
    /// `$dehydrateWith`.
    pub dehydrate_with: Option<String>,
    /// `$useSerializerForHydration`.
    pub use_serializer_for_hydration: bool,
    /// `$serializationContext`.
    pub serialization_context: PhpArray,
    /// `$fieldName`.
    pub field_name: Option<String>,
    /// `$format`.
    pub format: Option<String>,
    /// `$updateFromParent`.
    pub update_from_parent: bool,
    /// `string|array|null $onUpdated`.
    pub on_updated: Value,
    /// `bool|UrlMapping $url`: `None` for `false`.
    pub url: Option<UrlMapping>,
    /// `$modifier`.
    pub modifier: Option<String>,
}

/// `#[LiveProp(...)]`.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveProp {
    args: LivePropArgs,
}

impl Default for LiveProp {
    /// `new LiveProp()`.
    fn default() -> Self {
        Self {
            args: LivePropArgs::default(),
        }
    }
}

impl LiveProp {
    /// `LiveProp::IDENTITY`.
    pub const IDENTITY: &'static str = "@identity";

    /// `new LiveProp(...)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when `useSerializerForHydration` is set
    /// with `hydrateWith` or `dehydrateWith`.
    pub fn new(args: LivePropArgs) -> Result<Self, Thrown> {
        Self { args }.validated()
    }

    /// `isIdentityWritable()`.
    #[must_use]
    pub fn is_identity_writable(&self) -> bool {
        match &self.args.writable {
            Writable::Bool(writable) => *writable,
            Writable::Paths(paths) => paths.iter().any(|path| path == Self::IDENTITY),
        }
    }

    /// `withWritable($writable)`.
    #[must_use]
    pub fn with_writable(&self, writable: Writable) -> Self {
        let mut clone = self.clone();
        clone.args.writable = writable;
        clone
    }

    /// `writablePaths()`: the paths other than [`LiveProp::IDENTITY`].
    #[must_use]
    pub fn writable_paths(&self) -> Vec<String> {
        match &self.args.writable {
            Writable::Bool(_) => Vec::new(),
            Writable::Paths(paths) => paths
                .iter()
                .filter(|path| *path != Self::IDENTITY)
                .cloned()
                .collect(),
        }
    }

    /// `hydrateMethod()`.
    #[must_use]
    pub fn hydrate_method(&self) -> Option<&str> {
        method_name(self.args.hydrate_with.as_deref())
    }

    /// `withHydrateWith($hydrateWith)`.
    ///
    /// # Errors
    ///
    /// As [`LiveProp::new`].
    pub fn with_hydrate_with(&self, hydrate_with: Option<&str>) -> Result<Self, Thrown> {
        let mut clone = self.clone();
        clone.args.hydrate_with = hydrate_with.map(str::to_owned);
        clone.validated()
    }

    /// `dehydrateMethod()`.
    #[must_use]
    pub fn dehydrate_method(&self) -> Option<&str> {
        method_name(self.args.dehydrate_with.as_deref())
    }

    /// `withDehydrateWith($dehydrateWith)`.
    ///
    /// # Errors
    ///
    /// As [`LiveProp::new`].
    pub fn with_dehydrate_with(&self, dehydrate_with: Option<&str>) -> Result<Self, Thrown> {
        let mut clone = self.clone();
        clone.args.dehydrate_with = dehydrate_with.map(str::to_owned);
        clone.validated()
    }

    /// `useSerializerForHydration()`.
    #[must_use]
    pub const fn use_serializer_for_hydration(&self) -> bool {
        self.args.use_serializer_for_hydration
    }

    /// `withUseSerializerForHydration($userSerializerForHydration)`.
    ///
    /// # Errors
    ///
    /// As [`LiveProp::new`].
    pub fn with_use_serializer_for_hydration(&self, use_serializer: bool) -> Result<Self, Thrown> {
        let mut clone = self.clone();
        clone.args.use_serializer_for_hydration = use_serializer;
        clone.validated()
    }

    /// `serializationContext()`.
    #[must_use]
    pub const fn serialization_context(&self) -> &PhpArray {
        &self.args.serialization_context
    }

    /// `withSerializationContext($serializationContext)`.
    ///
    /// # Errors
    ///
    /// As [`LiveProp::new`].
    pub fn with_serialization_context(&self, context: PhpArray) -> Result<Self, Thrown> {
        let mut clone = self.clone();
        clone.args.serialization_context = context;
        clone.validated()
    }

    /// `calculateFieldName($component, $fallback)`: the field name, or
    /// what `$component->method()` returns for a `method()` field name.
    ///
    /// # Errors
    ///
    /// The `Error` for an undefined method, what the method throws, or a
    /// `TypeError` when it does not return a string.
    pub fn calculate_field_name(
        &self,
        component: &dyn PhpObject,
        fallback: &str,
    ) -> Result<String, Thrown> {
        let Some(field_name) = self.args.field_name.as_deref().filter(|f| is_truthy(f)) else {
            return Ok(fallback.to_owned());
        };

        if !field_name.ends_with("()") {
            return Ok(field_name.to_owned());
        }

        let method = trim_parentheses(field_name);
        let value = component.call_method(method, &[]).unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::{method}()",
                    debug_class_name(component.class())
                ),
                0,
            ))
        })?;
        match value {
            Value::String(name) => Ok(name.to_string_lossy().into_owned()),
            other => Err(Thrown::new(
                "TypeError",
                format!(
                    "Symfony\\UX\\LiveComponent\\Attribute\\LiveProp::calculateFieldName(): Return value must be of type string, {} returned",
                    other.debug_type()
                ),
                0,
            )),
        }
    }

    /// `withFieldName($fieldName)`.
    #[must_use]
    pub fn with_field_name(&self, field_name: Option<&str>) -> Self {
        let mut clone = self.clone();
        clone.args.field_name = field_name.map(str::to_owned);
        clone
    }

    /// `format()`.
    #[must_use]
    pub fn format(&self) -> Option<&str> {
        self.args.format.as_deref()
    }

    /// `withFormat($format)`.
    #[must_use]
    pub fn with_format(&self, format: Option<&str>) -> Self {
        let mut clone = self.clone();
        clone.args.format = format.map(str::to_owned);
        clone
    }

    /// `acceptUpdatesFromParent()`.
    #[must_use]
    pub const fn accept_updates_from_parent(&self) -> bool {
        self.args.update_from_parent
    }

    /// `onUpdated()`.
    #[must_use]
    pub const fn on_updated(&self) -> &Value {
        &self.args.on_updated
    }

    /// `withOnUpdated($onUpdated)`.
    #[must_use]
    pub fn with_on_updated(&self, on_updated: Value) -> Self {
        let mut clone = self.clone();
        clone.args.on_updated = on_updated;
        clone
    }

    /// `url()`: `None` for `false`.
    #[must_use]
    pub const fn url(&self) -> Option<&UrlMapping> {
        self.args.url.as_ref()
    }

    /// `withUrl($url)`: `None` for `false`.
    #[must_use]
    pub fn with_url(&self, url: Option<UrlMapping>) -> Self {
        let mut clone = self.clone();
        clone.args.url = url;
        clone
    }

    /// `modifier()`.
    #[must_use]
    pub fn modifier(&self) -> Option<&str> {
        self.args.modifier.as_deref()
    }

    /// `validateHydrationStrategy()`.
    fn validated(self) -> Result<Self, Thrown> {
        let uses_method = [&self.args.hydrate_with, &self.args.dehydrate_with]
            .into_iter()
            .any(|method| method.as_deref().is_some_and(is_truthy));
        if self.args.use_serializer_for_hydration && uses_method {
            return Err(Thrown::new(
                "InvalidArgumentException",
                "Cannot use useSerializerForHydration with hydrateWith or dehydrateWith.",
                0,
            ));
        }
        Ok(self)
    }
}

/// `LiveProp::class`.
pub const CLASS: &str = "Symfony\\UX\\LiveComponent\\Attribute\\LiveProp";

/// A `?string` argument: `None` for `null` or a missing argument.
fn optional_string(arguments: &[Value]) -> Option<String> {
    arguments
        .first()
        .filter(|value| !value.is_null())
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

/// A nullable string as a PHP value.
fn nullable(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

/// The attribute as a PHP object (the `LiveProp` a `modifier` method
/// gets and returns): its getters, and the `with*()` methods that take a
/// string.
impl PhpObject for LiveProp {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "isIdentityWritable",
            "writablePaths",
            "hydrateMethod",
            "dehydrateMethod",
            "useSerializerForHydration",
            "serializationContext",
            "format",
            "acceptUpdatesFromParent",
            "onUpdated",
            "modifier",
            "withFieldName",
            "withFormat",
            "withHydrateWith",
            "withDehydrateWith",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let object = |prop: Self| Value::Object(new_object(prop));
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "isidentitywritable" => Value::Bool(self.is_identity_writable()),
            "writablepaths" => Value::Array(PhpArray::list(
                self.writable_paths().into_iter().map(Value::from),
            )),
            "hydratemethod" => nullable(self.hydrate_method()),
            "dehydratemethod" => nullable(self.dehydrate_method()),
            "useserializerforhydration" => Value::Bool(self.use_serializer_for_hydration()),
            "serializationcontext" => Value::Array(self.serialization_context().clone()),
            "format" => nullable(self.format()),
            "acceptupdatesfromparent" => Value::Bool(self.accept_updates_from_parent()),
            "onupdated" => self.on_updated().clone(),
            "modifier" => nullable(self.modifier()),
            "withfieldname" => object(self.with_field_name(optional_string(arguments).as_deref())),
            "withformat" => object(self.with_format(optional_string(arguments).as_deref())),
            "withhydratewith" => {
                match self.with_hydrate_with(optional_string(arguments).as_deref()) {
                    Ok(prop) => object(prop),
                    Err(e) => return Some(Err(e)),
                }
            }
            "withdehydratewith" => {
                match self.with_dehydrate_with(optional_string(arguments).as_deref()) {
                    Ok(prop) => object(prop),
                    Err(e) => return Some(Err(e)),
                }
            }
            _ => return None,
        }))
    }
}

/// `$value ? trim($value, '()') : null`.
fn method_name(value: Option<&str>) -> Option<&str> {
    value.filter(|v| is_truthy(v)).map(trim_parentheses)
}

/// `trim($value, '()')`.
fn trim_parentheses(value: &str) -> &str {
    value.trim_matches(['(', ')'])
}

/// A PHP string's truthiness: `''` and `'0'` are false.
fn is_truthy(value: &str) -> bool {
    !value.is_empty() && value != "0"
}
