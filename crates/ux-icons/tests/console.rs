//! zenstruck/console-test's `InteractsWithConsole::executeConsoleCommand()`
//! on a booted `TestKernel`, and the check the tests that call the live
//! api.iconify.design make first.
//!
//! Upstream: none

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use php_value::PhpArray;
use symfony_console::input::input::Input;
use symfony_console::output::output::BufferedOutput;
use symfony_framework_bundle::console::Application;

use crate::render_icons_in_twig_test;
use crate::test_kernel::{kernel_test_case, one_at_a_time};

/// Whether api.iconify.design answers. Upstream's tests call it; without
/// a network they are skipped here, with a note on stderr.
pub fn iconify_online() -> bool {
    let online = ("api.iconify.design", 443)
        .to_socket_addrs()
        .ok()
        .and_then(|mut addresses| addresses.next())
        .is_some_and(|address| {
            TcpStream::connect_timeout(&address, Duration::from_secs(5)).is_ok()
        });
    if !online {
        eprintln!("skipped: api.iconify.design is not reachable");
    }
    online
}

/// One test at a time among those that write icons to the kernel's icon
/// directory (and remove them in their `cleanup()`), as PHPUnit runs one
/// test at a time.
pub fn icon_dir_lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    // a test that failed holding the lock left its cleanup() to Drop
    LOCK.clear_poison();
    LOCK.lock().expect("one icon directory writer at a time")
}

/// `$this->executeConsoleCommand($command)` in the test class `class`:
/// the exit code and the output (not decorated, not interactive).
pub fn execute_console_command(class: &'static str, command: &str) -> (i64, String) {
    render_icons_in_twig_test::register();
    let _one = one_at_a_time();
    let test = kernel_test_case(class);
    // `new Application(self::bootKernel())`
    let kernel = test.boot_kernel(&PhpArray::new()).unwrap();
    let mut application = Application::new(kernel).unwrap();
    let argv: Vec<&str> = ["bin/console", "--no-interaction"]
        .into_iter()
        .chain(command.split(' '))
        .collect();
    let mut input = Input::argv(&argv, None).unwrap();
    let mut output = BufferedOutput::new(None, false, None);
    application.set_auto_exit(false);
    let status = application.run(&mut input, &mut output).unwrap();
    let display = output.fetch();
    test.tear_down().unwrap();
    (status, display)
}
