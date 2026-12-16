//! Compiles the package's templates (`templates/`, the `@Autocomplete`
//! namespace) and the test kernel's (`tests/fixtures/templates`) with
//! `twig::compiler`, as a Twig cache would hold them, into
//! `templates.rs`: the module `fixtures`, whose `TEMPLATES` the tests
//! load. The environment has the extensions and options the templates
//! need in upstream's test kernel (tests/Fixtures/Kernel.php): twig-bridge's `FormExtension` and
//! `TranslationExtension` (`strict_variables`, `debug`; `TwigBundle`'s
//! `autoescape` is `name`).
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

use symfony_twig_bridge::extension::form_extension::definition as form_definition;
use symfony_twig_bridge::extension::translation_extension::definition as translation_definition;
use twig::compiler::Compiler;
use twig::extension::Extension;
use twig::token_parser::TokenParser;
use twig::{Autoescape, Environment, EnvironmentOptions, TwigCallable, compiler};

/// The `.twig` files under `dir`, as `(prefix + name, code)`.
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

/// twig-bridge's `FormExtension`, as the compiler sees it.
struct FormExtension;

impl Extension for FormExtension {
    fn name(&self) -> &'static str {
        form_definition::CLASS
    }

    #[expect(
        clippy::disallowed_types,
        reason = "twig's Extension trait shares token parsers (Rc)"
    )]
    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        form_definition::token_parsers()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        form_definition::functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        form_definition::filters()
    }

    fn tests(&self) -> Vec<TwigCallable> {
        form_definition::tests()
    }

    fn compile_statement(
        &self,
        compiler: &mut Compiler<'_>,
        node: &twig::Node,
    ) -> Result<(), twig::Error> {
        form_definition::compile_statement(compiler, node)
    }
}

/// twig-bridge's `TranslationExtension`, as the compiler sees it.
struct TranslationExtension;

impl Extension for TranslationExtension {
    fn name(&self) -> &'static str {
        translation_definition::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        translation_definition::functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        translation_definition::filters()
    }
}

/// An environment with the test kernel's extensions and options.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn environment() -> Environment {
    let extensions: Vec<Rc<dyn Extension>> =
        vec![Rc::new(FormExtension), Rc::new(TranslationExtension)];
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
    let dir = root.join("tests/fixtures/templates");
    let package = root.join("templates");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", package.display());
    println!("cargo:rerun-if-changed=build.rs");

    let mut sources = Vec::new();
    templates(&dir, "", &mut sources);
    templates(&package, "@Autocomplete/", &mut sources);
    let module = compiler::compile_set_with(&environment(), &sources, &[], true)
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
