//! Port of `CleanupCommandTest`.
//!
//! Upstream: symfony/ux-upload tests/Command/CleanupCommandTest.php

use std::sync::Arc;

use php_value::clock::time;
use php_value::{PhpArray, php_array};
use rstest::{fixture, rstest};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_ux_upload::command::CleanupCommand;
use symfony_ux_upload::storage::{LocalStorage, StorageInterface as _};
use tempfile::TempDir;

use crate::helpers::{hash, random_id};

struct Fixture {
    storage: Arc<LocalStorage>,
    _directory: TempDir,
}

#[fixture]
fn fixture() -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().to_str().unwrap();
    let storage = LocalStorage::new(path, format!("{path}/.tmp"), None, None).unwrap();
    Fixture {
        storage: Arc::new(storage),
        _directory: directory,
    }
}

impl Fixture {
    fn tester(&self) -> CommandTester {
        let storage = Arc::<LocalStorage>::clone(&self.storage);
        CommandTester::new(CleanupCommand::command(storage).unwrap())
    }

    fn create_upload(&self, hours_old: i64) -> String {
        // Not one id for all cases: the default lock is one for the computer.
        let upload_id = format!("test-upload-{}", random_id());
        let metadata = php_array! {
            "filename" => "test.txt",
            "fileSize" => 1000,
            "mimeType" => "text/plain",
            "createdAt" => time() - hours_old * 3600,
            "totalChunks" => 1,
        };
        self.storage.initiate(&upload_id, &metadata).unwrap();
        let digest = hash("sha256", b"test data");
        self.storage
            .store_chunk(&upload_id, 0, b"test data", &digest)
            .unwrap();
        upload_id
    }
}

fn options(age: Option<&str>) -> PhpArray {
    age.map_or_else(PhpArray::new, |age| php_array! { "--age" => age })
}

#[rstest]
#[case::default_age_prunes_a_25_hour_old_session(None, 25, true)]
#[case::default_age_keeps_a_1_hour_old_session(None, 1, false)]
#[case::minutes(Some("30m"), 1, true)]
#[case::hours(Some("1h"), 2, true)]
#[case::days_prune_an_older_session(Some("2d"), 72, true)]
#[case::days_keep_a_younger_session(Some("2d"), 47, false)]
fn testPrunesSessionsOlderThanTheGivenAge(
    fixture: Fixture,
    #[case] age: Option<&str>,
    #[case] hours_old: i64,
    #[case] pruned: bool,
) {
    let upload_id = fixture.create_upload(hours_old);

    let mut tester = fixture.tester();
    let status = tester.execute(options(age), ExecuteOptions::default());

    assert_eq!(status.unwrap(), 0);
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Pruning operation completed"), "{display}");
    let chunks = fixture.storage.list_chunks(&upload_id).unwrap();
    assert_eq!(chunks.is_empty(), pruned);
}

#[rstest]
#[case::unknown_unit("invalid")]
#[case::number_without_unit("3600")]
#[case::empty("")]
#[case::negative("-5h")]
fn testRejectsAnInvalidAge(fixture: Fixture, #[case] age: &str) {
    let error = fixture
        .tester()
        .execute(options(Some(age)), ExecuteOptions::default())
        .unwrap_err();

    assert!(error.to_string().contains("Invalid age format"), "{error}");
}
