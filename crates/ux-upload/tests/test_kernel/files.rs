//! The files that the test kernels read: the templates and the files of
//! the vendor directory, and the versions of the packages.
//!
//! Upstream: none

use std::path::Path;
use std::sync::{LazyLock, Once};
use std::{env, fs, process};

use serde_json::Value as Json;
use symfony_config::composer;
use symfony_dependency_injection::recorded_classes;
use symfony_finder::fs::realpath;
use symfony_framework_bundle::resources::config::php_files as framework_php_files;
use symfony_twig_bridge::service::register_templates;

use super::strings;
use crate::fixtures::profile_type;
use crate::generated;

/// The recording.
pub static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
pub static ROOT: LazyLock<String> = LazyLock::new(|| {
    let directory = env::temp_dir().join(format!("symfony-ux-upload-kernel-{}", process::id()));
    fs::create_dir_all(&directory).expect("root");
    let real = realpath(directory.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The package, which is the project of the kernels.
pub fn project_dir() -> String {
    format!("{}/package", *ROOT)
}

fn write(path: &str, contents: &str) {
    let path = Path::new(path);
    fs::create_dir_all(path.parent().expect("a directory")).expect("a directory");
    fs::write(path, contents).expect("a file");
}

/// `vendor/composer/installed.php` of the recorded install, the files of
/// the packages and the templates.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let versions = recorded_classes::installed_versions(&DATA["versions"]);
        composer::set_installed_versions(versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())));
        composer::set_dev_requirements(strings(&DATA["dev"]));
        // The vendor directory of the translator's XLIFF loader.
        let vendor = format!("{}/vendor", *ROOT);
        write(&format!("{vendor}/composer/installed.json"), "{}");
        composer::set_autoloader_vendors([vendor.into_bytes()]);
        // The service files of FrameworkBundle are on disk in PHP's install.
        drop(framework_php_files());
        validator_files();
        vendor_translations();
        templates();
        profile_type::declare();
    });
}

/// The files of the constraint validators, empty: `validator.php` finds the
/// services by their files.
fn validator_files() {
    const DIRECTORY: &str = "ROOT/vendor/symfony/validator/Constraints/";
    let classes = DATA["classes"].as_array().expect("classes");
    for file in classes.iter().filter_map(|class| class["file"].as_str()) {
        if file.starts_with(DIRECTORY) {
            write(&file.replace("ROOT", &ROOT), "");
        }
    }
}

/// The translation files of the components: the English ones with their
/// contents, the others empty (the tests read only the locale `en`).
fn vendor_translations() {
    let files = DATA["vendor_translations"].as_object().expect("files");
    for (file, contents) in files {
        write(
            &file.replace("ROOT", &ROOT),
            contents.as_str().expect("contents"),
        );
    }
}

/// The compiled templates, with their files in the directories of the
/// kernels, where the loader of Twig looks for them.
fn templates() {
    for (name, _, _, source) in generated::fixtures::TEMPLATES {
        let name = String::from_utf8_lossy(name);
        let source = String::from_utf8_lossy(source);
        if name.starts_with('@') {
            continue;
        }
        for directory in ["tests/Fixtures/templates", "tests/Rendering/templates"] {
            write(&format!("{}/{directory}/{name}", project_dir()), &source);
        }
    }
    register_templates("ux-upload kernel", || generated::fixtures::TEMPLATES);
}
