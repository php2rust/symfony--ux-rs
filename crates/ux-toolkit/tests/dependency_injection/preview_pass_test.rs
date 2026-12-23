//! Port of tests/DependencyInjection/PreviewPassTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/DependencyInjection/PreviewPassTest.php

use std::{env, fs, process};

use php_value::{PhpArray, Value, php_array};
use symfony_config::resource::{
    FileExistenceResource, FileResource, GlobResource, ResourceInterface,
};
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::definition::Definition;
use symfony_ux_toolkit::dependency_injection::preview_pass::PreviewPass;

use crate::support::fixture_kit_path;

/// `setUp()`: an output directory under the temporary one, removed when
/// dropped (`tearDown()`).
struct OutputDir(String);

impl OutputDir {
    fn new(test: &str) -> Self {
        Self(
            env::temp_dir()
                .join(format!("ux_toolkit_preview_pass_{}_{test}", process::id()))
                .to_string_lossy()
                .replace('\\', "/"),
        )
    }
}

impl Drop for OutputDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The fixture kit's directory with `/`, as `UXToolkitBundle` gives the
/// kits' directories to the pass on every system.
fn preview_kit_dir() -> String {
    fixture_kit_path("preview").replace('\\', "/")
}

/// `createContainer($tailwindInputs)`.
fn create_container(output_dir: &OutputDir, tailwind_inputs: Value) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter(".ux_toolkit.preview.output_dir", output_dir.0.as_str())
        .unwrap();
    container
        .set_parameter(
            ".ux_toolkit.preview.kit_dirs",
            php_array!["preview" => preview_kit_dir()],
        )
        .unwrap();
    let definitions = [
        (
            "tailwind.builder",
            PhpArray::list([Value::from("/project"), tailwind_inputs]),
        ),
        (
            "asset_mapper.importmap.config_reader",
            PhpArray::list([Value::from("/project/importmap.php"), Value::Null]),
        ),
        (
            ".ux_toolkit.preview.importmap_config_reader",
            PhpArray::list([Value::Null, Value::Null, Value::Null, Value::Null]),
        ),
        (
            ".ux_toolkit.preview.kit_registry",
            PhpArray::list([Value::Null, Value::Null]),
        ),
        (
            ".ux_toolkit.preview.cache_warmer",
            PhpArray::list([Value::Null, Value::Null, Value::Null, Value::Null]),
        ),
    ];
    for (id, arguments) in definitions {
        container
            .set_definition(id, Definition::new(None, arguments))
            .unwrap();
    }
    container
}

/// `array_map('strval', $container->getResources())`.
fn resources(container: &ContainerBuilder) -> Vec<Vec<u8>> {
    container
        .get_resources()
        .iter()
        .map(|resource| resource.to_string())
        .collect()
}

#[test]
fn testRebuildsTheContainerWhenAKitChanges() {
    let output_dir = OutputDir::new("kit_changes");
    let mut container = create_container(&output_dir, Value::Array(PhpArray::new()));

    PreviewPass.process(&mut container).unwrap();

    let kit_dir = preview_kit_dir();
    let resources = resources(&container);
    let file = |path: String| FileResource::new(path.as_bytes()).unwrap().to_string();
    let glob = |pattern: &[u8]| {
        GlobResource::new(kit_dir.as_bytes(), pattern, false, false, PhpArray::new())
            .unwrap()
            .to_string()
    };
    let exists = |path: String| FileExistenceResource::new(path.as_bytes()).to_string();
    assert!(resources.contains(&file(format!("{kit_dir}/manifest.json"))));
    assert!(resources.contains(&file(format!("{kit_dir}/widget/manifest.json"))));
    assert!(resources.contains(&file(format!("{kit_dir}/other/manifest.json"))));
    assert!(resources.contains(&glob(b"/*/manifest.json")));
    assert!(resources.contains(&exists(format!("{kit_dir}/kit.css"))));
    assert!(resources.contains(&exists(format!("{kit_dir}/kit.js"))));
    assert!(resources.contains(&glob(b"/*/assets/controllers/**/*_controller.js")));
}

#[test]
fn testRebuildsTheContainerWhenAGeneratedFileIsMissingWithoutCreatingAnyAtCompileTime() {
    let output_dir = OutputDir::new("generated_missing");
    let mut container = create_container(&output_dir, Value::Array(PhpArray::new()));

    PreviewPass.process(&mut container).unwrap();

    assert!(fs::metadata(&output_dir.0).is_err());
    let preview_files: Vec<_> = container
        .get_resources()
        .into_iter()
        .filter(|resource| {
            resource.class() == "Symfony\\UX\\Toolkit\\Preview\\PreviewFilesResource"
        })
        .collect();
    assert_eq!(1, preview_files.len());
    let fresh = |resource: &dyn ResourceInterface| {
        resource
            .as_self_checking()
            .expect("a SelfCheckingResourceInterface")
            .is_fresh(0)
            .unwrap()
    };
    assert!(!fresh(preview_files[0].as_ref()));

    fs::create_dir_all(&output_dir.0).unwrap();
    fs::write(format!("{}/ux-toolkit-preview.js", output_dir.0), "").unwrap();
    fs::write(format!("{}/ux-toolkit-preview.css", output_dir.0), "").unwrap();

    assert!(fresh(preview_files[0].as_ref()));
}

#[test]
fn testRequiresATailwindBundleWithSeveralInputs() {
    let output_dir = OutputDir::new("several_inputs");
    let mut container = create_container(&output_dir, Value::from("assets/styles/app.css"));

    let error = PreviewPass.process(&mut container).unwrap_err();

    assert!(error.instance_of("LogicException"), "{error}");
    assert!(
        error
            .message()
            .contains("\"symfonycasts/tailwind-bundle\" 0.6 or later"),
        "{error}"
    );
}
