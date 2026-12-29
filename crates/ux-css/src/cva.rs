//! Port of `Symfony\UX\Css\Cva`: a recipe of styles with variants, as the
//! `cva()` Twig function returns it.
//!
//! [`Cva::apply`] takes the variants to select, and gives the CSS classes of
//! the base styles, of the selected variants and of the matching compound
//! variants.
//!
//! Upstream: symfony/ux-css src/Cva.php

use std::collections::HashMap;
use std::sync::Mutex;

use php_value::args::Parameter;
use php_value::serialize::try_serialize;
use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use twig_html_extra::html_attr::to_thrown;

use crate::css_class_list::{Classes, CssClassList};
use crate::engine::cva_recipe::CvaRecipe;
use crate::exception::{Error, to_twig};
use crate::twig::css_runtime::CssRuntime;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\Cva";

/// `CACHED_PROPS`.
const CACHED_PROPS: usize = 1000;

/// `Cva`.
#[derive(Debug)]
pub struct Cva {
    recipe: CvaRecipe,
    classes: HashMap<String, Classes>,
    runtime: CssRuntime,
    debug: bool,
    cache: Mutex<HashMap<PhpString, Classes>>,
}

impl Cva {
    /// `new Cva($recipe, $classes, $runtime, $debug)`; `classes` are the
    /// precomputed classes, by [`CvaRecipe::key`].
    #[must_use]
    pub fn new(
        recipe: CvaRecipe,
        classes: HashMap<String, Classes>,
        runtime: CssRuntime,
        debug: bool,
    ) -> Self {
        Self {
            recipe,
            classes,
            runtime,
            debug,
            cache: Mutex::default(),
        }
    }

    /// `apply()`; in debug, a `RuntimeError` when a variant or a value is
    /// not declared.
    pub fn apply(&self, props: &PhpArray) -> Result<CssClassList, twig::Error> {
        if self.debug
            && let Some(message) = self
                .recipe
                .undeclared(props)
                .map_err(|error| to_twig(&error))?
        {
            return Err(twig::Error::runtime(message, -1, None));
        }
        let classes = self
            .cached_classes(props)
            .map_err(|error| to_twig(&error))?;
        Ok(CssClassList::new(classes))
    }

    /// `cachedClasses()`.
    #[expect(clippy::unwrap_used, reason = "no code panics while it holds the lock")]
    fn cached_classes(&self, props: &PhpArray) -> Result<Classes, Error> {
        // a value that cannot be serialized, like a closure, is for the
        // recipe to refuse
        let cache_key = try_serialize(&Value::Array(props.clone())).ok();
        if let Some(cache_key) = &cache_key
            && let Some(classes) = self.cache.lock().unwrap().get(cache_key)
        {
            return Ok(classes.clone());
        }
        let key = self.recipe.key(props)?;
        let classes = match self.classes.get(&key) {
            Some(classes) => classes.clone(),
            None => self.runtime.cva_classes(&self.recipe, props, &key)?,
        };
        if let Some(cache_key) = cache_key {
            let mut cache = self.cache.lock().unwrap();
            if cache.len() >= CACHED_PROPS {
                cache.clear();
            }
            cache.insert(cache_key, classes.clone());
        }
        Ok(classes)
    }
}

impl PhpObject for Cva {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "apply"].map(str::to_owned).to_vec()
    }

    fn method_parameters(&self, name: &str) -> Option<Vec<Parameter>> {
        name.eq_ignore_ascii_case("apply")
            .then(|| vec![Parameter::optional("props", PhpArray::new().into())])
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("apply") {
            return None;
        }
        let empty = PhpArray::new();
        let props = match arguments.first() {
            None => &empty,
            Some(Value::Array(props)) => props,
            Some(other) => {
                return Some(Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::apply(): Argument #1 ($props) must be of type array, {} given",
                        other.debug_type()
                    ),
                    0,
                )));
            }
        };
        Some(
            self.apply(props)
                .map(Value::new_object)
                .map_err(|error| to_thrown(&error)),
        )
    }
}
