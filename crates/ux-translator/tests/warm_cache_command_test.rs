//! Port of tests/Command/WarmCacheCommandTest.php. Upstream's mock of
//! `TranslationsCacheWarmer` is a double that records its `warmUp()`
//! calls.
//!
//! Upstream: symfony/ux-translator tests/Command/WarmCacheCommandTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the test keeps a handle (Arc) on the calls the command's warmer records"
)]

use std::sync::{Arc, Mutex};

use php_value::PhpArray;
use symfony_console::application::Application;
use symfony_console::command::command::SUCCESS;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_ux_translator::cache_warmer::translations_cache_warmer::WarmUp;
use symfony_ux_translator::command::warm_cache_command::WarmCacheCommand;
use symfony_ux_translator::error::Error;

/// The arguments of the `warmUp()` calls.
type Calls = Arc<Mutex<Vec<(String, Option<String>)>>>;

/// The mock: records the arguments of each `warmUp()` call.
struct RecordingWarmer(Calls);

impl WarmUp for RecordingWarmer {
    fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Vec<String>, Error> {
        self.0
            .lock()
            .unwrap()
            .push((cache_dir.to_owned(), build_dir.map(str::to_owned)));
        Ok(Vec::new())
    }
}

#[test]
fn testWarmCache() {
    let cache_dir = "/tmp/cache";
    let calls = Arc::new(Mutex::new(Vec::new()));
    let cache_warmer = RecordingWarmer(Arc::clone(&calls));

    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application
        .add_command(
            WarmCacheCommand::command(Box::new(cache_warmer), cache_dir.to_owned()).unwrap(),
        )
        .unwrap();
    let mut tester = CommandTester::new(application.find("ux:translator:warm-cache").unwrap());
    let exit_code = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();
    let display = tester.get_display(false).unwrap();

    assert_eq!(
        (SUCCESS, true, true, vec![(cache_dir.to_owned(), None)]),
        (
            exit_code,
            display.contains("Warming the translations cache..."),
            display.contains("Translations cache warmed."),
            calls.lock().unwrap().clone(),
        )
    );
}
