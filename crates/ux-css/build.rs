//! Compiles the templates that the tests render, as the build script of an
//! application compiles its own: `tests/fixtures/templates.json` gives
//! each set of templates with its `ux_css` configuration. The environment
//! has the options of the test kernel's `twig` service (`debug` and
//! `strict_variables` true, `autoescape` `'name'`), html-extra's
//! `HtmlExtension`, ux-twig-component's `ComponentExtension` and
//! `ComponentLexer`, and this package's `CssExtension`.
//!
//! A build script cannot depend on its own crate, so the modules that it
//! needs are a part of it.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    reason = "build script: a panic is a build failure"
)]
#![allow(
    unreachable_pub,
    clippy::redundant_pub_crate,
    reason = "the modules of the crate are private to the build script"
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
use ::twig::extension::sandbox::SandboxExtension;
use ::twig::sandbox::SecurityPolicy;
use ::twig::{Environment, EnvironmentOptions, compiler};
use php_value::json::decode_assoc;
use php_value::{PhpArray, Value};
use twig_html_extra::HtmlExtension;

#[path = "src"]
#[allow(dead_code, reason = "the build script only compiles templates")]
mod css {
    pub mod engine;
    pub mod exception;
    pub mod php;
    pub mod preg;
    pub mod resources;
    pub mod validation;

    pub mod dependency_injection {
        pub mod panda_config_converter;
    }

    pub mod twig {
        pub(crate) mod constant;
        pub mod css_callables;
        pub mod css_expression;
        pub mod css_extension;
        pub mod css_node_visitor;
        pub mod css_syntax_error;
        pub mod cva_expression;
    }
}

#[path = "../ux-twig-component/src/twig"]
#[allow(dead_code, reason = "the build script only compiles templates")]
mod component {
    pub mod callables;
    pub mod component_extension;
    pub mod component_lexer;
    pub mod component_node;
    pub mod component_token_parser;
    pub mod props_node;
    pub mod props_token_parser;
    pub mod twig_pre_lexer;
}

/// The modules as the two crates name them (`crate::...`).
use css::{dependency_injection, engine, exception, php, preg, resources, validation};

mod twig {
    pub use super::component::*;
    pub(crate) use super::css::twig::constant;
    pub use super::css::twig::*;
}

/// `$array[$key]`, as an array.
fn array(array: &PhpArray, key: &str) -> PhpArray {
    array
        .get(&key.into())
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn bytes(value: &Value) -> Vec<u8> {
    value.as_string().unwrap().as_bytes().to_vec()
}

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment(config: &PhpArray, has_sandbox: bool) -> Environment {
    let css = css::twig::css_extension::CssExtension::from_config(config).unwrap();
    let mut extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(css)];
    if has_sandbox {
        let policy = SecurityPolicy::new(&[], &["escape"], &[], &[], &["css"], &[]);
        extensions.push(Rc::new(SandboxExtension::new(Rc::new(policy), true, None)));
        return Environment::new(extensions).unwrap();
    }
    extensions.push(Rc::new(HtmlExtension::new(None)));
    extensions.push(Rc::new(
        component::component_extension::ComponentExtension::default(),
    ));
    let options = EnvironmentOptions {
        debug: true,
        strict_variables: true,
        autoescape: Autoescape::Name,
        ..EnvironmentOptions::default()
    };
    let mut env = Environment::with_options(extensions, options).unwrap();
    let lexer = component::component_lexer::ComponentLexer::lexer(&env);
    env.set_lexer(lexer);
    env
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = root.join("tests/fixtures/templates.json");
    println!("cargo:rerun-if-changed={}", file.display());
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=resources");
    println!("cargo:rerun-if-changed=../ux-twig-component/src/twig");
    println!("cargo:rerun-if-changed=build.rs");

    let sets = decode_assoc(&fs::read(&file).unwrap(), 512, false).unwrap();
    for (name, set) in sets.as_array().unwrap() {
        let name = String::from_utf8(name.bytes().into_owned()).unwrap();
        let set = set.as_array().unwrap();
        let env = environment(
            &array(set, "config"),
            set.get(&"sandbox".into()).is_some_and(Value::is_truthy),
        );
        let files: Vec<_> = array(set, "files")
            .iter()
            .map(|(name, code)| (name.bytes().into_owned(), bytes(code)))
            .collect();
        let strings: Vec<_> = array(set, "strings")
            .values()
            .map(|code| (None, bytes(code)))
            .collect();
        let module = compiler::compile_set_with(&env, &files, &strings, false)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let out = Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{name}_templates.rs"));
        fs::write(out, module).unwrap();
    }
}
