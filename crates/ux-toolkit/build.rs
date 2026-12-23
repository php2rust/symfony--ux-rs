//! Compiles the bundle's templates (`templates/`) with `twig::compiler`,
//! as a Twig cache would hold them, into `templates.rs`: the module
//! `markdown` (`templates/markdown`, for the default `Twig\Environment`
//! of the Markdown tests: upstream adds `templates/` to a
//! `FilesystemLoader` as `@UXToolkit`) and the module `kernel` (all of
//! them, with the test kernel's `strict_variables`), each with the
//! `TEMPLATES` of a `CompiledArrayLoader`; and the module `kits`: the
//! templates of the kits' recipes (one module per recipe, named by its
//! path in the recipe, as `KitContextRunner`'s filesystem loaders name
//! them) and the strings the tests give `createTemplate()`
//! (`tests/data/component_examples.json`), compiled with the Twig
//! extensions of the test kernel's `twig` service.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::{env, fs, thread};

use ::twig::environment::Autoescape;
use ::twig::extension::Extension;
use ::twig::{Environment, EnvironmentOptions, TwigCallable, compiler};
use symfony_twig_bridge::extension::translation_extension::definition as translation_definition;
use twig_tailwind_extra::tailwind_extension::TailwindExtension;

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
#[path = "tests/fixtures/security_twig_stub_callables.rs"]
mod security_twig_stub_callables;
#[path = "../ux-twig-component/src/twig/twig_pre_lexer.rs"]
mod twig_pre_lexer;
#[path = "../ux-icons/src/twig/callables.rs"]
mod ux_icons_callables;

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

/// An extension of the kernel's `twig` service, by its callables.
struct Callables {
    name: &'static str,
    filters: Vec<TwigCallable>,
    functions: Vec<TwigCallable>,
}

impl Extension for Callables {
    fn name(&self) -> &'static str {
        self.name
    }

    fn filters(&self) -> Vec<TwigCallable> {
        self.filters.clone()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        self.functions.clone()
    }
}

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

/// The test kernel's `twig` service, as far as the kits' templates use
/// it: the components (with their lexer), twig/html-extra,
/// twig/intl-extra, the Tailwind filters, `ux_icon`, `|trans` and
/// `SecurityTwigStubExtension`. `strict_variables` is `kernel.debug`, and
/// `TwigBundle`'s `autoescape` is `name`.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc<dyn Extension>, as PHP shares them"
)]
fn kernel_environment() -> Environment {
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(Callables {
            name: "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension",
            filters: translation_definition::filters(),
            functions: translation_definition::functions(),
        }),
        Rc::new(twig_html_extra::HtmlExtension::new(None)),
        Rc::new(twig_intl_extra::IntlExtension::new()),
        Rc::new(TailwindExtension),
        Rc::new(Callables {
            name: "Symfony\\UX\\Icons\\Twig\\UXIconExtension",
            filters: Vec::new(),
            functions: ux_icons_callables::functions(),
        }),
        Rc::new(twig::component_extension::ComponentExtension::default()),
        Rc::new(Callables {
            name: "Symfony\\UX\\Toolkit\\Tests\\Fixtures\\SecurityTwigStubExtension",
            filters: Vec::new(),
            functions: security_twig_stub_callables::functions(),
        }),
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

/// The `.twig` files under `dir`, named by their path from `base`.
fn twig_files(base: &Path, dir: &Path, out: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            twig_files(base, &path, out);
        } else if path.extension().is_some_and(|e| e == "twig") {
            let name = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}

/// The sorted subdirectories of `dir`.
fn dirs(dir: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The module `kits`: a module per recipe that has templates, the
/// strings, and `TEMPLATES`, every one of them.
fn kits_module(root: &Path) -> String {
    let kits = root.join("kits");
    let strings_file = root.join("tests/data/component_examples.json");
    println!("cargo:rerun-if-changed={}", kits.display());
    println!("cargo:rerun-if-changed={}", strings_file.display());
    println!("cargo:rerun-if-changed=tests/fixtures/security_twig_stub_callables.rs");
    println!("cargo:rerun-if-changed=../ux-twig-component/src/twig");
    println!("cargo:rerun-if-changed=../ux-icons/src/twig/callables.rs");

    let env = kernel_environment();
    let mut code = String::from(
        "/// The kits' templates and the tests' strings, for the test kernel's `twig` service.\n#[allow(warnings, clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]\npub mod kits {\n",
    );
    let mut sets = Vec::new();
    for kit in dirs(&kits) {
        for recipe in dirs(&kit) {
            let mut sources = Vec::new();
            twig_files(&recipe, &recipe, &mut sources);
            if sources.is_empty() {
                continue;
            }
            let module_name = format!(
                "{}__{}",
                kit.file_name().unwrap().to_string_lossy(),
                recipe.file_name().unwrap().to_string_lossy()
            )
            .replace('-', "_");
            let module = compiler::compile_set(&env, &sources)
                .unwrap_or_else(|e| panic!("{}: {e}", recipe.display()));
            write!(code, "pub mod r#{module_name} {{\n{module}\n}}\n").unwrap();
            sets.push(module_name);
        }
    }

    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&strings_file).unwrap()).unwrap();
    let mut strings: Vec<(Option<Vec<u8>>, Vec<u8>)> = json["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (None, s.as_str().unwrap().as_bytes().to_vec()))
        .collect();
    for case in json["cases"].as_array().unwrap() {
        strings.push((None, case[3].as_str().unwrap().as_bytes().to_vec()));
    }
    let module = compiler::compile_set_with(&env, &[], &strings, false)
        .unwrap_or_else(|e| panic!("strings: {e}"));
    write!(code, "pub mod strings {{\n{module}\n}}\n").unwrap();

    write!(
        code,
        "/// Every recipe's templates, in one list.\npub fn recipes() -> &'static [::twig::loader::CompiledEntry] {{\n    thread_local! {{\n        static ALL: &'static [::twig::loader::CompiledEntry] = Box::leak([{}].concat().into_boxed_slice());\n    }}\n    ALL.with(|all| *all)\n}}\n",
        sets.iter()
            .map(|s| format!("r#{s}::TEMPLATES"))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();
    code.push_str("}\n");
    code
}

/// The parser and the compiler recurse deeply, and Windows gives the main
/// thread 1 MB of stack.
fn main() {
    let compiler = thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(compile_templates)
        .unwrap();
    compiler.join().unwrap();
}

fn compile_templates() {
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
    code.push_str(&kits_module(Path::new(env!("CARGO_MANIFEST_DIR"))));
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs");
    fs::write(out, code).unwrap();
}
