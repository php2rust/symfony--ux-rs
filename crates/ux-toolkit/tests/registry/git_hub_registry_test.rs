//! Upstream: symfony/ux-toolkit tests/Registry/GitHubRegistryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the registry takes its HTTP client as an Arc"
)]

use std::fs;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php_value::{Key, PhpArray, Value};
use rstest::rstest;
use symfony_filesystem::{Filesystem, Path};
use symfony_finder::Finder;
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory, Returned};
use symfony_ux_toolkit::kit::{KitFactory, KitSynchronizer};
use symfony_ux_toolkit::recipe::RecipeSynchronizer;
use symfony_ux_toolkit::registry::{GitHubRegistry, RegistryInterface};
use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::support::{assert_error, kits_dir};

/// The `ux_toolkit.kit.kit_factory` service.
fn kit_factory() -> KitFactory {
    KitFactory::new(
        Filesystem::new(),
        KitSynchronizer::new(Filesystem::new(), RecipeSynchronizer),
    )
}

/// `createZip($repo, $kitName, $version)`: the archive's bytes.
fn create_zip(tmp_dir: &TempDir, repo: &str, kit_name: &str, version: &str) -> Vec<u8> {
    let kit_path = format!("{}/{kit_name}", kits_dir());
    let folder_name = format!("{repo}-{version}");
    let zip_path = tmp_dir.path().join(format!("{folder_name}.zip"));
    let mut zip = ZipWriter::new(fs::File::create(&zip_path).unwrap());
    let mut finder = Finder::new();
    finder.files().r#in(kit_path.as_str()).unwrap();
    for file in finder.get_iterator().unwrap() {
        let file = file.unwrap();
        let name = Path::join(&[folder_name.as_bytes(), file.get_relative_pathname()]).unwrap();
        zip.start_file(
            String::from_utf8(name).unwrap(),
            SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(&fs::read(String::from_utf8_lossy(file.get_pathname()).as_ref()).unwrap())
            .unwrap();
    }
    zip.finish().unwrap();
    fs::read(zip_path).unwrap()
}

fn info(http_code: i64, headers: &[(&str, &str)]) -> PhpArray {
    let mut info = PhpArray::new();
    info.insert(Key::from("http_code"), Value::Int(http_code));
    if !headers.is_empty() {
        let mut response_headers = PhpArray::new();
        for (name, value) in headers {
            response_headers.insert(Key::from(*name), Value::from(*value));
        }
        info.insert(
            Key::from("response_headers"),
            Value::Array(response_headers),
        );
    }
    info
}

#[rstest]
#[case::default_branch(
    "github.com/user/repo",
    "https://github.com/user/repo/archive/main.zip",
    "main"
)]
#[case::tag_prefixed_with_v(
    "github.com/user/repo:v1.0.0",
    "https://github.com/user/repo/archive/v1.0.0.zip",
    "1.0.0"
)]
fn testCanGetKitFromGithub(
    #[case] kit_name: &str,
    #[case] archive_url: &'static str,
    #[case] archive_root_version: &str,
) {
    let tmp_dir = tempfile::Builder::new()
        .prefix("ux_toolkit_test_")
        .tempdir()
        .unwrap();
    let zip_shadcn = create_zip(&tmp_dir, "repo", "shadcn", archive_root_version);
    let is_http_client_called = Arc::new(AtomicBool::new(false));

    let called = Arc::clone(&is_http_client_called);
    let http_client = MockHttpClient::with_factory(ResponseFactory::callback(
        move |method: &str, url: &[u8], _: &PhpArray| {
            if method == "GET" && url == archive_url.as_bytes() {
                called.store(true, Ordering::SeqCst);

                return Ok(Returned::from(MockResponse::new(
                    zip_shadcn.clone(),
                    info(200, &[("content-type", "application/zip")]),
                )));
            }
            Ok(Returned::from(MockResponse::new(
                Vec::new(),
                info(500, &[]),
            )))
        },
    ));

    let github_registry = GitHubRegistry::new(
        kit_factory(),
        Filesystem::new(),
        Some(Arc::new(http_client)),
    )
    .unwrap();

    let kit = github_registry.get_kit(kit_name).unwrap();

    assert!(is_http_client_called.load(Ordering::SeqCst));
    assert_eq!(kit.manifest.name, "Shadcn UI");
    assert_ne!(kit.get_recipes(None).len(), 0);
    assert!(fs::metadata(&kit.absolute_path).is_ok());
    assert!(
        fs::metadata(format!(
            "{}/button/templates/components/Button.html.twig",
            kit.absolute_path
        ))
        .is_ok()
    );
}

#[test]
fn testShouldThrowExceptionIfKitNotFound() {
    let http_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, _| {
        Ok(Returned::from(MockResponse::new(
            b"Not found".to_vec(),
            info(404, &[]),
        )))
    }));
    let github_registry = GitHubRegistry::new(
        kit_factory(),
        Filesystem::new(),
        Some(Arc::new(http_client)),
    )
    .unwrap();

    assert_error(
        github_registry.get_kit("github.com/user/repo"),
        "RuntimeException",
        "Unable to download the archive from \"https://github.com/user/repo/archive/main.zip\", ensure the repository exists and the version is valid.",
    );
}
