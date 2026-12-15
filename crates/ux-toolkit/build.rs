//! Compiles the bundle's Markdown templates (`templates/markdown`) with
//! `twig::compiler`, as a Twig cache would hold them, into
//! `templates.rs`: `MARKDOWN`, the `TEMPLATES` of a `CompiledArrayLoader`
//! that the Markdown tests give a default `Twig\Environment` (upstream's
//! tests add `templates/` to a `FilesystemLoader` as `@UXToolkit`).
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::path::Path;
use std::{env, fs};

use twig::{Environment, EnvironmentOptions, compiler};

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/markdown");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=build.rs");

    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| Path::new(name).extension().is_some_and(|ext| ext == "twig"))
        .collect();
    names.sort();
    let templates: Vec<(Vec<u8>, Vec<u8>)> = names
        .iter()
        .map(|name| {
            (
                format!("@UXToolkit/markdown/{name}").into_bytes(),
                fs::read(dir.join(name)).unwrap(),
            )
        })
        .collect();

    let env = Environment::with_options(Vec::new(), EnvironmentOptions::default()).unwrap();
    let module = compiler::compile_set(&env, &templates).unwrap();
    let code = format!(
        "/// The compiled `@UXToolkit/markdown` templates.\n#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod markdown {{\n{module}\n}}\n"
    );
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
