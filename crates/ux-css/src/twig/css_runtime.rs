//! Port of `Symfony\UX\Css\Twig\CssRuntime` (internal): the classes of the
//! style hashes only known when the template renders.
//!
//! Upstream: symfony/ux-css src/Twig/CssRuntime.php

#![expect(
    clippy::disallowed_types,
    reason = "a Cva keeps the runtime that made it, as PHP shares objects"
)]

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use std::{fmt, fs};

use php_value::json::decode_assoc;
use php_value::serialize::try_serialize;
use php_value::value::new_object;
use php_value::{Object, PhpArray, PhpString, Value};
use psr_log::LoggerInterface;

use crate::css_class_list::{Classes, CssClassList};
use crate::cva::Cva;
use crate::engine::class_name_generator::ClassNameGenerator;
use crate::engine::cva_recipe::CvaRecipe;
use crate::exception::Error;
use crate::php;
use crate::validation::StyleValidator;

/// The PHP class.
pub const CLASS: &str = "Symfony\\UX\\Css\\Twig\\CssRuntime";

/// `CACHED_HASHES`: how many style hashes keep their classes in memory
/// before the cache starts over.
const CACHED_HASHES: usize = 1000;

/// A `\Closure(): T` that gives a shared service.
pub type ServiceClosure<T> = Box<dyn Fn() -> Result<Arc<T>, Error> + Send + Sync>;

/// The classes that `classes.json` lists.
#[derive(Default)]
struct KnownClasses {
    classes: HashSet<String>,
    time: Option<SystemTime>,
}

/// What a runtime and its [`Cva`] objects share.
struct Shared {
    generator: Arc<ClassNameGenerator>,
    validator: Option<ServiceClosure<StyleValidator>>,
    classes_file: Option<PathBuf>,
    logger: Option<Arc<dyn LoggerInterface>>,
    cache: Mutex<HashMap<PhpString, Classes>>,
    known_classes: Mutex<KnownClasses>,
    compiled_cvas: Mutex<HashMap<String, Object>>,
    cva_cache: Mutex<HashMap<(String, String), Classes>>,
}

/// `CssRuntime`; a clone is the same PHP object.
#[derive(Clone)]
pub struct CssRuntime(Arc<Shared>);

impl fmt::Debug for CssRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CssRuntime")
            .field("classes_file", &self.0.classes_file)
            .finish_non_exhaustive()
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "no code panics while it holds one of the locks"
)]
impl CssRuntime {
    /// `new CssRuntime($generator, $validator, $classesFile, $logger)`: the
    /// validator checks the dynamic hashes, and `classes_file` lists the
    /// classes that have CSS, both in debug only.
    #[must_use]
    pub fn new(
        generator: Arc<ClassNameGenerator>,
        validator: Option<ServiceClosure<StyleValidator>>,
        classes_file: Option<PathBuf>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self(Arc::new(Shared {
            generator,
            validator,
            classes_file,
            logger,
            cache: Mutex::default(),
            known_classes: Mutex::default(),
            compiled_cvas: Mutex::default(),
            cva_cache: Mutex::default(),
        }))
    }

    /// `css()`.
    pub fn css(&self, styles: Option<&PhpArray>) -> Result<CssClassList, Error> {
        let classes = styles.map_or_else(|| Ok(Classes::new()), |styles| self.classes(styles))?;
        Ok(CssClassList::new(classes))
    }

    /// `append()`: `classes` are those of the part of the hash known when
    /// the template compiled, `styles` is the rest of the hash.
    pub fn append(&self, mut classes: Classes, styles: &PhpArray) -> Result<CssClassList, Error> {
        classes.extend(self.classes(styles)?);
        Ok(CssClassList::new(classes))
    }

    /// `cva()`: the config has the keys `base`, `variants`,
    /// `compoundVariants` and `defaultVariants`.
    pub fn cva(&self, config: &PhpArray) -> Result<Cva, Error> {
        let config: PhpArray = config
            .iter()
            .filter(|(_, value)| value.is_truthy())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        self.create_cva(&config, HashMap::new())
    }

