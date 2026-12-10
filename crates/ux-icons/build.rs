//! Compiles the templates of the test kernel's `twig` service with
//! `twig::compiler`, as an application compiles the templates its
//! container loads: the fixture templates (`tests/fixtures/templates`,
//! upstream's `tests/Fixtures/templates`) and the strings the tests give
//! `createTemplate()` (`tests/fixtures/create_template.json`), into
//! `kernel_templates.rs`. The environment has the kernel's options
//! (`debug` and `strict_variables` true, `autoescape` `'name'`),
//! ux-twig-component's `ComponentExtension` and `ComponentLexer`, and the
//! `ux_icon` function.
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

use ::twig::environment::Autoescape;
use ::twig::extension::Extension;
use ::twig::{Environment, EnvironmentOptions, TwigCallable, compiler};

#[path = "src/twig/callables.rs"]
mod icon_callables;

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

/// `UXIconExtension`, as the compiler sees it.
struct UXIconExtension;

impl Extension for UXIconExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\Icons\\Twig\\UXIconExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        icon_callables::functions()
    }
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
        } else {
            out.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment() -> Environment {
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(twig::component_extension::ComponentExtension::default()),
        Rc::new(UXIconExtension),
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
    let strings_file = root.join("tests/fixtures/create_template.json");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", strings_file.display());
    println!("cargo:rerun-if-changed=src/twig/callables.rs");
    println!("cargo:rerun-if-changed=../ux-twig-component/src/twig");
    println!("cargo:rerun-if-changed=build.rs");

    let mut sources = Vec::new();
    templates(&dir, "", &mut sources);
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
    let module = compiler::compile_set_with(&environment(), &sources, &strings, false)
        .unwrap_or_else(|e| panic!("{e}"));
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("kernel_templates.rs");
    fs::write(out, module).unwrap();
}
