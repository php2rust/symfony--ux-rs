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

use twig::extension::Extension;
use twig::util::callable_arguments::Parameter;
use twig::{Environment, EnvironmentOptions, TwigCallable, compiler};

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
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, format!("{lookup}{modules}")).unwrap();
}
