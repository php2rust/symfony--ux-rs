//! Port of `Symfony\UX\Css\Tests\Golden\PandaCaseRunner`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaCaseRunner.php

use std::collections::HashMap;

use indexmap::IndexSet;
use php_value::{PhpArray, Value};
use symfony_ux_css::engine::class_name_generator::ClassNameGenerator;
use symfony_ux_css::engine::css::Root;
use symfony_ux_css::engine::cva_recipe::CvaRecipe;
use symfony_ux_css::engine::preset::base_transforms;
use symfony_ux_css::engine::{Engine, static_css};
use symfony_ux_css::exception::Error;

use crate::golden::panda_case::PandaCase;
use crate::golden::panda_case_loader::PandaCaseLoader;
use crate::{at, key, text};

/// The class of the error for a case that needs a feature the spec keeps
/// out of v1.
pub const OUT_OF_SCOPE: &str = "Symfony\\UX\\Css\\Tests\\Golden\\OutOfScopeException";

/// `new OutOfScopeException($message)`.
fn out_of_scope(message: &str) -> Error {
    Error::Thrown {
        class: OUT_OF_SCOPE.to_owned(),
        message: message.to_owned(),
    }
}

/// `PandaCaseRunner`.
#[derive(Debug, Default)]
pub struct PandaCaseRunner {
    loader: PandaCaseLoader,
    class_name_generators: HashMap<String, ClassNameGenerator>,
    engines: HashMap<String, Engine>,
}

impl PandaCaseRunner {
    /// `run()`.
    pub fn run(&mut self, case: &PandaCase) -> Result<String, Error> {
        match case.kind.as_str() {
            "codegen-css" => return self.generate_class_names(case),
            "codegen-cva" => return self.generate_cva_class_names(case),
            _ => {}
        }
        let mut config = self.loader.config_for(case);
        if matches!(config.get(&"syntax".into()), Some(syntax) if text(syntax) == "template-literal")
        {
            return Err(out_of_scope(
                "The template literal syntax has no Twig equivalent: css() takes a hash.",
            ));
        }
        let is_hashed = match config.get(&"hash".into()) {
            Some(Value::Bool(hash)) => *hash,
            Some(Value::Array(hash)) => hash.get(&"className".into()).is_some_and(Value::is_truthy),
            _ => false,
        };
        if is_hashed {
            return Err(out_of_scope("Hashed class names are out of v1."));
        }

        if case.kind == "reset-css" {
            // the recorder leaves `preflight` out of the config patch: the
            // option the test passes is in the user config
            let preflight = case.user_config.get(&"preflight".into()).cloned();
            config.insert("preflight", preflight.unwrap_or(Value::Bool(true)));
            let engine = create_engine(config);
            return engine
                .stylesheet()?
                .render(&[], &Root::new(), &engine.reset_css()?);
        }

        let has_themes = !at(&config, &["themes"]).is_empty();
        let engine = self
            .engines
            .entry(format!("{}:{:?}", case.config, case.config_patch))
            .or_insert_with(|| create_engine(config));
        if case.kind == "token-css" {
            if has_themes {
                return Err(out_of_scope("Panda themes are out of v1."));
            }
            return engine
                .stylesheet()?
                .render(&[], &engine.token_css()?, &Root::new());
        }

        let inputs: Vec<PhpArray> = match case.kind.as_str() {
            "static-css" => static_css::styles(engine, &at(&case.inputs, &["0", "css"]))?,
            "cva-css" => cva_recipe(&at(&case.inputs, &["config"]))?
                .styles()
                .into_iter()
                .cloned()
                .collect(),
            _ => case
                .inputs
                .values()
                .map(|input| {
                    input.as_array().cloned().ok_or_else(|| {
                        Error::UnsupportedStyle("Only style objects are supported.".to_owned())
                    })
                })
                .collect::<Result<_, _>>()?,
        };

        let mut entries = IndexSet::new();
        for input in &inputs {
            for entry in engine.encoder()?.encode(input)? {
                if ["textStyle", "layerStyle", "animationStyle"].contains(&entry.property.as_str())
                {
                    return Err(out_of_scope("Text styles and layer styles are out of v1."));
                }
                entries.insert(entry);
            }
        }
        let entries: Vec<_> = entries.into_iter().collect();
        let styles = engine.decoder()?.decode(&entries)?;
        engine
            .stylesheet()?
            .render(&styles, &Root::new(), &Root::new())
    }

    /// `generateClassNames()`.
    fn generate_class_names(&mut self, case: &PandaCase) -> Result<String, Error> {
        let mut styles = Vec::new();
        for input in case.inputs.values() {
            let candidates = match input {
                Value::Array(list) if list.is_list() => list.values().cloned().collect(),
                input => vec![input.clone()],
            };
            styles.extend(candidates.into_iter().filter_map(|style| match style {
                Value::Array(style) if !style.is_list() => Some(style),
                _ => None,
            }));
        }
        if styles.len() > 1 {
            return Err(out_of_scope(
                "Merging several style objects in one css() call is out of v1.",
            ));
        }
        self.class_name_generator(case)?
            .generate(&styles.pop().unwrap_or_default())
    }

    /// `generateCvaClassNames()`.
    fn generate_cva_class_names(&mut self, case: &PandaCase) -> Result<String, Error> {
        let props = at(&case.inputs, &["props"]);
        if props.values().any(Value::is_null) {
            return Err(out_of_scope(
                "A null variant prop falls back to the default variant in Twig, which has no undefined: Panda only does that for undefined.",
            ));
        }
        let generator = self.class_name_generator(case)?;
        let recipe = cva_recipe(&at(&case.inputs, &["config"]))?;
        generator.generate(&recipe.resolve(&props, generator)?)
    }

    /// `classNameGenerator()`.
    fn class_name_generator(&mut self, case: &PandaCase) -> Result<&ClassNameGenerator, Error> {
        if !self.class_name_generators.contains_key(&case.config) {
            let config = self.loader.config(&case.config);
            self.class_name_generators.insert(
                case.config.clone(),
                ClassNameGenerator::from_panda_config(&config)?,
            );
        }
        Ok(&self.class_name_generators[&case.config])
    }
}

/// `cvaRecipe()`.
fn cva_recipe(config: &PhpArray) -> Result<CvaRecipe, Error> {
    if config.contains_key(&"className".into()) {
        return Err(out_of_scope(
            "This config is an sva() slot recipe, sva() is out of v1.",
        ));
    }
    CvaRecipe::from_config(config)
}

/// `createEngine()`.
fn create_engine(config: PhpArray) -> Engine {
    let utilities = at(&config, &["utilities"]);
    let custom: Vec<String> = utilities
        .iter()
        .filter(|(_, utility)| {
            utility.as_array().is_some_and(|utility| {
                at(utility, &["transform"])
                    .get(&"custom".into())
                    .is_some_and(Value::is_truthy)
            })
        })
        .map(|(property, _)| key(property))
        .collect();
    Engine::with_transforms(config, move || {
        let mut transforms = base_transforms::all();
        for property in &custom {
            transforms.insert(
                property.clone(),
                Box::new(|_, _| {
                    Err(out_of_scope(
                        "Utilities with custom transforms are out of v1.",
                    ))
                }),
            );
        }
        transforms
    })
}
