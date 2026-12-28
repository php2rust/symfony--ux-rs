//! Port of `Symfony\UX\Css\Tests\Golden\PandaStaticCssTest`.
//!
//! Upstream: symfony/ux-css tests/Golden/PandaStaticCssTest.php

use php_value::{PhpArray, Value};
use symfony_ux_css::engine::{Engine, static_css};

use crate::at;
use crate::golden::panda_case_loader::PandaCaseLoader;

#[test]
fn testStyleObjectsMatchPanda() {
    let loader = PandaCaseLoader::default();
    let mut compared = 0;
    for case in PandaCaseLoader::cases() {
        if case.kind != "static-css" || case.unsupported.is_some() {
            continue;
        }
        let engine = Engine::new(loader.config_for(&case));
        let styles = static_css::styles(&engine, &at(&case.inputs, &["0", "css"])).unwrap();
        let styles = PhpArray::list(styles.into_iter().map(Value::Array));
        assert!(
            Value::Array(styles.clone()).identical(case.expected.get(&"styles".into()).unwrap()),
            "{}: {styles:?}",
            case.id
        );
        compared += 1;
    }
    assert!(compared > 0);
}
