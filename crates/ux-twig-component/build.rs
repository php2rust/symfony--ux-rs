//! Compiles the fixture templates (`tests/fixtures/templates`, the
//! templates of upstream's test kernel) with `twig::compiler`, as a Twig
//! cache would hold them, into `templates.rs`: the module `fixtures`,
//! whose `TEMPLATES` the kernel tests load. The environment has the
//! `ComponentExtension` callables and tags and the `ComponentLexer`, as
//! the bundle sets them up; a template that does not compile gives its
//! error when it is loaded. The templates the tests give `createTemplate()`
//! (`tests/fixtures/create_template.json`) are compiled with them, and
//! so are the templates of the fixture `AcmeBundle`, as `@Acme/...`.
//! `tests/fixtures/component_event.json` (the `ArrayLoader` of
//! `ComponentEventTest`) compiles to the module `component_event`.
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

use ::twig::extension::Extension;
use ::twig::{Environment, EnvironmentOptions, compiler};
use twig_html_extra::extension::HtmlExtension;

#[path = "src/twig/callables.rs"]
mod callables;
#[path = "src/twig/component_extension.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod component_extension;
#[path = "src/twig/component_lexer.rs"]
mod component_lexer;
#[path = "src/twig/component_node.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod component_node;
#[path = "src/twig/component_token_parser.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod component_token_parser;
#[path = "tests/mergeable_extension.rs"]
mod mergeable_extension;
#[path = "tests/outer_block_name_extension.rs"]
mod outer_block_name_extension;
#[path = "src/twig/props_node.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod props_node;
#[path = "src/twig/props_token_parser.rs"]
#[expect(dead_code, reason = "the build script only compiles templates")]
mod props_token_parser;
#[path = "src/twig/twig_pre_lexer.rs"]
mod twig_pre_lexer;

/// The modules as the crate names them (`crate::twig::...`).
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

/// An environment with the extension and the component lexer, with the
/// test kernel's options (`tests/kernel.rs`): `TwigBundle`'s
/// `strict_variables` and `debug` are `%kernel.debug%`, true in
/// `KernelTestCase`.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment() -> Environment {
    // TwigExtraBundle's HtmlExtension, as the test kernel registers it
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(twig::component_extension::ComponentExtension::default()),
        Rc::new(HtmlExtension::default()),
        Rc::new(mergeable_extension::MergeableExtension),
        Rc::new(outer_block_name_extension::OuterBlockNameExtension),
    ];
    let options = EnvironmentOptions {
        debug: true,
        strict_variables: true,
        ..EnvironmentOptions::default()
    };
    let mut env = Environment::with_options(extensions, options).unwrap();
    let lexer = twig::component_lexer::ComponentLexer::lexer(&env);
    env.set_lexer(lexer);
    env
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/templates");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=src/twig");
    println!("cargo:rerun-if-changed=build.rs");

    let strings_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/create_template.json");
    println!("cargo:rerun-if-changed={}", strings_file.display());

    // AcmeBundle's templates, in the `@Acme` namespace (the bundle's
    // `templates/` directory)
    let acme =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bundle/AcmeBundle/templates");
    println!("cargo:rerun-if-changed={}", acme.display());

    let mut sources = Vec::new();
    templates(&dir, "", &mut sources);
    templates(&acme, "@Acme/", &mut sources);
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

    // The ArrayLoader of ComponentEventTest, with the strings it gives
    // createTemplate()
    let event_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/component_event.json");
    println!("cargo:rerun-if-changed={}", event_file.display());
    let event: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&event_file).unwrap()).unwrap();
    let event_sources: Vec<(Vec<u8>, Vec<u8>)> = event["templates"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, code)| {
            (
                name.as_bytes().to_vec(),
                code.as_str().unwrap().as_bytes().to_vec(),
            )
        })
        .collect();
    let event_strings: Vec<(Option<Vec<u8>>, Vec<u8>)> = event["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| (None, code.as_str().unwrap().as_bytes().to_vec()))
        .collect();
    let event_module =
        compiler::compile_set_with(&environment(), &event_sources, &event_strings, true)
            .unwrap_or_else(|e| panic!("{e}"));

    // The functions that templates call when `TWIG_ENGINE=interpreter`
    // reads them at run time (`tests/kernel.rs`).
    let functions = compiler::compile_functions(&environment());

    let code = format!(
        "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod fixtures {{
{module}
}}
#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod component_event {{
{event_module}
}}
#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod functions {{
{functions}
}}
"
    );
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
