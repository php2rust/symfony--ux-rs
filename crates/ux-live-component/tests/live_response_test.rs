//! Port of tests/Unit/LiveResponseTest.php.
//!
//! Upstream: symfony/ux-live-component tests/Unit/LiveResponseTest.php

use std::fs;

use php_value::object::Closure;
use php_value::stream::fopen;
use php_value::{PhpString, Value};
use rstest::rstest;
use symfony_ux_live_component::live_response::{Content, LiveResponse, SplFileInfo};

/// `self::FILE`.
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/files/test.txt");

/// The content as a string, when it is one.
fn string_content(response: &LiveResponse) -> Option<Vec<u8>> {
    match &response.content {
        Some(Content::String(s)) => Some(s.as_bytes().to_vec()),
        _ => None,
    }
}

/// The message of the `\InvalidArgumentException` of `result`.
fn invalid_argument(result: Result<LiveResponse, php_value::Thrown>) -> String {
    let error = result.unwrap_err();
    assert_eq!("InvalidArgumentException", error.class);
    String::from_utf8_lossy(error.message.as_bytes()).into_owned()
}

#[rstest]
fn testDownloadFileWithContent() {
    let response =
        LiveResponse::download_file("a,b,c", Some("report.csv"), Some("text/csv"), None).unwrap();

    assert_eq!(Some(b"a,b,c".to_vec()), string_content(&response));
    assert_eq!(Some("report.csv"), response.filename.as_deref());
    assert_eq!(Some("text/csv"), response.content_type.as_deref());
    assert_eq!(Some(5), response.size);
    assert!(!response.is_download_url());
}

#[rstest]
fn testDownloadFileDefaultsToOctetStream() {
    assert_eq!(
        Some("application/octet-stream"),
        LiveResponse::download_file("x", Some("f.bin"), None, None)
            .unwrap()
            .content_type
            .as_deref()
    );
}

#[rstest]
fn testDownloadFileWithSplFileInfoDeducesNameAndSize() {
    let response =
        LiveResponse::download_file(Content::File(SplFileInfo::new(FILE)), None, None, None)
            .unwrap();

    assert_eq!(Some("test.txt"), response.filename.as_deref());
    let size = i64::try_from(fs::metadata(FILE).unwrap().len()).unwrap();
    assert_eq!(Some(size), response.size);
}

#[rstest]
fn testDownloadFileWithSplFileObjectUsesThePathBasename() {
    // SplFileObject::__toString() returns the current line, so the name must come from the path
    let response =
        LiveResponse::download_file(Content::File(SplFileInfo::new(FILE)), None, None, None)
            .unwrap();

    assert_eq!(Some("test.txt"), response.filename.as_deref());
}

#[rstest]
fn testDownloadFileWithAStreamBackedSplFileObjectHasNoSize() {
    // getSize() throws on php://temp, so nothing can be deduced
    let temp = SplFileInfo::temp();

    assert_eq!(
        None,
        LiveResponse::download_file(Content::File(temp), Some("temp.txt"), None, None)
            .unwrap()
            .size
    );
}

#[rstest]
fn testDownloadFileWithAResource() {
    let resource = fopen(b"php://memory", b"r+").unwrap().unwrap();

    let response = LiveResponse::download_file(
        Value::Resource(resource.clone()),
        Some("stream.bin"),
        None,
        Some(42),
    )
    .unwrap();

    assert!(matches!(&response.content, Some(Content::Resource(r)) if r.same(&resource)));
    assert_eq!(Some(42), response.size);
}

#[rstest]
fn testDownloadFileWithAClosureHasNoSizeUnlessGiven() {
    assert_eq!(
        None,
        LiveResponse::download_file(Closure::object(|_| Value::Null), Some("f.txt"), None, None)
            .unwrap()
            .size
    );
}

#[rstest]
fn testDownloadFileKeepsBytesThatAreNotValidUtf8() {
    let response = LiveResponse::download_file(
        Value::String(PhpString::from(b"\x00\xFF\xFE".to_vec())),
        Some("blob.bin"),
        None,
        None,
    )
    .unwrap();

    assert_eq!(Some(b"\x00\xFF\xFE".to_vec()), string_content(&response));
    assert_eq!(Some(3), response.size);
}

#[rstest]
fn testDownloadFileRejectsAnUnsupportedContent() {
    assert_eq!(
        "The content must be a string, an \\SplFileInfo, a resource or a closure, \"int\" given.",
        invalid_argument(LiveResponse::download_file(
            Value::Int(42),
            Some("f.txt"),
            None,
            None
        ))
    );
}

#[rstest]
fn testDownloadFileRequiresAFilenameForAString() {
    // only an SplFileInfo carries a name of its own
    assert!(
        invalid_argument(LiveResponse::download_file("content", None, None, None))
            .contains("A filename is required")
    );
}

#[rstest]
fn testDownloadFileRejectsABlankFilename() {
    invalid_argument(LiveResponse::download_file(
        "content",
        Some("   "),
        None,
        None,
    ));
}

#[rstest]
fn testDownloadFileRejectsASizeThatContradictsTheContent() {
    // an inexact Content-Length truncates the response or leaves the client waiting
    assert!(
        invalid_argument(LiveResponse::download_file(
            "a,b,c",
            Some("report.csv"),
            None,
            Some(99)
        ))
        .contains("The given size (99) does not match the actual content size (5).")
    );
}

#[rstest]
fn testDownloadFileAcceptsASizeThatMatches() {
    assert_eq!(
        Some(5),
        LiveResponse::download_file("a,b,c", Some("report.csv"), None, Some(5))
            .unwrap()
            .size
    );
}

#[rstest]
fn testDownloadFileRejectsAContentTypeWithALineBreak() {
    assert!(
        invalid_argument(LiveResponse::download_file(
            "x",
            Some("f.txt"),
            Some("text/csv\r\nX-Injected: 1"),
            None
        ))
        .contains("cannot contain a line break")
    );
}

#[rstest]
fn testDownloadUrl() {
    let response = LiveResponse::download_url("/exports/report.csv").unwrap();

    assert!(response.is_download_url());
    assert_eq!(Some("/exports/report.csv"), response.url.as_deref());
    assert!(response.content.is_none());
}

#[rstest]
fn testDownloadUrlRejectsAnEmptyUrl() {
    let error = LiveResponse::download_url("  ").unwrap_err();
    assert_eq!("InvalidArgumentException", error.class);
}

#[rstest]
fn testRemove() {
    let response = LiveResponse::remove();

    assert!(response.is_remove());
    assert!(response.content.is_none());
    assert!(response.url.is_none());
}

#[rstest]
fn testDownloadsAreNotRemovals() {
    assert!(
        !LiveResponse::download_file("x", Some("f.bin"), None, None)
            .unwrap()
            .is_remove()
    );
    assert!(!LiveResponse::download_url("/f.bin").unwrap().is_remove());
}

#[rstest]
fn testARemovalIsNotADownloadUrl() {
    assert!(!LiveResponse::remove().is_download_url());
}

#[rstest]
fn testNoRender() {
    let response = LiveResponse::no_render();

    assert!(response.is_no_render());
    assert!(!response.is_remove());
    assert!(!response.is_download_url());
    assert!(response.content.is_none());
}

#[rstest]
fn testOtherResponsesDoNotSkipTheRender() {
    assert!(!LiveResponse::remove().is_no_render());
    assert!(
        !LiveResponse::download_file("x", Some("f.bin"), None, None)
            .unwrap()
            .is_no_render()
    );
    assert!(!LiveResponse::download_url("/f.bin").unwrap().is_no_render());
}
