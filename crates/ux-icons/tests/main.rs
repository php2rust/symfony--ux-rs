//! The tests, built as one binary: each `tests/*.rs` file is a module;
//! the shared helpers are here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure, and test names are PHPUnit's"
)]

mod auto_lock_icon_registry_test;
mod cache_icon_registry_test;
mod cache_warmup_test;
mod chain_icon_finder_test;
mod commands_recorded;
mod console;
mod icon_cache_warmer_test;
mod icon_factory_test;
mod icon_renderer_test;
mod icon_test;
mod iconify_on_demand_registry_test;
mod iconify_test;
mod import_icon_command_test;
mod in_memory_icon_registry_test;
mod integration_icon_renderer_test;
mod integration_warm_cache_command_test;
mod kernel_recorded;
mod local_svg_icon_registry_test;
mod lock_icons_command_test;
mod named_functions_test;
mod render_icons_in_twig_test;
mod search_icon_command_test;
mod template_icon_finder_test;
mod test_kernel;
mod util;
mod ux_icon_runtime_test;
mod ux_icons_bundle_test;
mod warm_cache_command_test;
mod warm_icon_cache_on_asset_compile_listener_test;

use std::path::PathBuf;

use php_value::{Key, PhpArray, Value};

/// A PHP array with string keys and string values.
fn strings(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(*k, Value::from(*v));
    }
    array
}

/// A PHP array with string keys.
fn array(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(k, v);
    }
    array
}

/// A PHP array's entries, in order, for `assertSame()` on arrays.
fn pairs(array: &PhpArray) -> Vec<(Key, Value)> {
    array.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// A file or directory under `tests/fixtures` (upstream's
/// `tests/Fixtures`).
fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(path)
}
