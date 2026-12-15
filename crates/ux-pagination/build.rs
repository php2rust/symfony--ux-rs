//! Compiles the template sets of the Twig tests
//! (`tests/data/template_sets.json`) with `twig::compiler`, as a Twig
//! cache would hold them, into `templates.rs`: one module per set, each
//! with the `TEMPLATES` of a `CompiledArrayLoader`, and `set(name)`.
//!
//! Each set is the loader of one upstream test environment (an
//! `ArrayLoader`, or a `FilesystemLoader` of the bundle's themes and the
//! fixtures), compiled with that environment's options:
//! `strict_variables`, and the `|trans` stub filter that
//! `TemplateIntegrationTest` adds.
//!
//! The module `kernel` holds the templates of the integration test's
//! kernel (`UXPaginationTestKernel`): the fixtures
//! (`tests/data/templates`), the bundle's themes (`@UXPagination/`)
//! and the strings the tests give `createTemplate()`
//! (`tests/data/create_template.json`), compiled with the kernel's Twig
//! options (`debug` and `strict_variables` true, `autoescape` `'name'`),
//! ux-twig-component's `ComponentExtension` and `ComponentLexer` (the
//! `<twig:ux:pagination>` tags), `TranslationExtension`'s filters and the
//! `ux_pagination` function.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::fmt::Write as _;
use std::path::Path;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::{env, fs};

use ::twig::environment::Autoescape;
use ::twig::extension::Extension;
use ::twig::util::callable_arguments::Parameter;
use ::twig::{Environment, EnvironmentOptions, TwigCallable, compiler};
use symfony_twig_bridge::extension::translation_extension::definition as translation_definition;

#[path = "src/twig/callables.rs"]
mod pagination_callables;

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
#[path = "../ux-twig-component/src/twig/props_node.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod props_node;
#[path = "../ux-twig-component/src/twig/props_token_parser.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod props_token_parser;
#[path = "../ux-twig-component/src/twig/twig_pre_lexer.rs"]
mod twig_pre_lexer;

/// The ux-twig-component modules as that crate names them
/// (`crate::twig::...`).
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

/// The `|trans` stub of `TemplateIntegrationTest`:
/// `new TwigFilter('trans', static fn (string $key) => $key)`.
struct TransStubExtension;

impl Extension for TransStubExtension {
    fn name(&self) -> &'static str {
        "TransStubExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::filter("trans", Some("Closure")).rust(
            "crate::support::trans_stub",
            vec![Parameter::required("key")],
        )]
    }
}

/// `TranslationExtension`, as the compiler sees it.
struct TranslationExtension;

impl Extension for TranslationExtension {
    fn name(&self) -> &'static str {
        "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        translation_definition::filters()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        translation_definition::functions()
    }
}

/// `PaginationExtension` (its `#[AsTwigFunction]`), as the compiler sees
/// it.
struct PaginationExtension;

impl Extension for PaginationExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\Pagination\\Twig\\PaginationExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        pagination_callables::functions()
    }
}

/// The environment of the integration test's kernel.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn kernel_environment() -> Environment {
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(TranslationExtension),
        Rc::new(twig::component_extension::ComponentExtension::default()),
        Rc::new(PaginationExtension),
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

/// The `.twig` files under `dir`, named `prefix` and their path.
fn files(dir: &Path, prefix: &str, out: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let name = format!("{prefix}{file}");
        if path.is_dir() {
            files(&path, &format!("{name}/"), out);
        } else if path.extension().is_some_and(|e| e == "twig") {
            out.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}

/// The `kernel` module: the templates of the integration test's kernel.
fn kernel_module(root: &Path) -> String {
    let strings_file = root.join("tests/data/create_template.json");
    println!("cargo:rerun-if-changed={}", strings_file.display());
    println!("cargo:rerun-if-changed=tests/data/templates");
    println!("cargo:rerun-if-changed=src/twig/callables.rs");
    println!("cargo:rerun-if-changed=../ux-twig-component/src/twig");

    let mut sources = Vec::new();
    files(&root.join("tests/data/templates"), "", &mut sources);
    files(&root.join("templates"), "@UXPagination/", &mut sources);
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
    let module = compiler::compile_set_with(&kernel_environment(), &sources, &strings, false)
        .unwrap_or_else(|e| panic!("kernel: {e}"));
    format!(
        "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod kernel {{
{module}
}}
"
    )
}

/// An environment with a set's options (`strict`, `trans`).
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment(set: &serde_json::Value) -> Environment {
    let strict = set["strict"].as_bool().unwrap();
    let trans = set["trans"].as_bool().unwrap();
    let mut extensions: Vec<Rc<dyn Extension>> = Vec::new();
    if trans {
        extensions.push(Rc::new(TransStubExtension));
    }
    let options = EnvironmentOptions {
        strict_variables: strict,
        ..EnvironmentOptions::default()
    };
    Environment::with_options(extensions, options).unwrap()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sets_file = root.join("tests/data/template_sets.json");
    println!("cargo:rerun-if-changed={}", sets_file.display());
    println!("cargo:rerun-if-changed=templates");
    println!("cargo:rerun-if-changed=tests/data/templates");
    println!("cargo:rerun-if-changed=build.rs");

    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&sets_file).unwrap()).unwrap();
    let mut modules = String::new();
    let mut lookup = String::from(
        "/// A compiled template set and the options it was compiled with.
pub struct TemplateSet {
    /// The `TEMPLATES` of a `CompiledArrayLoader`.
    pub templates: &'static [::twig::loader::CompiledEntry],
    /// `strict_variables`.
    pub strict_variables: bool,
    /// Whether the environment has the `|trans` stub.
    pub trans: bool,
}

/// The template set `name` (empty for an unknown name).
pub fn set(name: &str) -> TemplateSet {
    match name {
",
    );
    for (name, set) in json["sets"].as_object().unwrap() {
        let templates: Vec<(Vec<u8>, Vec<u8>)> = set["templates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                let source = t[1].as_str().unwrap();
                let code = source.strip_prefix("@file:").map_or_else(
                    || source.as_bytes().to_vec(),
                    |file| fs::read(root.join(file)).unwrap(),
                );
                (t[0].as_str().unwrap().as_bytes().to_vec(), code)
            })
            .collect();
        let strings: Vec<(Option<Vec<u8>>, Vec<u8>)> = set["strings"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| (None, s.as_str().unwrap().as_bytes().to_vec()))
            .collect();
        let env = environment(set);
        let module = compiler::compile_set_with(&env, &templates, &strings, false)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let _ = writeln!(
            modules,
            "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod {name} {{
{module}
}}"
        );
        let _ = writeln!(
            lookup,
            "        {name:?} => TemplateSet {{ templates: {name}::TEMPLATES, strict_variables: {}, trans: {} }},",
            set["strict"].as_bool().unwrap(),
            set["trans"].as_bool().unwrap()
        );
    }
    lookup.push_str(
        "        _ => TemplateSet { templates: &[], strict_variables: false, trans: false },\n    }\n}\n",
    );
    let kernel = kernel_module(root);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, format!("{lookup}{modules}{kernel}")).unwrap();
}
