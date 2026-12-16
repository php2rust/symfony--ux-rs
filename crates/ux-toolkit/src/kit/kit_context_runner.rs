//! `KitContextRunner`: runs a callback with Twig and the component
//! factory set up to find the templates of a kit.
//!
//! PHP changes the private `$config` and `$componentTemplateFinder` of the
//! `ComponentFactory` with reflection; the Rust factory has setters for
//! them, which every factory built from the same service sees. Twig's
//! filesystem loaders read the recipes' files, whose compiled templates
//! the program has (see [`register_kit_templates`]).
//!
//! Upstream: symfony/ux-toolkit src/Kit/KitContextRunner.php

#![expect(
    clippy::disallowed_types,
    reason = "twig shares its environment and loaders (Rc); the cached finders are shared between threads (Arc)"
)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::{Debug, Formatter, Result as FmtResult};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::PhpArray;
use symfony_ux_twig_component::component_factory::{
    ComponentFactory, SharedComponentTemplateFinder,
};
use symfony_ux_twig_component::component_template_finder_interface::ComponentTemplateFinderInterface;
use twig::loader::{CompiledEntry, CompiledLoader, FilesystemLoader, Loader, TemplateLoader};
use twig::template::CompiledTemplate;
use twig::{Environment, Error, Source};

use crate::kit::Kit;
use crate::recipe::recipe::Recipe;

/// What gives a set of compiled templates (a build script's generated
/// `TEMPLATES`): a function, because the templates are not `Sync`.
pub type KitTemplates = fn() -> &'static [CompiledEntry];

/// The compiled templates of the kits' files, by the name they were
/// registered under.
static KIT_TEMPLATES: Mutex<BTreeMap<&'static str, KitTemplates>> = Mutex::new(BTreeMap::new());

/// Registers the compiled templates of kits' files under `name` (again:
/// replaces them).
///
/// PHP compiles a recipe's file when Twig first loads it;
/// the Rust loaders of [`KitContextRunner::run_for_kit`] find a file's
/// compiled template by its source code.
pub fn register_kit_templates(name: &'static str, templates: KitTemplates) {
    lock(&KIT_TEMPLATES).insert(name, templates);
}

/// A registry's lock.
#[expect(
    clippy::disallowed_methods,
    reason = "the registries are maps that a panic cannot leave half-changed"
)]
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// All the registered templates of kits' files.
fn kit_templates() -> Vec<CompiledEntry> {
    lock(&KIT_TEMPLATES)
        .values()
        .flat_map(|templates| templates().iter().copied())
        .collect()
}

/// `self::$componentTemplateFinders`: the finders made so far, by kit
/// name and prioritized recipe.
static COMPONENT_TEMPLATE_FINDERS: Mutex<Option<HashMap<String, SharedComponentTemplateFinder>>> =
    Mutex::new(None);

/// `final class KitContextRunner`.
pub struct KitContextRunner {
    twig: Rc<Environment>,
    component_factory: ComponentFactory,
}

impl Debug for KitContextRunner {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.debug_struct("KitContextRunner").finish_non_exhaustive()
    }
}

impl KitContextRunner {
    /// `new KitContextRunner($twig, $componentFactory)`.
    #[must_use]
    pub const fn new(twig: Rc<Environment>, component_factory: ComponentFactory) -> Self {
        Self {
            twig,
            component_factory,
        }
    }

    /// `runForKit($kit, $callback, $prioritizedRecipe)`: the callback's
    /// result; Twig and the component factory are reset afterwards,
    /// whatever the callback returns.
    ///
    /// # Errors
    ///
    /// What the callback returns, and a `LoaderError` for a recipe whose
    /// directory is gone.
    pub fn run_for_kit<R>(
        &self,
        kit: &Kit,
        callback: impl FnOnce(&Kit) -> Result<R, Error>,
        prioritized_recipe: Option<&Recipe>,
    ) -> Result<R, Error> {
        let initial_twig_loader = self.contextualize_twig(kit, prioritized_recipe)?;
        let initial_component_factory =
            match self.contextualize_component_factory(kit, prioritized_recipe) {
                Ok(initial) => initial,
                Err(e) => {
                    self.reset_twig(initial_twig_loader);
                    return Err(e);
                }
            };

        let result = callback(kit);

        self.reset_twig(initial_twig_loader);
        let (initial_config, initial_component_template_finder) = initial_component_factory;
        self.component_factory.set_config(initial_config)?;
        self.component_factory
            .set_component_template_finder(initial_component_template_finder)?;

        result
    }

    fn reset_twig(&self, initial_twig_loader: Option<Rc<dyn TemplateLoader>>) {
        if let Some(loader) = initial_twig_loader {
            self.twig.set_loader(loader);
        }
    }

