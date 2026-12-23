//! `TemplateMap` over the file `TemplateCacheWarmer` writes (upstream
//! tests it only through the live component's functional tests): names
//! resolve both ways, and upstream's messages for unknown names and a
//! missing file.
//!
//! Upstream: none

use std::{env, fs, process};

use rstest::rstest;
use symfony_ux_live_component::twig::{TemplateCacheWarmer, TemplateMap};

#[rstest]
fn resolves_names_both_ways() {
    let dir = env::temp_dir().join(format!("ux-live-template-map-{}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("live_components_twig_templates.map");
    TemplateCacheWarmer::new(
        || vec!["components/Counter.html.twig".to_string()],
        "live_components_twig_templates.map",
        "secret",
    )
    .warm_up(dir.to_str().unwrap(), None)
    .unwrap();
    let map = TemplateMap::new(file.to_str().unwrap()).unwrap();
    let name = map.obscured_name("components/Counter.html.twig").unwrap();
    let resolved = map.resolve(&name).unwrap();
    let unknown = map.resolve("nope").unwrap_err();
    let unmatched = map.obscured_name("other.html.twig").unwrap_err();
    let without_file =
        TemplateMap::of_templates(["components/Counter.html.twig".to_string()], "secret");
    assert_eq!(
        without_file.resolve(&name).unwrap(),
        "components/Counter.html.twig"
    );
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(
        name,
        format!(
            "{:032x}",
            twox_hash::XxHash3_128::oneshot(b"components/Counter.html.twigsecret")
        )
    );
    assert_eq!(resolved, "components/Counter.html.twig");
    assert_eq!(
        unknown.message.to_string_lossy(),
        "Cannot find a template matching \"nope\". Cache may be corrupt."
    );
    assert_eq!(
        unmatched.message.to_string_lossy(),
        "Cannot find a match for template \"other.html.twig\". Cache may be corrupt."
    );
}

#[rstest]
fn a_missing_file_has_no_map() {
    let error = TemplateMap::new("/nonexistent/ux-live-template-map.php").unwrap_err();
    assert_eq!(error.class, "TypeError");
    assert_eq!(
        error.message.to_string_lossy(),
        "Cannot assign null to property Symfony\\UX\\LiveComponent\\Twig\\TemplateMap::$map of type array"
    );
}
