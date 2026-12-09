//! tests/Unit/Registry/AutoLockIconRegistryTest.php: names and
//! assertions are PHPUnit's. `assertSame()` on icons compares them (an
//! `Icon` is an immutable value).
//!
//! Upstream: symfony/ux-icons tests/Unit/Registry/AutoLockIconRegistryTest.php

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, process};

use php_value::Value;
use psr_log::{Context, LogLevel, LoggerInterface};
use rstest::{fixture, rstest};
use symfony_ux_icons::exception::Error;
use symfony_ux_icons::icon::Icon;
use symfony_ux_icons::icon_factory::IconFactory;
use symfony_ux_icons::icon_registry_interface::IconRegistryInterface;
use symfony_ux_icons::registry::auto_lock_icon_registry::AutoLockIconRegistry;
use symfony_ux_icons::registry::local_svg_icon_registry::LocalSvgIconRegistry;

use crate::array;
use crate::util::InMemoryIconRegistry;

/// A directory that is removed when the test ends (`setUp()` and
/// `tearDown()`).
struct IconDir(PathBuf);

impl IconDir {
    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for IconDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
        let _ = fs::remove_file(&self.0);
    }
}

/// `sys_get_temp_dir().'/ux_icons_autolock_'.uniqid()`.
fn unique(prefix: &str) -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    env::temp_dir().join(format!(
        "{prefix}{}_{}",
        process::id(),
        COUNT.fetch_add(1, Ordering::SeqCst)
    ))
}

#[fixture]
fn icon_dir() -> IconDir {
    IconDir(unique("ux_icons_autolock_"))
}

fn local(dir: &str) -> LocalSvgIconRegistry {
    LocalSvgIconRegistry::new(IconFactory::new(), dir, Vec::new())
}

#[rstest]
fn testReturnsIconFromInnerAndPersistsItToDisk(icon_dir: IconDir) {
    let icon = Icon::new(
        r#"<path d="M0 0"/>"#,
        array(vec![("viewBox", Value::from("0 0 24 24"))]),
    );
    let inner = InMemoryIconRegistry::new(vec![("lucide:heart", icon.clone())]);

    let result = AutoLockIconRegistry::new(inner, local(&icon_dir.path()), None)
        .get("lucide:heart")
        .unwrap();

    assert_eq!(icon, result);
    let file = icon_dir.0.join("lucide/heart.svg");
    assert!(file.exists());
    assert_eq!(fs::read_to_string(file).unwrap(), icon.to_html());
}

#[rstest]
fn testPropagatesIconNotFoundAndWritesNothing(icon_dir: IconDir) {
    let registry = AutoLockIconRegistry::new(
        InMemoryIconRegistry::default(),
        local(&icon_dir.path()),
        None,
    );

    let error = registry.get("lucide:heart").unwrap_err();

    assert!(matches!(error, Error::IconNotFound(_)));
    assert!(!icon_dir.0.join("lucide/heart.svg").exists());
}

/// The anonymous `AbstractLogger` of the test: records each call.
struct Logger(&'static Mutex<Vec<(LogLevel, String, Context)>>);

impl LoggerInterface for Logger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.0
            .lock()
            .unwrap()
            .push((level, message.to_owned(), context));
    }
}

#[rstest]
fn testWriteFailureIsNonFatalAndLogged() {
    let icon = Icon::new(r#"<path d="M0 0"/>"#, php_value::PhpArray::new());
    let inner = InMemoryIconRegistry::new(vec![("lucide:heart", icon.clone())]);

    // Point the local registry at a *file* so writing "<file>/lucide/heart.svg" fails.
    let file = IconDir(unique("ux_icons_autolock_file_"));
    fs::write(&file.0, b"").unwrap();
    let records: &'static Mutex<Vec<(LogLevel, String, Context)>> =
        Box::leak(Box::new(Mutex::new(Vec::new())));

    let result =
        AutoLockIconRegistry::new(inner, local(&file.path()), Some(Box::new(Logger(records))))
            .get("lucide:heart")
            .unwrap();

    drop(file);

    assert_eq!(icon, result);
    let records = records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0, LogLevel::Warning);
}
