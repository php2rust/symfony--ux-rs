//! Port of `ConcurrentChunkWriteTest`. Uses real OS processes: an
//! in-process test cannot contend for the lifecycle lock. A worker is this
//! test program, started for its one test `concurrentChunkWorker`.
//!
//! Upstream: symfony/ux-upload tests/ConcurrentChunkWriteTest.php

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs};

use php_value::clock::time;
use php_value::php_array;
use rstest::{fixture, rstest};
use symfony_event_dispatcher::EventDispatcher;
use symfony_ux_upload::exception::Error;
use symfony_ux_upload::storage::{LocalStorage, StorageInterface as _};
use symfony_ux_upload::uploader::{Uploader, UploaderOptions};
use symfony_ux_upload::uploader_interface::{ChunkData, UploaderInterface as _};
use tempfile::TempDir;

use crate::helpers::{StubUploadUrlGenerator, hash};

const WORKER_COUNT: usize = 6;
const PAYLOAD_LENGTH: usize = 128 * 1024;

/// The variable with the arguments of a worker, one in each line.
const WORKER_ARGUMENTS: &str = "UX_UPLOAD_CHUNK_WORKER";

/// `tests/Fixtures/concurrent_chunk_worker.php`: waits on a barrier file so that every
/// worker fires its `storeChunk()` at roughly the same instant, then
/// reports whether its write won or was rejected as a duplicate.
#[test]
fn concurrentChunkWorker() {
    let Ok(arguments) = env::var(WORKER_ARGUMENTS) else {
        return;
    };
    let arguments: Vec<_> = arguments.lines().collect();
    let [root, upload_id, chunk_index, character] = arguments[..] else {
        panic!("missing arguments");
    };
    let storage = LocalStorage::new(format!("{root}/files"), format!("{root}/tmp"), None, None);
    let options = UploaderOptions {
        chunk_size: i64::try_from(PAYLOAD_LENGTH).unwrap(),
        ..UploaderOptions::default()
    };
    let uploader = Uploader::new(
        Arc::new(storage.unwrap()),
        Arc::new(StubUploadUrlGenerator("")),
        Arc::new(EventDispatcher::new()),
        options,
    )
    .unwrap();
    let payload = character.repeat(PAYLOAD_LENGTH);

    let start = Instant::now();
    while !Path::new(root).join("barrier").exists() {
        assert!(start.elapsed() < Duration::from_secs(10), "barrier timeout");
        sleep(Duration::from_micros(200));
    }

    let chunk = ChunkData::new(payload.as_bytes());
    let outcome = match uploader.store_chunk(upload_id, chunk_index.parse().unwrap(), chunk) {
        Ok(()) => "WRITTEN".to_owned(),
        Err(Error::InvalidArgument(_)) => "REJECTED".to_owned(),
        Err(error) => format!("ERROR:{error}"),
    };
    fs::write(format!("{root}/outcome-{character}"), outcome).unwrap();
}

struct Session {
    root: TempDir,
    upload_id: String,
}

#[fixture]
fn session() -> Session {
    let root = tempfile::tempdir().unwrap();
    let upload_id = hash("md5", root.path().to_str().unwrap().as_bytes());
    Session { root, upload_id }
}

/// The character of a worker's payload.
fn character(worker: usize) -> char {
    char::from(b"ABCDEF"[worker])
}

impl Session {
    fn create(&self, total_chunks: usize) {
        let root = self.root.path().to_str().unwrap();
        let storage = LocalStorage::new(format!("{root}/files"), format!("{root}/tmp"), None, None);
        let size = i64::try_from(total_chunks * PAYLOAD_LENGTH).unwrap();
        let metadata = php_array! {
            "filename" => "concurrent.bin",
            "fileSize" => size,
            "mimeType" => "application/octet-stream",
            "totalChunks" => i64::try_from(total_chunks).unwrap(),
            "createdAt" => time(),
            "uploader" => "default",
        };
        storage
            .unwrap()
            .initiate(&self.upload_id, &metadata)
            .unwrap();
    }

    /// The outcome of each worker; one for each chunk index.
    fn run_workers(&self, chunk_indexes: [usize; WORKER_COUNT]) -> Vec<String> {
        let root = self.root.path();
        #[expect(
            clippy::needless_collect,
            reason = "all workers start before the first one is awaited"
        )]
        let workers: Vec<_> = chunk_indexes
            .iter()
            .enumerate()
            .map(|(worker, chunk_index)| {
                let root = root.to_str().unwrap();
                let (upload_id, character) = (&self.upload_id, character(worker));
                let arguments = format!("{root}\n{upload_id}\n{chunk_index}\n{character}");
                Command::new(env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "concurrent_chunk_write_test::concurrentChunkWorker",
                    ])
                    .env(WORKER_ARGUMENTS, arguments)
                    .stdout(Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();

        // Let every worker reach its barrier spin before releasing them
        // together.
        sleep(Duration::from_millis(200));
        fs::write(root.join("barrier"), "").unwrap();

        let finish = |(index, mut worker): (usize, Child)| {
            assert!(worker.wait().unwrap().success());
            let outcome = format!("outcome-{}", character(index));
            fs::read_to_string(root.join(outcome)).unwrap()
        };
        workers.into_iter().enumerate().map(finish).collect()
    }

    fn chunk(&self, index: usize) -> String {
        let chunk = format!("tmp/{}/chunk_{index}", self.upload_id);
        fs::read_to_string(self.root.path().join(chunk)).unwrap()
    }
}

#[rstest]
fn testConcurrentWritesToSameChunkYieldExactlyOneWinner(session: Session) {
    session.create(1);

    let mut results = session.run_workers([0; WORKER_COUNT]);

    results.sort();
    let mut expected = vec!["REJECTED"; WORKER_COUNT - 1];
    expected.push("WRITTEN");
    assert_eq!(results, expected, "Exactly one write must win");

    let stored = session.chunk(0);
    // A single payload, and not a torn write.
    assert_eq!(hash("md5", stored.as_bytes()), {
        let payload = stored[..1].repeat(PAYLOAD_LENGTH);
        hash("md5", payload.as_bytes())
    });
}

#[rstest]
fn testConcurrentWritesToDistinctChunksAllLand(session: Session) {
    session.create(WORKER_COUNT);

    let start = Instant::now();
    let results = session.run_workers([0, 1, 2, 3, 4, 5]);
    let elapsed = start.elapsed();

    assert_eq!(results, ["WRITTEN"; WORKER_COUNT]);
    for index in 0..WORKER_COUNT {
        let payload = character(index).to_string().repeat(PAYLOAD_LENGTH);
        assert!(session.chunk(index) == payload, "chunk {index}");
    }

    // A generous ceiling: it catches a hang without being timing-fragile.
    assert!(elapsed < Duration::from_secs(20), "{elapsed:?}");
}
