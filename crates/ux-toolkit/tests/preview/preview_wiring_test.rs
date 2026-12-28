//! Port of tests/Preview/PreviewWiringTest.php.
//!
//! Upstream: symfony/ux-toolkit tests/Preview/PreviewWiringTest.php

#![expect(
    clippy::significant_drop_tightening,
    reason = "a test case keeps the one-at-a-time lock until the test ends, when PHPUnit's tearDown() runs"
)]

use std::path::Path as StdPath;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, process};

use php_value::{PhpArray, Value, php_array};
use symfony_asset_mapper::AssetMapperInterface as _;
use symfony_asset_mapper::import_map::ImportMapConfig as _;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result;
use symfony_filesystem::{Filesystem, MirrorOptions, Path};
use symfony_finder::fs::realpath;
use symfony_framework_bundle::test::TestKernel;
use symfony_ux_toolkit::dependency_injection::asset_mapper_objects::{
    ImportMapConfigObject, SharedImportMapConfig,
};
use symfony_ux_toolkit::dependency_injection::service_objects::PreviewKitRegistryObject;
use tailwind_bundle::dependency_injection::service_objects::TailwindBuilderObject;

use crate::preview::preview_kernel::{asset_mapper, boot_kernel};
use crate::support::fixture_kit_path;
use crate::test_kernel::one_at_a_time;

/// The test case: `setUp()` makes the project directory, dropping it is
/// `tearDown()`.
struct Case {
    filesystem: Filesystem,
    project_dir: String,
    _one: MutexGuard<'static, ()>,
}

impl Case {
    fn set_up() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let one = one_at_a_time();
        let filesystem = Filesystem::new();
        // On the drive of the kits: relative imports cannot cross Windows drives.
        let var_dir = format!("{}/var", env!("CARGO_MANIFEST_DIR"));
        filesystem.mkdir(var_dir.as_bytes(), 0o777).unwrap();
        let project_dir = format!(
            "{var_dir}/preview_app_{}_{}",
            process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        filesystem.remove(&[project_dir.as_bytes()]).unwrap();
        filesystem
            .dump_file(
                format!("{project_dir}/assets/styles/app.css").as_bytes(),
                b"@import \"tailwindcss\";\n",
            )
            .unwrap();
        let real = realpath(project_dir.as_bytes()).unwrap();
        let project_dir = String::from_utf8(Path::canonicalize(&real).unwrap()).unwrap();
        Self {
            filesystem,
            project_dir,
            _one: one,
        }
    }

    fn boot_kernel(&self, preview: Value) -> TestKernel {
        self.try_boot_kernel(preview, true).expect("boot")
    }

    fn try_boot_kernel(&self, preview: Value, with_tailwind: bool) -> Result<TestKernel> {
        boot_kernel(&self.project_dir, preview, with_tailwind)
    }

    fn output_dir(&self) -> String {
        format!("{}/var/ux_toolkit/preview", self.project_dir)
    }

    fn mirror(&self, origin: &str, target: &str) {
        self.filesystem
            .mirror(
                origin.as_bytes(),
                format!("{}/{target}", self.project_dir).as_bytes(),
                None,
                MirrorOptions::default(),
            )
            .unwrap();
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = self.filesystem.remove(&[self.project_dir.as_bytes()]);
    }
}

