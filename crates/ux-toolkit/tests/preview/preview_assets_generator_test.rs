//! Upstream: symfony/ux-toolkit tests/Preview/PreviewAssetsGeneratorTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the importmap reader takes its storage as an Arc"
)]

use std::fs;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use rstest::{fixture, rstest};
use symfony_asset_mapper::import_map::{ImportMapConfigReader, RemotePackageStorage};
use symfony_filesystem::php::touch;
use symfony_filesystem::{Filesystem, MirrorOptions, Path};
use symfony_ux_toolkit::kit::{Kit, KitFactory, KitSynchronizer};
use symfony_ux_toolkit::preview::{ImportMapAliases, PreviewAssetsGenerator};
use symfony_ux_toolkit::recipe::RecipeSynchronizer;
use tempfile::TempDir;

use crate::support::{assert_error, fixture_kit_path};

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

/// `createGenerator($importMapAliases)`, with the packages in `vendor_dir`.
fn generator_in(
    work_dir: &WorkDir,
    vendor_dir: &str,
    import_map_aliases: ImportMapAliases,
) -> PreviewAssetsGenerator {
    PreviewAssetsGenerator::new(
        Box::new(RemotePackageStorage::new(vendor_dir)),
        Filesystem::new(),
        Box::new(ImportMapConfigReader::new(
            format!("{}/importmap.php", work_dir.path),
            Arc::new(RemotePackageStorage::new(vendor_dir)),
        )),
        import_map_aliases,
    )
}

fn create_generator(work_dir: &WorkDir) -> PreviewAssetsGenerator {
    generator_in(work_dir, "/project/assets/vendor", ImportMapAliases::new())
}

/// A generator with the aliases `[$package => $entry]` of one kit.
fn aliasing_generator(
    work_dir: &WorkDir,
    kit_name: &str,
    aliases: &[(&str, &str)],
) -> PreviewAssetsGenerator {
    let aliases = aliases
        .iter()
        .map(|(package, entry)| ((*package).to_owned(), (*entry).to_owned()))
        .collect();
    generator_in(
        work_dir,
        "/project/assets/vendor",
        ImportMapAliases::from([(kit_name.to_owned(), aliases)]),
    )
}

#[rstest]
fn testGeneratesTailwindEntryFromImportmapDependencies(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");

    create_generator(&work_dir)
        .generate("preview", &kit, &work_dir.output())
        .unwrap();

    let dir = &work_dir.path;
    let expected = format!(
        "@layer theme, base, components, utilities;
@import \"tailwindcss/theme.css\" layer(theme);
@import \"tailwindcss/preflight.css\" layer(base);
@import \"/project/assets/vendor/tw-animate-css/dist/tw-animate.css\";
@import \"/project/assets/vendor/widget-lib/dist/widget.css\";
@import \"tailwindcss/utilities.css\" layer(utilities);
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

    create_generator(&work_dir)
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

    let files = create_generator(&work_dir)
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

    let files = create_generator(&work_dir)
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
    let generator = create_generator(&work_dir);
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
    let generator = generator_in(
        &work_dir,
        &format!("{}/missing-vendor", work_dir.path),
        ImportMapAliases::new(),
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

#[rstest]
fn testReadsTheFilesOfTheImportmapEntriesAliasingThePackagesOfTheKit(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");
    fs::write(
        format!("{}/importmap.php", work_dir.path),
        "<?php return array (
  'flowbite-4' => array (
    'version' => '4.0.2',
    'package_specifier' => 'flowbite/lib/esm/index.js',
  ),
  'widget-lib-legacy.css' => array (
    'path' => './assets/legacy/widget.css',
    'type' => 'css',
  ),
);",
    )
    .unwrap();
    let generator = aliasing_generator(
        &work_dir,
        "preview",
        &[
            ("flowbite", "flowbite-4"),
            ("widget-lib/dist/widget.css", "widget-lib-legacy.css"),
        ],
    );

    generator
        .generate("preview", &kit, &work_dir.output())
        .unwrap();

    let dir = &work_dir.path;
    let expected = format!(
        "@layer theme, base, components, utilities;
@import \"tailwindcss/theme.css\" layer(theme);
@import \"tailwindcss/preflight.css\" layer(base);
@import \"/project/assets/vendor/tw-animate-css/dist/tw-animate.css\";
@import \"{dir}/assets/legacy/widget.css\";
@import \"tailwindcss/utilities.css\" layer(utilities);
@import \"{dir}/kits/preview/kit.css\";
@source \"/project/assets/vendor/flowbite/lib/esm\";
@source \"{dir}/kits/preview\";
"
    );
    assert_eq!(work_dir.read("ux-toolkit-preview.css"), expected);
}

#[rstest]
fn testIgnoresTheAliasesOfOtherKits(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");
    let generator = aliasing_generator(&work_dir, "acme", &[("flowbite", "flowbite-4")]);

    generator
        .generate("preview", &kit, &work_dir.output())
        .unwrap();

    assert!(
        work_dir
            .read("ux-toolkit-preview.css")
            .contains("@source \"/project/assets/vendor/flowbite\";")
    );
}

#[rstest]
fn testKitWithoutStylesheetImportsTheImportmapEntriesAliasingItsCssPackages(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview-plain");
    let generator = aliasing_generator(
        &work_dir,
        "preview-plain",
        &[("bootstrap/dist/css/bootstrap.min.css", "bootstrap-4.css")],
    );

    generator
        .generate("preview-plain", &kit, &work_dir.output())
        .unwrap();

    assert!(
        work_dir
            .read("ux-toolkit-preview-plain.js")
            .starts_with("import \"bootstrap-4.css\";\n")
    );
}

#[rstest]
fn testRejectsAnAliasMissingFromTheImportmap(work_dir: WorkDir) {
    let kit = work_dir.copy_fixture_kit("preview");
    let generator = aliasing_generator(&work_dir, "preview", &[("flowbite", "flowbite-4")]);

    assert_error(
        generator.generate("preview", &kit, &work_dir.output()),
        "LogicException",
        r#"Cannot preview the kit "preview" with the importmap entry "flowbite-4" in place of "flowbite": the importmap has no such entry."#,
    );
}
