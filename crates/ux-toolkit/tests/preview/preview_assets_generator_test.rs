//! Upstream: symfony/ux-toolkit tests/Preview/PreviewAssetsGeneratorTest.php

use std::fs;
use std::time::{Duration, UNIX_EPOCH};

use rstest::{fixture, rstest};
use symfony_asset_mapper::import_map::RemotePackageStorage;
use symfony_filesystem::php::touch;
use symfony_filesystem::{Filesystem, MirrorOptions, Path};
use symfony_ux_toolkit::kit::{Kit, KitFactory, KitSynchronizer};
use symfony_ux_toolkit::preview::PreviewAssetsGenerator;
use symfony_ux_toolkit::recipe::RecipeSynchronizer;
use tempfile::TempDir;

use crate::support::fixture_kit_path;

/// The `setUp()` work directory, canonical, removed by `tearDown()`.
struct WorkDir {
    _temp: TempDir,
    path: String,
}

impl WorkDir {
    fn copy_fixture_kit(&self, kit_name: &str) -> Kit {
        let kit_dir = format!("{}/kits/{kit_name}", self.path);
        Filesystem::new()
            .mirror(
                fixture_kit_path(kit_name).as_bytes(),
                kit_dir.as_bytes(),
                None,
                MirrorOptions::default(),
            )
            .unwrap();
        KitFactory::new(
            Filesystem::new(),
            KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
        )
        .create_kit_from_absolute_path(&kit_dir)
        .unwrap()
    }

    fn output(&self) -> String {
        format!("{}/output", self.path)
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(format!("{}/output/{file}", self.path)).unwrap()
    }
}

#[fixture]
fn work_dir() -> WorkDir {
    let temp = tempfile::Builder::new()
        .prefix("ux_toolkit_preview_")
        .tempdir()
        .unwrap();
    let path = Path::canonicalize(temp.path().to_str().unwrap().as_bytes()).unwrap();
    WorkDir {
        _temp: temp,
        path: String::from_utf8(path).unwrap(),
    }
}

fn create_generator() -> PreviewAssetsGenerator {
    PreviewAssetsGenerator::new(
        Box::new(RemotePackageStorage::new("/project/assets/vendor")),
        Filesystem::new(),
    )
}

#[rstest]
fn testGeneratesTailwindEntryFromImportmapDependencies(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");

    create_generator()
        .generate("preview", &kit, &work_dir.output())
        .unwrap();

    let dir = &work_dir.path;
    let expected = format!(
        "@import \"tailwindcss\";
@import \"/project/assets/vendor/tw-animate-css/dist/tw-animate.css\";
@import \"/project/assets/vendor/widget-lib/dist/widget.css\";
@import \"{dir}/kits/preview/kit.css\";
@source \"/project/assets/vendor/flowbite\";
@source \"{dir}/kits/preview\";
"
    );
    assert_eq!(work_dir.read("ux-toolkit-preview.css"), expected);
}

#[rstest]
fn testGeneratesJavaScriptEntrypointRegisteringControllersInPathOrder(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");

    create_generator()
        .generate("preview", &kit, &work_dir.output())
        .unwrap();

    let expected = r#"import "./ux-toolkit-preview.css";
import "../kits/preview/kit.js";
import { Application } from "@hotwired/stimulus";
import controller0 from "../kits/preview/other/assets/controllers/widget_controller.js";
import controller1 from "../kits/preview/widget/assets/controllers/date_picker_controller.js";
import controller2 from "../kits/preview/widget/assets/controllers/widget_controller.js";

const app = Application.start();
app.register("widget", controller0);
app.register("date-picker", controller1);
app.register("widget", controller2);
"#;
    assert_eq!(work_dir.read("ux-toolkit-preview.js"), expected);
}

#[rstest]
fn testKitWithoutStylesheetImportsItsCssPackagesFromItsEntrypoint(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview-plain");

    let files = create_generator()
        .generate("preview-plain", &kit, &work_dir.output())
        .unwrap();

    let expected = r#"import "bootstrap/dist/css/bootstrap.min.css";
import { Application } from "@hotwired/stimulus";

const app = Application.start();
"#;
    assert_eq!(work_dir.read("ux-toolkit-preview-plain.js"), expected);
    assert_eq!(
        files,
        [format!("{}/ux-toolkit-preview-plain.js", work_dir.output())]
    );
}

#[rstest]
fn testNamesTheGeneratedFilesAfterTheGivenKitName(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");

    let files = create_generator()
        .generate("acme", &kit, &work_dir.output())
        .unwrap();

    let output = work_dir.output();
    assert_eq!(
        files,
        [
            format!("{output}/ux-toolkit-acme.js"),
            format!("{output}/ux-toolkit-acme.css")
        ]
    );
}

#[rstest]
fn testDoesNotRewriteUnchangedFiles(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");
    let generator = create_generator();
    generator
        .generate("preview", &kit, &work_dir.output())
        .unwrap();
    let script = format!("{}/ux-toolkit-preview.js", work_dir.output());
    assert!(touch(script.as_bytes(), 1_000_000_000).value);

    generator
        .generate("preview", &kit, &work_dir.output())
        .unwrap();

    assert_eq!(
        fs::metadata(&script).unwrap().modified().unwrap(),
        UNIX_EPOCH + Duration::from_secs(1_000_000_000)
    );
}

#[rstest]
fn testGeneratesEvenWhenImportmapPackagesAreNotDownloadedYet(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");
    let generator = PreviewAssetsGenerator::new(
        Box::new(RemotePackageStorage::new(format!(
            "{}/missing-vendor",
            work_dir.path
        ))),
        Filesystem::new(),
    );

    generator
        .generate("preview", &kit, &work_dir.output())
        .unwrap();

    assert!(
        fs::metadata(format!("{}/ux-toolkit-preview.css", work_dir.output()))
            .unwrap()
            .is_file()
    );
}
