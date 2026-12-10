//! Replays `data/kernel.json` (`scripts/record.sh ux-icons-kernel`):
//! upstream's `tests/Fixtures/TestKernel.php` (`FrameworkBundle`,
//! `TwigBundle`, `TwigComponentBundle` and `UXIconsBundle`), built by PHP
//! in the test environment with debug, on the install `composer install`
//! gives in symfony/ux-icons (`oracle/kernel/composer.json`). The kernel
//! here builds and compiles its container on the class registry PHP's
//! autoloader gave (every class PHP declared), and the compiled container
//! must dump to the same XML.
//!
//! Upstream: symfony/ux-icons tests/Fixtures/TestKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the kernel API shares bundles and the class registry (Arc), as PHP shares objects"
)]

use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};
use std::{env, fs, process};

use php_value::{PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_config::composer;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleClasses, BundleInterface};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::{env_var_classes, recorded_classes, service_locator};
use symfony_dotenv::Globals;
use symfony_event_dispatcher::dependency_injection::register_classes as event_dispatcher_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_http_client::dependency_injection::register_classes as http_client_classes;
use symfony_http_kernel::kernel::{Kernel, KernelMethods as _};
use symfony_mime::dependency_injection::register_classes as mime_classes;
use symfony_property_info::dependency_injection::register_classes as property_info_classes;
use symfony_twig_bundle::TwigBundle;
use symfony_ux_icons::ux_icons_bundle::UXIconsBundle;
use symfony_ux_twig_component::twig_component_bundle::TwigComponentBundle;

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = env::temp_dir().join(format!("symfony-ux-icons-kernel-{}", process::id()));
    fs::create_dir_all(&dir).expect("root");
    let real = realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it (the package's copy),
/// which the recording writes as `ROOT/project`. The kernel here has the
/// same one: the cache pools' namespaces hash it (`cache.prefix.seed`).
const PHP_PROJECT_DIR: &str = "/tmp/ux-icons";

/// Makes `tests/Fixtures/templates` in [`PHP_PROJECT_DIR`], from this
/// crate's `tests/fixtures/templates`: `TwigBundle` adds its loader path
/// only if the directory exists.
fn project_dir() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/templates");
    let to = Path::new(PHP_PROJECT_DIR).join("tests/Fixtures/templates");
    fs::create_dir_all(&to).expect("templates");
    for entry in fs::read_dir(from).expect("fixtures") {
        let entry = entry.expect("fixture");
        fs::copy(entry.path(), to.join(entry.file_name())).expect("copy");
    }
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes the bundles create by class and of the run-time classes.
fn classes() -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    event_dispatcher_classes(&mut registry);
    symfony_console_dependency_injection::register_classes(&mut registry);
    env_var_classes::register_classes(&mut registry);
    service_locator::register_classes(&mut registry);
    http_client_classes(&mut registry);
    symfony_twig_bundle::register_classes(&mut registry);
    symfony_ux_twig_component::register_classes(&mut registry);
    mime_classes(&mut registry);
    property_info_classes(&mut registry);
    registry
}

/// `vendor/composer/installed.php` of the recorded install: the
/// versions, and the packages only the root's require-dev reaches (so
/// `willBeAvailable()` leaves out symfony/console's and asset-mapper's
/// services, as in upstream's own install).
fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
    let dev = DATA["dev"].as_array().expect("dev");
    composer::set_dev_requirements(dev.iter().filter_map(Json::as_str));
}

/// `final class TestKernel extends Kernel { use MicroKernelTrait; }`.
struct TestKernel {
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for TestKernel {
    fn class(&self) -> &'static str {
        "Symfony\\UX\\Icons\\Tests\\Fixtures\\TestKernel"
    }

    /// PHP finds the package's root (its `composer.json`) from the
    /// kernel's file.
    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(TwigBundle::new()),
            Arc::new(TwigComponentBundle::new()),
            // The root package of upstream's install.
            Arc::new(UXIconsBundle::at(PHP_PROJECT_DIR)),
        ])
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container.extension(
            "framework",
            php_array![
                "secret" => "S3CRET",
                "test" => true,
                "router" => php_array!["utf8" => true],
                "secrets" => false,
                "http_method_override" => false,
                "php_errors" => php_array!["log" => true],
                "property_access" => true,
                "http_client" => true,
                // self::VERSION_ID >= 60200
                "handle_all_throwables" => true,
                // self::VERSION_ID >= 70300
                "property_info" => php_array!["with_constructor_extractor" => false],
            ],
            false,
        )?;

        container.extension(
            "twig",
            php_array!["default_path" => format!("{PHP_PROJECT_DIR}/tests/Fixtures/templates")],
            false,
        )?;

        container.extension(
            "twig_component",
            php_array![
                "defaults" => PhpArray::new(),
                "anonymous_template_directory" => "components",
            ],
            false,
        )?;

        container.extension(
            "ux_icons",
            php_array![
                "icon_dir" => "%kernel.project_dir%/tests/Fixtures/icons",
                "aliases" => php_array![
                    "foo" => "lucide:circle",
                    "bar" => "lu:circle-off",
                ],
                "icon_sets" => php_array![
                    "fla" => php_array![
                        "path" => "%kernel.project_dir%/tests/Fixtures/images/flags",
                    ],
                    "lu" => php_array![
                        "alias" => "lucide",
                    ],
                ],
            ],
            false,
        )?;

        let services = container.services()?;
        services.set(Some("logger"), Some("Psr\\Log\\NullLogger"))?;
        services
            .set(
                Some("Symfony\\UX\\Icons\\Tests\\Util\\InMemoryIconFinder"),
                None,
            )?
            .args(PhpArray::list([Value::Array(PhpArray::list([
                Value::from("lucide:mail"),
            ]))]))?
            .autoconfigure(true)?;
        let _ = services
            .alias("test.ux_icons.cache", ".ux_icons.cache")?
            .public();
        Ok(())
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    install();
    project_dir();

    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(MicroKernel::new(TestKernel {
            classes: Arc::new(classes()),
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let xml = {
        let mut container = container.lock().unwrap();
        container.compile(false).unwrap();
        let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
        drop(container);
        xml
    };
    // The port reads the packages' own files from `vendor://`.
    let xml = xml
        .to_string_lossy()
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    let expected = DATA["container"].as_str().expect("container");
    if xml != expected {
        let diff = diff_lines(expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
}

/// The lines only one side has, `-` for PHP's and `+` for ours (first 80).
fn diff_lines(expected: &str, actual: &str) -> Vec<String> {
    let expected: Vec<&str> = expected.lines().collect();
    let actual: Vec<&str> = actual.lines().collect();
    let mut out = Vec::new();
    for line in &expected {
        if !actual.contains(line) {
            out.push(format!("- {line}"));
        }
    }
    for line in &actual {
        if !expected.contains(line) {
            out.push(format!("+ {line}"));
        }
    }
    out.truncate(80);
    out
}
