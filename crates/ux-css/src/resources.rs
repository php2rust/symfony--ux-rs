//! The JSON files of the package's `resources/` folder.
//!
//! Upstream: symfony/ux-css resources/css-types.json resources/panda-preset.json resources/panda-tokens.json

use std::sync::LazyLock;

use php_value::PhpArray;

use crate::php::resource;

/// `css-types.json`: the CSS properties and the values they take.
pub static CSS_TYPES: LazyLock<PhpArray> =
    LazyLock::new(|| resource(include_str!("../resources/css-types.json")));

/// `panda-preset.json`: Panda's default presets, without their tokens.
pub static PANDA_PRESET: LazyLock<PhpArray> =
    LazyLock::new(|| resource(include_str!("../resources/panda-preset.json")));

/// `panda-tokens.json`: the tokens of Panda's default preset.
pub static PANDA_TOKENS: LazyLock<PhpArray> =
    LazyLock::new(|| resource(include_str!("../resources/panda-tokens.json")));
