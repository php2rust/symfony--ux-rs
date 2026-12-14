//! Compiles the templates that the tests give to `createTemplate()`
//! (`tests/data/create_template.json`) with `twig::compiler`, as a Twig
//! cache would hold them, into `templates.rs`: the module `fixtures`,
//! whose `TEMPLATES` the tests load. The environment has the bundle's
//! Twig functions and the options of upstream's test kernel (`TwigBundle`
//! with debug: `strict_variables`, `autoescape` `name`).
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::any::Any;
use std::path::Path;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::{env, fs};

use twig::extension::Extension;
use twig::{Autoescape, Environment, EnvironmentOptions, TwigCallable, compiler};

#[path = "src/twig/callables.rs"]
mod callables;

/// `UXCalendarLinkExtension`, as the compiler sees it.
struct UxCalendarLinkExtension;

impl Extension for UxCalendarLinkExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\CalendarLink\\Twig\\UXCalendarLinkExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// An environment with the test kernel's extensions and options.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment() -> Environment {
    let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(UxCalendarLinkExtension)];
    let options = EnvironmentOptions {
        debug: true,
        strict_variables: true,
        autoescape: Autoescape::Name,
        ..EnvironmentOptions::default()
    };
    Environment::with_options(extensions, options).unwrap()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let strings_file = root.join("tests/data/create_template.json");
    println!("cargo:rerun-if-changed={}", strings_file.display());
    println!("cargo:rerun-if-changed=src/twig/callables.rs");
    println!("cargo:rerun-if-changed=build.rs");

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
    let module = compiler::compile_set_with(&environment(), &[], &strings, true)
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
