//! Upstream: symfony/ux-toolkit tests/Preview/PreviewImportMapConfigReaderTest.php

#![expect(
    clippy::disallowed_types,
    reason = "ImportMapConfigReader takes its package storage as an Arc"
)]

use std::fs;
use std::sync::Arc;

use rstest::{fixture, rstest};
use symfony_asset_mapper::Result;
use symfony_asset_mapper::import_map::{
    ImportMapConfig, ImportMapConfigReader, ImportMapEntries, ImportMapEntry, ImportMapType,
    RemotePackageStorage,
};
use symfony_ux_toolkit::preview::PreviewImportMapConfigReader;
use tempfile::TempDir;

const SHADCN: &str = "/project/var/ux_toolkit/preview/ux-toolkit-shadcn.js";

/// The `setUp()` work directory with its importmap.php.
struct WorkDir {
    temp: TempDir,
}

impl WorkDir {
    fn path(&self) -> String {
        self.temp.path().to_str().unwrap().to_owned()
    }

    fn import_map_path(&self) -> String {
        format!("{}/importmap.php", self.path())
    }

    fn dump_import_map(&self, contents: &str) {
        fs::write(self.import_map_path(), contents).unwrap();
    }

    fn inner_reader(&self) -> ImportMapConfigReader {
        let storage = Arc::new(RemotePackageStorage::new(format!(
            "{}/assets/vendor",
            self.path()
        )));
        ImportMapConfigReader::new(self.import_map_path(), storage)
    }

    fn create_reader(&self, entrypoints: &[(&str, &str)]) -> PreviewImportMapConfigReader {
        PreviewImportMapConfigReader::new(
            Box::new(self.inner_reader()),
            entrypoints
                .iter()
                .map(|(name, path)| (name.as_bytes().to_vec(), path.as_bytes().to_vec()))
                .collect(),
        )
    }

    /// `include $this->workDir.'/importmap.php'`: the written entries.
    fn written(&self) -> ImportMapEntries {
        self.inner_reader().get_entries().unwrap()
    }
}

#[fixture]
fn work_dir() -> WorkDir {
    let work_dir = WorkDir {
        temp: tempfile::Builder::new()
            .prefix("ux_toolkit_importmap_")
            .tempdir()
            .unwrap(),
    };
    work_dir.dump_import_map(
        "<?php\n\nreturn ['app' => ['path' => './assets/app.js', 'entrypoint' => true]];\n",
    );
    work_dir
}

fn names(entries: &ImportMapEntries) -> Vec<String> {
    entries
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.import_name).into_owned())
        .collect()
}

#[rstest]
fn testExposesGeneratedEntrypoints(work_dir: WorkDir) {
    let reader = work_dir.create_reader(&[("ux-toolkit-shadcn", SHADCN)]);

    let entries = reader.get_entries().unwrap();
    let entry = entries.get(b"ux-toolkit-shadcn").unwrap();

    assert_eq!(entry.path, SHADCN.as_bytes());
    assert!(entry.is_entrypoint);
    assert!(reader.get_entries().unwrap().has(b"app"));
}

#[rstest]
fn testNeverWritesGeneratedEntrypoints(work_dir: WorkDir) {
    let reader = work_dir.create_reader(&[("ux-toolkit-shadcn", SHADCN)]);
    let mut entries = reader.get_entries().unwrap();
    entries.add(ImportMapEntry::create_local(
        "other",
        ImportMapType::Js,
        "./assets/other.js",
        false,
    ));

    reader.write_entries(entries).unwrap();

    assert_eq!(names(&work_dir.written()), ["app", "other"]);
}

#[rstest]
fn testKeepsAHostEntryWithTheSameName(work_dir: WorkDir) {
    work_dir.dump_import_map(
        "<?php\n\nreturn ['ux-toolkit-shadcn' => ['path' => './assets/mine.js', 'entrypoint' => true]];\n",
    );
    let reader = work_dir.create_reader(&[("ux-toolkit-shadcn", SHADCN)]);

    reader.write_entries(reader.get_entries().unwrap()).unwrap();

    assert_eq!(
        reader
            .get_entries()
            .unwrap()
            .get(b"ux-toolkit-shadcn")
            .unwrap()
            .path,
        b"./assets/mine.js"
    );
    assert_eq!(
        work_dir.written().get(b"ux-toolkit-shadcn").unwrap().path,
        b"./assets/mine.js"
    );
}

/// Upstream checks object identity (`assertSame`/`assertNotSame`): here
/// the merged entries are values, so the cache shows as entries that do
/// not follow a change of importmap.php until they are written.
#[rstest]
fn testReusesTheMergedEntriesUntilTheyAreWritten(work_dir: WorkDir) {
    let reader = work_dir.create_reader(&[("ux-toolkit-shadcn", SHADCN)]);
    let mut entries = reader.get_entries().unwrap();
    work_dir.dump_import_map("<?php\n\nreturn [];\n");
    assert_eq!(entries, reader.get_entries().unwrap());

    entries.add(ImportMapEntry::create_local(
        "other",
        ImportMapType::Js,
        "./assets/other.js",
        false,
    ));
    reader.write_entries(entries.clone()).unwrap();

    let reread = reader.get_entries().unwrap();
    assert!(reread.has(b"other"));
    assert!(reread.has(b"ux-toolkit-shadcn"));
}

/// The anonymous `ImportMapConfigReader` subclass of upstream's test.
#[derive(Debug)]
struct InnerReader(ImportMapConfigReader);

impl ImportMapConfig for InnerReader {
    fn get_entries(&self) -> Result<ImportMapEntries> {
        self.0.get_entries()
    }

    fn write_entries(&self, entries: ImportMapEntries) -> Result<()> {
        self.0.write_entries(entries)
    }

    fn create_remote_entry(
        &self,
        import_name: &[u8],
        r#type: ImportMapType,
        version: &[u8],
        package_module_specifier: &[u8],
        is_entrypoint: bool,
        use_esm: bool,
    ) -> ImportMapEntry {
        self.0.create_remote_entry(
            import_name,
            r#type,
            version,
            package_module_specifier,
            is_entrypoint,
            use_esm,
        )
    }

    fn convert_path_to_filesystem_path(&self, path: &[u8]) -> Result<Vec<u8>> {
        Ok([b"/from/inner/".as_slice(), path].concat())
    }

    fn convert_filesystem_path_to_path(&self, filesystem_path: &[u8]) -> Option<Vec<u8>> {
        self.0.convert_filesystem_path_to_path(filesystem_path)
    }
}

#[rstest]
fn testDelegatesPathConversionsToTheDecoratedReader(work_dir: WorkDir) {
    let reader = PreviewImportMapConfigReader::new(
        Box::new(InnerReader(work_dir.inner_reader())),
        Vec::new(),
    );

    assert_eq!(
        reader
            .convert_path_to_filesystem_path(b"./assets/app.js")
            .unwrap(),
        b"/from/inner/./assets/app.js"
    );
}