/// `$container->get($id)`.
fn get(kernel: &TestKernel, id: &str) -> Value {
    kernel
        .get_container()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// `test.tailwind.builder`'s `getInputCssPaths()`, canonicalized.
fn tailwind_inputs(kernel: &TestKernel) -> Vec<String> {
    TailwindBuilderObject::of(&get(kernel, "test.tailwind.builder"))
        .unwrap()
        .get_input_css_paths()
        .iter()
        .map(|path| String::from_utf8(Path::canonicalize(path.as_bytes()).unwrap()).unwrap())
        .collect()
}

/// `test.importmap.config_reader`.
fn import_map_reader(kernel: &TestKernel) -> SharedImportMapConfig {
    ImportMapConfigObject::of(&get(kernel, "test.importmap.config_reader")).unwrap()
}

/// The previewed kits' names.
fn previewed_kits(kernel: &TestKernel) -> Vec<String> {
    PreviewKitRegistryObject::of(&get(kernel, "test.preview.kit_registry"))
        .unwrap()
        .get_kits()
        .unwrap()
        .into_iter()
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// The logical paths a mapped asset imports.
fn imported_paths(kernel: &TestKernel, logical_path: &str) -> Vec<String> {
    asset_mapper(&get(kernel, "test.asset_mapper"))
        .get_asset(logical_path.as_bytes())
        .unwrap()
        .unwrap()
        .java_script_imports()
        .into_iter()
        .map(|import| String::from_utf8(import.asset_logical_path).unwrap())
        .collect()
}

/// Whether `test.asset_mapper` maps `logical_path`.
fn is_mapped(kernel: &TestKernel, logical_path: &str) -> bool {
    asset_mapper(&get(kernel, "test.asset_mapper"))
        .get_asset(logical_path.as_bytes())
        .unwrap()
        .is_some()
}

/// `['kits' => [...]]`.
fn kits(kits: &[&str]) -> Value {
    Value::Array(php_array![
        "kits" => PhpArray::list(kits.iter().map(|kit| Value::from(*kit))),
    ])
}

fn exists(path: &str) -> bool {
    StdPath::new(path).exists()
}

#[test]
fn testGeneratesPreviewFilesForEveryLocalKitAtBoot() {
    let case = Case::set_up();
    case.boot_kernel(Value::Bool(true));

    let output_dir = case.output_dir();
    for kit_id in [
        "bootstrap",
        "common",
        "daisyui-5",
        "flowbite-4",
        "flowbite-5",
        "shadcn",
    ] {
        assert!(
            exists(&format!("{output_dir}/ux-toolkit-{kit_id}.js")),
            "The script of the kit \"{kit_id}\" is not generated at boot."
        );
    }
    assert!(
        !exists(&format!("{output_dir}/ux-toolkit-bootstrap.css")),
        "A stylesheet is generated for \"bootstrap\", which ships no \"kit.css\"."
    );
    assert!(
        fs::read_to_string(format!("{output_dir}/ux-toolkit-shadcn.css"))
            .unwrap()
            .contains("/assets/vendor/shadcn/dist/tailwind.css")
    );
    assert!(
        fs::read_to_string(format!("{output_dir}/ux-toolkit-flowbite-4.css"))
            .unwrap()
            .contains("/assets/vendor/flowbite/dist/flowbite.min.css")
    );
}

#[test]
fn testAppendsKitStylesheetsAfterTheApplicationTailwindInputs() {
    let case = Case::set_up();
    let kernel = case.boot_kernel(Value::Bool(true));

    let inputs = tailwind_inputs(&kernel);

    let output_dir = case.output_dir();
    assert_eq!(
        vec![
            format!("{}/assets/styles/app.css", case.project_dir),
            format!("{output_dir}/ux-toolkit-common.css"),
            format!("{output_dir}/ux-toolkit-daisyui-5.css"),
            format!("{output_dir}/ux-toolkit-flowbite-4.css"),
            format!("{output_dir}/ux-toolkit-flowbite-5.css"),
            format!("{output_dir}/ux-toolkit-shadcn.css"),
        ],
        inputs
    );
}

#[test]
fn testExposesOneImportmapEntrypointPerKit() {
    let case = Case::set_up();
    let kernel = case.boot_kernel(Value::Bool(true));

    let entries = import_map_reader(&kernel).get_entries().unwrap();

    assert!(entries.has(b"ux-toolkit-shadcn"));
    assert!(entries.get(b"ux-toolkit-shadcn").unwrap().is_entrypoint);
}

#[test]
fn testMapsKitsAndGeneratedFilesInAssetMapper() {
    let case = Case::set_up();
    let kernel = case.boot_kernel(Value::Bool(true));

    let imported_paths =
        imported_paths(&kernel, "@symfony/ux-toolkit/preview/ux-toolkit-shadcn.js");

    assert!(
        imported_paths.contains(
            &"@symfony/ux-toolkit/kits/shadcn/accordion/assets/controllers/accordion_controller.js"
                .to_owned()
        )
    );
    assert!(
        imported_paths.contains(&"@symfony/ux-toolkit/preview/ux-toolkit-shadcn.css".to_owned())
    );
}

#[test]
fn testRegistersNothingByDefault() {
    let case = Case::set_up();
    let kernel = case.boot_kernel(Value::Bool(false));

    assert!(
        !exists(&format!("{}/var/ux_toolkit", case.project_dir)),
        "Preview files are generated while the preview is disabled."
    );
    assert!(
        !import_map_reader(&kernel)
            .get_entries()
            .unwrap()
            .has(b"ux-toolkit-shadcn")
    );
    assert_eq!(1, tailwind_inputs(&kernel).len());
    assert!(
        !is_mapped(
            &kernel,
            "@symfony/ux-toolkit/kits/shadcn/accordion/assets/controllers/accordion_controller.js"
        ),
        "Kits are mapped while the preview is disabled."
    );
}

#[test]
fn testOnlyPublishesTheScriptsOfTheKits() {
    let case = Case::set_up();
    let preview = fixture_kit_path("preview");
    let kernel = case.boot_kernel(kits(&["shadcn", &preview]));

    let not_mapped = [
        "shadcn/manifest.json",
        "shadcn/INSTALL.md",
        "shadcn/button/README.md",
        "shadcn/button/templates/components/Button.html.twig",
        "preview/widget/manifest.json",
        "preview/widget/config/widget.yaml",
        "preview/widget/NOTES.txt",
        "preview/widget/tests/widget.spec.ts",
        "preview/widget/tests/screenshots/default-light.png",
        "preview/LICENSE",
        "shadcn/kit.css",
    ];
    let mapped = [
        "preview/kit.js",
        "preview/widget/assets/controllers/widget_controller.js",
    ];

    for path in not_mapped {
        assert!(
            !is_mapped(&kernel, &format!("@symfony/ux-toolkit/kits/{path}")),
            "Only the \".js\" files of a kit are mapped, but \"{path}\" is."
        );
    }
    for path in mapped {
        assert!(
            is_mapped(&kernel, &format!("@symfony/ux-toolkit/kits/{path}")),
            "The \".js\" files of a kit are mapped, but \"{path}\" is not."
        );
    }
}

#[test]
fn testPreviewsOnlyTheListedKits() {
    let case = Case::set_up();
    let kernel = case.boot_kernel(kits(&["shadcn"]));

    let output_dir = case.output_dir();
    assert_eq!(vec!["shadcn".to_owned()], previewed_kits(&kernel));
    assert_eq!(
        vec![
            format!("{}/assets/styles/app.css", case.project_dir),
            format!("{output_dir}/ux-toolkit-shadcn.css"),
        ],
        tailwind_inputs(&kernel)
    );
    assert!(
        !import_map_reader(&kernel)
            .get_entries()
            .unwrap()
            .has(b"ux-toolkit-flowbite-4")
    );
    assert!(
        !exists(&format!("{output_dir}/ux-toolkit-flowbite-4.js")),
        "A script is generated for \"flowbite-4\", which is not in the previewed kits."
    );
    assert!(
        !is_mapped(&kernel, "@symfony/ux-toolkit/kits/flowbite-4/kit.js"),
        "\"flowbite-4\" is mapped, but it is not in the previewed kits."
    );
}

#[test]
fn testPreviewsExternalKits() {
    let case = Case::set_up();
    let kernel = case.boot_kernel(kits(&[&fixture_kit_path("preview")]));

    let imported_paths =
        imported_paths(&kernel, "@symfony/ux-toolkit/preview/ux-toolkit-preview.js");

    assert!(
        imported_paths.contains(
            &"@symfony/ux-toolkit/kits/preview/widget/assets/controllers/widget_controller.js"
                .to_owned()
        )
    );
    assert!(tailwind_inputs(&kernel).contains(&format!(
        "{}/var/ux_toolkit/preview/ux-toolkit-preview.css",
        case.project_dir
    )));
    assert!(
        import_map_reader(&kernel)
            .get_entries()
            .unwrap()
            .has(b"ux-toolkit-preview")
    );
}

#[test]
fn testExposesLocalAndExternalKitsByName() {
    let case = Case::set_up();
    case.mirror(&fixture_kit_path("preview"), "kits/acme");

    let kernel = case.boot_kernel(kits(&["shadcn", "kits/acme"]));

    let registry =
        PreviewKitRegistryObject::of(&get(&kernel, "test.preview.kit_registry")).unwrap();
    let kits = registry.get_kits().unwrap();
    assert_eq!(
        vec!["shadcn", "acme"],
        kits.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );
    let (_, acme) = kits[1];
    assert_eq!(
        format!("{}/kits/acme", case.project_dir),
        String::from_utf8(Path::canonicalize(acme.absolute_path.as_bytes()).unwrap()).unwrap()
    );
}

#[test]
fn testPreviewsAKitWithTheImportmapEntriesAliasingItsPackages() {
    let case = Case::set_up();
    let project_dir = &case.project_dir;
    for (file, contents) in [
        ("assets/legacy/flowbite.js", "export default {};\n"),
        ("assets/legacy/tw-animate.css", "\n"),
        (
            "importmap.php",
            "<?php return array (
  'flowbite-legacy' => array (
    'path' => './assets/legacy/flowbite.js',
  ),
  'tw-animate-legacy.css' => array (
    'path' => './assets/legacy/tw-animate.css',
    'type' => 'css',
  ),
);",
        ),
    ] {
        case.filesystem
            .dump_file(
                format!("{project_dir}/{file}").as_bytes(),
                contents.as_bytes(),
            )
            .unwrap();
    }
    let kernel = case.boot_kernel(Value::Array(php_array![
        "kits" => php_array![fixture_kit_path("preview")],
        "importmap_aliases" => php_array!["preview" => php_array![
            "flowbite" => "flowbite-legacy",
            "tw-animate-css/dist/tw-animate.css" => "tw-animate-legacy.css",
        ]],
    ]));

    let asset = asset_mapper(&get(&kernel, "test.asset_mapper"))
        .get_asset(b"@symfony/ux-toolkit/kits/preview/kit.js")
        .unwrap()
        .unwrap();

    let imports: Vec<Vec<u8>> = asset
        .java_script_imports()
        .into_iter()
        .map(|import| import.import_name)
        .collect();
    assert_eq!(imports, [b"flowbite-legacy"]);
    let content = String::from_utf8(asset.content.clone().unwrap()).unwrap();
    assert!(content.contains("import 'flowbite-legacy';"), "{content}");
    let stylesheet =
        fs::read_to_string(format!("{}/ux-toolkit-preview.css", case.output_dir())).unwrap();
    for line in [
        format!("@import \"{project_dir}/assets/legacy/tw-animate.css\";"),
        format!("@source \"{project_dir}/assets/legacy\";"),
    ] {
        assert!(stylesheet.contains(&line), "{stylesheet}");
    }
}

#[test]
fn testRejectsAliasingThePackagesOfAKitNotPreviewed() {
    let case = Case::set_up();

    let preview = Value::Array(php_array![
        "kits" => php_array!["shadcn"],
        "importmap_aliases" => php_array!["flowbite-4" => php_array!["flowbite" => "flowbite-4"]],
    ]);
    let Err(error) = case.try_boot_kernel(preview, true) else {
        panic!("An InvalidArgumentException was expected.");
    };

    assert_eq!("InvalidArgumentException", error.class());
    assert!(error.message().contains(
        "Cannot alias the importmap packages of the kit \"flowbite-4\": it is not previewed."
    ));
}

#[test]
fn testRemovesThePreviewFilesOfKitsNoLongerPreviewed() {
    let case = Case::set_up();
    case.boot_kernel(kits(&["shadcn", "common"]));

    case.boot_kernel(kits(&["shadcn"]));

    assert!(
        exists(&format!("{}/ux-toolkit-shadcn.js", case.output_dir())),
        "The script of \"shadcn\", still previewed, is removed."
    );
    assert!(
        !exists(&format!("{}/ux-toolkit-common.js", case.output_dir())),
        "The script of \"common\", no longer previewed, is kept."
    );
}

#[test]
fn testResolvesParametersInTheConfiguration() {
    let case = Case::set_up();
    case.mirror(&fixture_kit_path("preview"), "kits/acme");

    let kernel = case.boot_kernel(Value::from("%kernel.debug%"));
    assert!(
        kernel
            .get_container()
            .unwrap()
            .has("test.preview.kit_registry")
    );

    let kernel = case.boot_kernel(kits(&["%kernel.project_dir%/kits/acme"]));
    assert_eq!(vec!["acme".to_owned()], previewed_kits(&kernel));
}

#[test]
fn testRejectsAnExternalKitNamedLikeAnotherPreviewedKit() {
    let case = Case::set_up();
    case.mirror(&fixture_kit_path("preview"), "forks/shadcn");

    let Err(error) = case.try_boot_kernel(kits(&["shadcn", "forks/shadcn"]), true) else {
        panic!("An InvalidArgumentException was expected.");
    };

    assert_eq!("InvalidArgumentException", error.class());
    assert!(error.message().contains("\"shadcn\""));
}

#[test]
fn testRejectsAnExternalKitWithoutManifest() {
    let case = Case::set_up();

    let Err(error) = case.try_boot_kernel(kits(&["assets"]), true) else {
        panic!("An InvalidArgumentException was expected.");
    };

    assert_eq!("InvalidArgumentException", error.class());
    assert!(error.message().contains("manifest.json"));
}

#[test]
fn testPreviewsKitsWithoutStylesheetWithoutTheTailwindBundle() {
    let case = Case::set_up();
    let kernel = case.try_boot_kernel(kits(&["bootstrap"]), false).unwrap();

    assert!(
        import_map_reader(&kernel)
            .get_entries()
            .unwrap()
            .has(b"ux-toolkit-bootstrap")
    );
}

#[test]
fn testRequiresTheTailwindBundle() {
    let case = Case::set_up();

    let Err(error) = case.try_boot_kernel(Value::Bool(true), false) else {
        panic!("A LogicException was expected.");
    };

    assert_eq!("LogicException", error.class());
    assert!(error.message().contains("symfonycasts/tailwind-bundle"));
}
