//! Compiles the fixture templates (`tests/fixtures/templates`, templates
//! of upstream's test kernel) with `twig::compiler`, as a Twig cache
//! would hold them, into `templates.rs`: the module `fixtures`, whose
//! `TEMPLATES` the tests load. The package's templates
//! (`@LiveComponent/...`) and the strings the tests give to
//! `createTemplate()` (`tests/fixtures/create_template.json`) are in the
//! set too. The environment has the extensions and options of the test
//! kernel: twig-component's `ComponentExtension` (and its
//! `ComponentLexer`), `LiveComponentExtension`, stimulus-bundle's
//! `StimulusTwigExtension`, twig-bridge's `FormExtension` and the fixture
//! `TestingDeterministicIdTwigExtension`.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::path::Path;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::{env, fs};

use ::twig::compiler::Compiler;
use ::twig::extension::Extension;
use ::twig::token_parser::TokenParser;
use ::twig::{Autoescape, Environment, EnvironmentOptions, TwigCallable, compiler};
use symfony_twig_bridge::extension::form_extension::definition as form_definition;

#[path = "../ux-twig-component/src/twig/callables.rs"]
mod callables;
#[path = "../ux-twig-component/src/twig/component_extension.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod component_extension;
#[path = "../ux-twig-component/src/twig/component_lexer.rs"]
mod component_lexer;
#[path = "../ux-twig-component/src/twig/component_node.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod component_node;
#[path = "../ux-twig-component/src/twig/component_token_parser.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod component_token_parser;
#[path = "src/twig/live_component_extension.rs"]
mod live_component_extension;
#[path = "../ux-twig-component/src/twig/props_node.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod props_node;
#[path = "../ux-twig-component/src/twig/props_token_parser.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod props_token_parser;
#[path = "../stimulus-bundle/src/twig/callables.rs"]
mod stimulus_callables;
#[path = "tests/testing_deterministic_id_twig_extension.rs"]
mod testing_deterministic_id_twig_extension;
#[path = "../ux-twig-component/src/twig/twig_pre_lexer.rs"]
mod twig_pre_lexer;

/// The modules as twig-component names them (`crate::twig::...`).
mod twig {
    #[expect(
        clippy::redundant_pub_crate,
        reason = "the modules are private to the build script, so `pub` cannot re-export them"
    )]
    pub(crate) use super::{
        callables, component_extension, component_lexer, component_node, component_token_parser,
        props_node, props_token_parser, twig_pre_lexer,
    };
}

/// The files under `dir`, as `(name, code)` with `/` between the parts.
fn templates(dir: &Path, prefix: &str, out: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let name = format!("{prefix}{file}");
        if path.is_dir() {
            templates(&path, &format!("{name}/"), out);
        } else if path.extension().is_some_and(|e| e == "twig") {
            out.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}

/// stimulus-bundle's `StimulusTwigExtension`, as templates see it: its
/// callables.
struct StimulusTwigExtension;

impl Extension for StimulusTwigExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\StimulusBundle\\Twig\\StimulusTwigExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        stimulus_callables::filters()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        stimulus_callables::functions()
    }
}

/// twig-bridge's `FormExtension`, as the compiler sees it.
struct FormExtension;

impl Extension for FormExtension {
    fn name(&self) -> &'static str {
        form_definition::CLASS
    }

    #[expect(
        clippy::disallowed_types,
        reason = "twig's Extension trait shares token parsers (Rc)"
    )]
    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        form_definition::token_parsers()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        form_definition::functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        form_definition::filters()
    }

    fn tests(&self) -> Vec<TwigCallable> {
        form_definition::tests()
    }

    fn compile_statement(
        &self,
        compiler: &mut Compiler<'_>,
        node: &::twig::Node,
    ) -> Result<(), ::twig::Error> {
        form_definition::compile_statement(compiler, node)
    }
}

/// An environment with the test kernel's extensions and options
/// (`strict_variables` and `debug` are `%kernel.debug%`, true in
/// `KernelTestCase`; `TwigBundle`'s `autoescape` is `name`).
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment() -> Environment {
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(twig::component_extension::ComponentExtension::default()),
        Rc::new(live_component_extension::LiveComponentExtension),
        Rc::new(StimulusTwigExtension),
        Rc::new(FormExtension),
        Rc::new(testing_deterministic_id_twig_extension::TestingDeterministicIdTwigExtension),
    ];
    let options = EnvironmentOptions {
        debug: true,
        strict_variables: true,
        autoescape: Autoescape::Name,
        ..EnvironmentOptions::default()
    };
    let mut env = Environment::with_options(extensions, options).unwrap();
    let lexer = twig::component_lexer::ComponentLexer::lexer(&env);
    env.set_lexer(lexer);
    env
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("tests/fixtures/templates");
    let package = root.join("templates");
    let strings_file = root.join("tests/fixtures/create_template.json");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", package.display());
    println!("cargo:rerun-if-changed={}", strings_file.display());
    println!("cargo:rerun-if-changed=../stimulus-bundle/src/twig/callables.rs");
    println!("cargo:rerun-if-changed=src/twig/live_component_extension.rs");
    println!("cargo:rerun-if-changed=../ux-twig-component/src/twig");
    println!("cargo:rerun-if-changed=tests/testing_deterministic_id_twig_extension.rs");
    println!("cargo:rerun-if-changed=build.rs");

    let mut sources = Vec::new();
    templates(&dir, "", &mut sources);
    templates(&package, "@LiveComponent/", &mut sources);
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&strings_file).unwrap()).unwrap();
    let strings: Vec<(Option<Vec<u8>>, Vec<u8>)> = json["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t[0].as_str().map(|n| n.as_bytes().to_vec()),
                t[1].as_str().unwrap().as_bytes().to_vec(),
            )
        })
        .collect();
    let module = compiler::compile_set_with(&environment(), &sources, &strings, true)
        .unwrap_or_else(|e| panic!("{e}"));

    let code = format!(
        "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod fixtures {{
{module}
}}
"
    );
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
