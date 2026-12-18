//! `WarmIconCacheOnAssetCompileListener`: the cases of
//! `oracle/recorders/ux_icons_warm_listener.php`, against what PHP wrote
//! (`data/warm_listener.json`).
//!
//! Upstream: none

use std::{env, fs, iter};

use rstest::rstest;
use serde_json::Value as Json;
use symfony_cache::ArrayAdapter;
use symfony_console::output::output::BufferedOutput;
use symfony_ux_icons::event_listener::warm_icon_cache_on_asset_compile_listener::WarmIconCacheOnAssetCompileListener;
use symfony_ux_icons::exception::Error;
use symfony_ux_icons::icon_cache_warmer::IconCacheWarmer;
use symfony_ux_icons::icon_factory::IconFactory;
use symfony_ux_icons::icon_finder_interface::{IconFinderInterface, IconNames};
use symfony_ux_icons::registry::cache_icon_registry::CacheIconRegistry;
use symfony_ux_icons::registry::local_svg_icon_registry::LocalSvgIconRegistry;

/// The finder of the recorder: its names, or `None` for one that throws.
struct ListFinder(Option<Vec<String>>);

impl IconFinderInterface for ListFinder {
    fn icons(&self) -> IconNames<'_> {
        match &self.0 {
            Some(icons) => Box::new(icons.iter().cloned().map(Ok)),
            None => Box::new(iter::once(Err(Error::Runtime(
                "The icon list is not readable.".to_owned(),
            )))),
        }
    }
}

#[rstest]
#[case::warm("warm", Some(vec!["a".to_owned(), "missing".to_owned()]))]
#[case::error("error", None)]
fn listener_output(#[case] name: &str, #[case] icons: Option<Vec<String>>) {
    let data: Json =
        serde_json::from_str(include_str!("data/warm_listener.json")).expect("recorded JSON");
    let case = data["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
        .unwrap();
    let dir = env::temp_dir().join(format!("ux-icons-warm-listener-{name}"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("a.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0h24v24H0z"/></svg>"#,
    )
    .unwrap();
    let registry = CacheIconRegistry::new(
        LocalSvgIconRegistry::new(
            IconFactory::new(),
            dir.to_string_lossy().into_owned(),
            Vec::new(),
        ),
        ArrayAdapter::new(),
    );
    let listener =
        WarmIconCacheOnAssetCompileListener::new(IconCacheWarmer::new(registry, ListFinder(icons)));
    let mut output = BufferedOutput::new(None, false, None);

    let error = listener
        .invoke_on(&mut output)
        .err()
        .map(|e| format!("{}: {}", e.class(), e.message()));
    fs::remove_dir_all(&dir).unwrap();

    let expected = (
        case.get("error").and_then(Json::as_str).map(str::to_owned),
        case["output"].as_str().unwrap().to_owned(),
    );
    assert_eq!(expected, (error, output.fetch()));
}
