//! Compiles the bundle's component templates (`@UXImage/components/`)
//! and the strings the tests give `createTemplate()`
//! (`tests/data/create_template.json`) with `twig::compiler`, as an
//! application compiles the templates its container loads, into
//! `kernel_templates.rs`. The environment has `TestKernel`'s options
//! (`debug` and `strict_variables` true, `autoescape` `'name'`),
//! ux-twig-component's `ComponentExtension` and `ComponentLexer`, and the
//! `ux_image`, `ux_picture` and `ux_image_url` functions.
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
mod image_callables;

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

/// `ImageExtension`, as the compiler sees it.
struct ImageExtension;

impl Extension for ImageExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\Image\\Twig\\ImageExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        image_callables::functions()
    }
}

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment() -> Environment {
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(twig::component_extension::ComponentExtension::default()),
        Rc::new(ImageExtension),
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
    let strings_file = root.join("tests/data/create_template.json");
    println!("cargo:rerun-if-changed={}", strings_file.display());
    println!("cargo:rerun-if-changed=src/twig/callables.rs");
    println!("cargo:rerun-if-changed=../ux-twig-component/src/twig");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=templates");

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
    let mut sources = Vec::new();
    for name in ["Image", "Picture"] {
        let file = root.join(format!("templates/components/{name}.html.twig"));
        sources.push((
            format!("@UXImage/components/{name}.html.twig").into_bytes(),
            fs::read(file).unwrap(),
        ));
    }
    let module = compiler::compile_set_with(&environment(), &sources, &strings, false)
        .unwrap_or_else(|e| panic!("{e}"));
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("kernel_templates.rs");
    fs::write(out, module).unwrap();
}
