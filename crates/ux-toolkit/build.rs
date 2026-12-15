//! Compiles the bundle's templates (`templates/`) with `twig::compiler`,
//! as a Twig cache would hold them, into `templates.rs`: the module
//! `markdown` (`templates/markdown`, for the default `Twig\Environment`
//! of the Markdown tests: upstream adds `templates/` to a
//! `FilesystemLoader` as `@UXToolkit`) and the module `kernel` (all of
//! them, with the test kernel's `strict_variables`), each with the
//! `TEMPLATES` of a `CompiledArrayLoader`.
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

/// The templates of `templates/<sub>`, named `@UXToolkit/<sub>/<file>`.
fn templates(sub: &str) -> Vec<(Vec<u8>, Vec<u8>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("templates")
        .join(sub);
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| Path::new(name).extension().is_some_and(|ext| ext == "twig"))
        .collect();
    names.sort();
    names
        .iter()
        .map(|name| {
            (
                format!("@UXToolkit/{sub}/{name}").into_bytes(),
                fs::read(dir.join(name)).unwrap(),
            )
        })
        .collect()
}

/// One compiled set as a module.
fn module(
    name: &str,
    doc: &str,
    options: EnvironmentOptions,
    templates: &[(Vec<u8>, Vec<u8>)],
) -> String {
    let env = Environment::with_options(Vec::new(), options).unwrap();
    let module = compiler::compile_set(&env, templates).unwrap();
    format!(
        "/// {doc}\n#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod {name} {{\n{module}\n}}\n"
    )
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let markdown = templates("markdown");
    let mut kernel = templates("doc");
    kernel.extend(markdown.iter().cloned());

    let mut code = module(
        "markdown",
        "The `@UXToolkit/markdown` templates, for a default `Twig\\Environment`.",
        EnvironmentOptions::default(),
        &markdown,
    );
    // The test kernel's `twig` service: `strict_variables` is `kernel.debug`.
    code.push_str(&module(
        "kernel",
        "The bundle's templates, for the test kernel's `twig` service.",
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
        &kernel,
    ));
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
