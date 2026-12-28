//! Compiles the templates of the tests with `twig::compiler`, as a Twig
//! cache would hold them, into `templates.rs`.
//!
//! - `frame_layout::*`: `templates/layouts/frame.html.twig` as
//!   `@Turbo/layouts/frame.html.twig`, with the `child.html.twig` of each
//!   `FrameLayoutTest` method (one set per method, as each method adds
//!   its own `child.html.twig`). The environment is `new
//!   Environment($loader)`: no extension, default options.
//! - `kernel`: the strings the kernel tests give `createTemplate()`
//!   (`tests/data/create_template.json`), compiled by an environment with
//!   the bundle's Twig functions, ux-twig-component's
//!   `ComponentExtension` and `ComponentLexer` (for the
//!   `<twig:Turbo:Stream:From>` tags, whose template is compiled too) and the options of upstream's test
//!   kernel (`TwigBundle` with debug: `strict_variables`, `autoescape`
//!   `name`).
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::any::Any;
use std::fmt::Write as _;
use std::path::Path;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::{env, fs};

use ::twig::extension::Extension;
use ::twig::{Autoescape, Environment, EnvironmentOptions, TwigCallable, compiler};

#[path = "src/twig/callables.rs"]
mod turbo_callables;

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

/// The bundle's `TwigExtension`, as the compiler sees it.
struct TurboExtension;

impl Extension for TurboExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\Turbo\\Twig\\TwigExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        turbo_callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// An environment with the test kernel's options and the bundle's
/// extension.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn kernel_environment() -> Environment {
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(twig::component_extension::ComponentExtension::default()),
        Rc::new(TurboExtension),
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

/// The `kernel` module: the strings of `create_template.json`.
fn kernel_module(root: &Path) -> String {
    let strings_file = root.join("tests/data/create_template.json");
    println!("cargo:rerun-if-changed={}", strings_file.display());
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
    let component = root.join("templates/components/Stream/From.html.twig");
    println!("cargo:rerun-if-changed={}", component.display());
    println!("cargo:rerun-if-changed=../ux-twig-component/src/twig");
    let sources = [(
        b"@Turbo/components/Stream/From.html.twig".to_vec(),
        fs::read(component).unwrap(),
    )];
    let module = compiler::compile_set_with(&kernel_environment(), &sources, &strings, true)
        .unwrap_or_else(|e| panic!("{e}"));
    format!(
        "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod kernel {{\n{module}\n}}\n"
    )
}

/// The name of the layout, as `FrameLayoutTest` loads it.
const FRAME_LAYOUT: &str = "@Turbo/layouts/frame.html.twig";

/// The `child.html.twig` of each `FrameLayoutTest` method, by module name.
const FRAME_CHILDREN: [(&str, Option<&str>); 4] = [
    ("layout", None),
    (
        "head",
        Some(
            "{% extends \"@Turbo/layouts/frame.html.twig\" %}{% block head %}<meta name=\"test\" content=\"present\">{% endblock %}",
        ),
    ),
    (
        "body",
        Some(
            "{% extends \"@Turbo/layouts/frame.html.twig\" %}{% block body %}<turbo-frame id=\"test\">content</turbo-frame>{% endblock %}",
        ),
    ),
    (
        "head_and_body",
        Some(
            "{% extends \"@Turbo/layouts/frame.html.twig\" %}{% block head %}<meta name=\"test\" content=\"present\">{% endblock %}{% block body %}<turbo-frame id=\"test\">content</turbo-frame>{% endblock %}",
        ),
    ),
];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let layout = root.join("templates/layouts/frame.html.twig");
    println!("cargo:rerun-if-changed={}", layout.display());
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/twig/callables.rs");

    let layout = fs::read(&layout).unwrap();
    let env = Environment::new(Vec::new()).unwrap();
    let mut code = String::from(
        "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod frame_layout {\n",
    );
    for (name, child) in FRAME_CHILDREN {
        let mut sources = vec![(FRAME_LAYOUT.as_bytes().to_vec(), layout.clone())];
        if let Some(child) = child {
            sources.push((b"child.html.twig".to_vec(), child.as_bytes().to_vec()));
        }
        let module = compiler::compile_set_with(&env, &sources, &[], false)
            .unwrap_or_else(|e| panic!("{e}"));
        writeln!(code, "pub mod {name} {{\n{module}\n}}").unwrap();
    }
    code.push_str("}\n");
    code.push_str(&kernel_module(root));

    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
