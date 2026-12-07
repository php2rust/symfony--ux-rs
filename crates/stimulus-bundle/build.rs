//! Compiles the test templates with `twig::compiler`, as a Twig cache
//! would hold them, into `templates.rs`: `TEMPLATES`, each recorded
//! template (`tests/data/stimulus_bundle.json`, recorded by
//! `oracle/recorders/stimulus_bundle.php`) compiled in an environment with
//! the extension's callables (`strict_variables`), or why it did not
//! compile.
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
    reason = "twig's Environment takes its extensions and loader as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::{env, fs};

use php_value::base64;
use serde_json::Value as Json;
use twig::extension::Extension;
use twig::{Environment, EnvironmentOptions, TwigCallable, compiler};

#[path = "src/twig/callables.rs"]
mod callables;

fn decode(json: &Json) -> Vec<u8> {
    base64::decode(json.as_str().expect("base64").as_bytes())
}

fn byte_lit(bytes: &[u8]) -> String {
    let mut out = String::from("b\"");
    for &b in bytes {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from(b)),
            _ => {
                let _ = write!(out, "\\x{b:02x}");
            }
        }
    }
    out.push('"');
    out
}

/// `StimulusTwigExtension` as the compiler sees it: its callables.
struct StimulusTwigExtension;

impl Extension for StimulusTwigExtension {
    fn name(&self) -> &'static str {
        "Symfony\\UX\\StimulusBundle\\Twig\\StimulusTwigExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        callables::filters()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        callables::functions()
    }
}

/// An environment with the extension's callables, as the recorder
/// makes it (`strict_variables`).
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment() -> Environment {
    let options = EnvironmentOptions {
        strict_variables: true,
        ..EnvironmentOptions::default()
    };
    let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(StimulusTwigExtension)];
    Environment::with_options(extensions, options).unwrap()
}

fn main() {
    let data = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/stimulus_bundle.json"
    );
    println!("cargo:rerun-if-changed={data}");
    println!("cargo:rerun-if-changed=src/twig/callables.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let records: Json = serde_json::from_str(&fs::read_to_string(data).unwrap()).unwrap();

    let mut modules = String::new();
    let mut code = String::from(
        "/// The compiled templates of each recorded case, or why they did not compile.
pub static TEMPLATES: &[Result<&[::twig::loader::CompiledEntry], &[u8]>] = &[
",
    );
    for (i, record) in records["templates"].as_array().unwrap().iter().enumerate() {
        let templates = vec![(b"index.twig".to_vec(), decode(&record["template"]))];
        let env = environment();
        match compiler::compile_set(&env, &templates) {
            Ok(module) => {
                let _ = writeln!(
                    modules,
                    "#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
pub mod t{i} {{
{module}
}}"
                );
                let _ = writeln!(code, "    Ok(t{i}::TEMPLATES),");
            }
            Err(e) => {
                let mut text = e.class().as_bytes().to_vec();
                text.extend_from_slice(b": ");
                text.extend_from_slice(e.message());
                let _ = writeln!(code, "    Err({}),", byte_lit(&text));
            }
        }
    }
    code.push_str("];\n");
    code.push_str(&modules);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