    /// `compiledCva()`: one object for each id; `classes` are the
    /// precomputed classes, by [`CvaRecipe::key`].
    ///
    /// # Panics
    ///
    /// When another thread panicked while it held a lock of the runtime.
    pub fn compiled_cva(
        &self,
        config: &PhpArray,
        id: &str,
        classes: impl FnOnce() -> HashMap<String, Classes>,
    ) -> Result<Object, Error> {
        if let Some(cva) = self.0.compiled_cvas.lock().unwrap().get(id) {
            return Ok(Object::clone(cva));
        }
        let cva = new_object(self.create_cva(config, classes())?);
        let mut compiled_cvas = self.0.compiled_cvas.lock().unwrap();
        Ok(Object::clone(
            compiled_cvas.entry(id.to_owned()).or_insert(cva),
        ))
    }

    /// `new Cva(CvaRecipe::fromConfig($config), $classes, $this, $debug)`.
    fn create_cva(
        &self,
        config: &PhpArray,
        classes: HashMap<String, Classes>,
    ) -> Result<Cva, Error> {
        let debug = self.0.validator.is_some();
        let recipe = CvaRecipe::from_config(config)?;
        Ok(Cva::new(recipe, classes, self.clone(), debug))
    }

    /// `cvaClasses()`.
    ///
    /// # Panics
    ///
    /// When another thread panicked while it held a lock of the runtime.
    pub fn cva_classes(
        &self,
        recipe: &CvaRecipe,
        props: &PhpArray,
        key: &str,
    ) -> Result<Classes, Error> {
        let id = (recipe.id().to_owned(), key.to_owned());
        if let Some(classes) = self.0.cva_cache.lock().unwrap().get(&id) {
            return Ok(classes.clone());
        }
        let generator = &self.0.generator;
        let classes = generator.classes(&recipe.resolve(props, generator)?)?;
        self.log_classes_without_css(&classes)?;
        (self.0.cva_cache.lock().unwrap()).insert(id, classes.clone());
        Ok(classes)
    }

    /// `classes()`.
    fn classes(&self, styles: &PhpArray) -> Result<Classes, Error> {
        if let Some(validator) = &self.0.validator {
            validator()?.validate(styles)?;
        }
        let classes = self.generated_classes(styles)?;
        self.log_classes_without_css(&classes)?;
        Ok(classes)
    }

    /// `generatedClasses()`.
    fn generated_classes(&self, styles: &PhpArray) -> Result<Classes, Error> {
        let Ok(key) = try_serialize(&Value::Array(styles.clone())) else {
            // a value that cannot be serialized, like a closure, is for the
            // generator to refuse
            return self.0.generator.classes(styles);
        };
        if let Some(classes) = self.0.cache.lock().unwrap().get(&key) {
            return Ok(classes.clone());
        }
        let classes = self.0.generator.classes(styles)?;
        let mut cache = self.0.cache.lock().unwrap();
        if cache.len() >= CACHED_HASHES {
            cache.clear();
        }
        cache.insert(key, classes.clone());
        drop(cache);
        Ok(classes)
    }

    /// `logClassesWithoutCss()`.
    fn log_classes_without_css(&self, classes: &Classes) -> Result<(), Error> {
        let (Some(logger), Some(file)) = (&self.0.logger, &self.0.classes_file) else {
            return Ok(());
        };
        if classes.is_empty() {
            return Ok(());
        }
        // the file changes between two requests of a long-running process
        let time = fs::metadata(file).ok().filter(fs::Metadata::is_file);
        let Some(time) = time.and_then(|metadata| metadata.modified().ok()) else {
            return Ok(());
        };
        let mut known = self.0.known_classes.lock().unwrap();
        if known.time != Some(time) {
            let content = fs::read(file).map_err(|error| Error::runtime(error.to_string()))?;
            let names = decode_assoc(&content, 512, false)
                .map_err(|error| Error::json(error.to_string()))?;
            known.classes = php::texts(Some(&names))?.into_iter().collect();
            known.time = Some(time);
        }
        let unknown = classes
            .keys()
            .filter(|class| !known.classes.contains(*class));
        for class in unknown {
            logger.warning(
                &format!("No CSS was generated for \"{class}\"; use it in a template or cover it with ux_css.static_css."),
                Vec::new(),
            );
        }
        drop(known);
        Ok(())
    }
}