    /// `contextualizeTwig($kit, $prioritizedRecipe)`: the loader to put
    /// back.
    fn contextualize_twig(
        &self,
        kit: &Kit,
        prioritized_recipe: Option<&Recipe>,
    ) -> Result<Option<Rc<dyn TemplateLoader>>, Error> {
        let initial_twig_loader = self.twig.loader();
        let templates = kit_templates();

        let mut loaders: Vec<Rc<dyn TemplateLoader>> = Vec::new();
        let filesystem_loader = |recipe: &Recipe| -> Result<Rc<dyn TemplateLoader>, Error> {
            let loader: Rc<dyn Loader> = Rc::new(FilesystemLoader::new(
                vec![recipe.absolute_path.clone()],
                None,
            )?);
            Ok(Rc::new(CompiledLoader::new(
                loader,
                templates.iter().copied(),
            )))
        };
        if let Some(prioritized_recipe) = prioritized_recipe {
            loaders.push(filesystem_loader(prioritized_recipe)?);
        }
        for recipe in kit.get_recipes(None) {
            if prioritized_recipe.is_some_and(|p| recipe.name == p.name) {
                continue;
            }
            loaders.push(filesystem_loader(recipe)?);
        }
        if let Some(initial) = &initial_twig_loader {
            loaders.push(Rc::clone(initial));
        }

        self.twig.set_loader(Rc::new(ChainLoader { loaders }));

        Ok(initial_twig_loader)
    }

    /// `contextualizeComponentFactory($kit, $prioritizedRecipe)`: the
    /// `$config` and `$componentTemplateFinder` to put back.
    fn contextualize_component_factory(
        &self,
        kit: &Kit,
        prioritized_recipe: Option<&Recipe>,
    ) -> Result<(PhpArray, SharedComponentTemplateFinder), Error> {
        let initial_config = self.component_factory.config()?;
        self.component_factory.set_config(PhpArray::new())?;

        let initial_component_template_finder =
            self.component_factory.component_template_finder()?;
        self.component_factory.set_component_template_finder(
            Self::create_component_template_finder(kit, prioritized_recipe),
        )?;

        Ok((initial_config, initial_component_template_finder))
    }

    /// `createComponentTemplateFinder($kit, $prioritizedRecipe)`.
    fn create_component_template_finder(
        kit: &Kit,
        prioritized_recipe: Option<&Recipe>,
    ) -> SharedComponentTemplateFinder {
        let cache_key = format!(
            "{}{}",
            kit.manifest.name,
            prioritized_recipe.map_or_else(String::new, |recipe| format!("/{}", recipe.name))
        );

        Arc::clone(
            lock(&COMPONENT_TEMPLATE_FINDERS)
                .get_or_insert_with(HashMap::new)
                .entry(cache_key)
                .or_insert_with(|| {
                    Arc::new(KitComponentTemplateFinder {
                        kit: kit.clone(),
                        prioritized_recipe: prioritized_recipe.cloned(),
                    })
                }),
        )
    }
}

/// `new ChainLoader($loaders)` over compiled templates: the first loader
/// that has a template gives it.
struct ChainLoader {
    loaders: Vec<Rc<dyn TemplateLoader>>,
}

impl ChainLoader {
    fn first<T>(
        &self,
        name: &[u8],
        get: impl Fn(&dyn TemplateLoader) -> Result<T, Error>,
    ) -> Result<T, Error> {
        for loader in &self.loaders {
            if loader.exists(name) {
                return get(loader.as_ref());
            }
        }
        Err(Error::loader(
            [b"Template \"", name, b"\" is not defined."].concat(),
            -1,
            None,
        ))
    }
}

impl TemplateLoader for ChainLoader {
    fn compiled(
        &self,
        name: &[u8],
        index: Option<i64>,
    ) -> Result<&'static dyn CompiledTemplate, Error> {
        self.first(name, |loader| loader.compiled(name, index))
    }

    fn exists(&self, name: &[u8]) -> bool {
        self.loaders.iter().any(|loader| loader.exists(name))
    }

    fn source_context(&self, name: &[u8]) -> Result<Source, Error> {
        self.first(name, |loader| loader.source_context(name))
    }
}

/// The anonymous class of `createComponentTemplateFinder()`: a
/// component's template is the first file of the kit's recipes (the
/// prioritized recipe's first) that ends with
/// `templates/components/<name>.html.twig`.
struct KitComponentTemplateFinder {
    kit: Kit,
    prioritized_recipe: Option<Recipe>,
}

impl KitComponentTemplateFinder {
    /// The file of `recipe` whose source path ends with `suffix`.
    fn find_in(recipe: &Recipe, suffix: &str) -> Result<Option<Vec<u8>>, Error> {
        let files = recipe
            .get_files()
            .map_err(|e| Error::exception(e.class().name(), e.message()))?;
        Ok(files
            .iter()
            .find(|file| file.source_relative_path_name.ends_with(suffix))
            .map(|file| file.source_relative_path_name.clone().into_bytes()))
    }
}

impl ComponentTemplateFinderInterface for KitComponentTemplateFinder {
    fn find_anonymous_component_template(&self, name: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        let name = String::from_utf8_lossy(name);
        let template_suffix = format!("templates/components/{}.html.twig", name.replace(':', "/"));

        if let Some(prioritized_recipe) = &self.prioritized_recipe
            && let Some(file) = Self::find_in(prioritized_recipe, &template_suffix)?
        {
            return Ok(Some(file));
        }

        for recipe in self.kit.get_recipes(None) {
            if self
                .prioritized_recipe
                .as_ref()
                .is_some_and(|p| recipe.name == p.name)
            {
                continue;
            }
            if let Some(file) = Self::find_in(recipe, &template_suffix)? {
                return Ok(Some(file));
            }
        }

        Err(Error::exception(
            "LogicException",
            format!(
                "No Twig files found for component \"{name}\" in kit \"{}\", it should not happens.",
                self.kit.manifest.name
            ),
        ))
    }
}
